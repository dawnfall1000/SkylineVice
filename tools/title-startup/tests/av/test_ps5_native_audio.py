"""Native audio owner boundary checks: the installer's PLT table against the retail ELF, the
audit's call-site table, the carrier symbols and the arena exports; and the thunks it emits.
No cargo, no device, no title launch."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import csv
import ast
import re
import struct
import subprocess

import installers.av.attach_ps5_native_audio as edge
from installers.symbols import sym

ROOT = _SV_ROOT
SCENE, IAT = 0x10010000, 0x10020000


def main_checkout():
    common = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--git-common-dir"],
                            capture_output=True, text=True, check=True).stdout.strip()
    return (ROOT / common).resolve().parent


def elf_reader(data):
    phoff, = struct.unpack_from("<Q", data, 32)
    entsize, count = struct.unpack_from("<HH", data, 54)
    loads = [struct.unpack_from("<IIQQQQ", data, phoff + entsize * i) for i in range(count)]

    def read(rva, size):
        va = rva - edge.PE_SHIFT
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return data[offset + va - start:offset + va - start + size]
        raise ValueError(f"not file-backed: {va:#x}")
    return read


def carrier_reader():
    """The carrier's recorded stock bytes, for checkouts without the ELF."""
    rows = {}
    with (ROOT / "tools/title-startup/installers/retail-1.0-symbols.tsv").open(encoding="utf8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            rows[int(row["va"], 16)] = bytes.fromhex(row["stock_bytes"])
    return lambda rva, size: rows[rva - edge.PE_SHIFT][:size]


def test_table_matches_the_audit_and_the_carrier():
    assert len(edge.PLT) == 24 and len(set(edge.EXPORTS)) == 24
    assert len({got for *_, got in edge.PLT}) == 24
    audit = {}
    with (ROOT / "docs/engine/audio-native/title-audio-callsites.tsv").open(encoding="utf8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            if row["library"] in ("libSceAudioOut", "libSceAudioOut2"):
                audit[row["import"]] = (row["nid"], int(row["plt"], 16))
    assert len(audit) == 24
    for name, nid, export, _ in edge.PLT:
        assert name.startswith("Plt_sceAudioOut")
        assert audit[name[4:]] == (nid, sym(name)), name
        assert export.startswith(b"skylinevice_native_audio_out")


def test_exports_exist_with_the_sysv_abi():
    facade = (ROOT / "crates/skylinevice-arena-host/src/av/sv_audio_facade.rs").read_text(encoding="utf8")
    guest = (ROOT / "crates/sv-audio/src/guest.rs").read_text(encoding="utf8")
    for name, nid, export, _ in edge.PLT:
        export = export.decode()
        declared = re.search(
            r'/// %s %s\n(?:///.*\n)*#\[unsafe\(no_mangle\)\]\npub (?:unsafe )?extern "sysv64" fn %s\('
            % (re.escape(nid), name[4:], export), facade)
        assert declared, export
        entry = export.removeprefix("skylinevice_native_")
        assert re.search(r'/// %s %s[\s\S]{0,400}?extern "sysv64" fn %s\(' % (re.escape(nid), name[4:], entry),
                         guest), entry
    assert facade.count("#[unsafe(no_mangle)]") == 24


def test_in_the_attach_plan():
    arena = (ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py").read_text(encoding="utf8")
    tree = ast.parse(arena)
    imports = [node for node in ast.walk(tree) if isinstance(node, ast.ImportFrom)
               and node.module == "installers.av.attach_ps5_native_audio"]
    assert len(imports) == 1
    assert {(item.name, item.asname) for item in imports[0].names} == {
        ("EXPORTS", "NATIVE_AUDIO"), ("install_native_audio", None)}
    calls = [node for node in ast.walk(tree) if isinstance(node, ast.Call)
             and isinstance(node.func, ast.Name) and node.func.id == "install_native_audio"]
    assert len(calls) == 1, "all output imports must be installed exactly once"
    assert all(isinstance(arg, ast.Name) for arg in calls[0].args)
    assert [arg.id for arg in calls[0].args if isinstance(arg, ast.Name)] == [
        "scene_code", "scene_code_rva", "export_iat_rva", "app_retarget", "read_instructions"]
    assert arena.count("+ NATIVE_AUDIO") == 1
    assert arena.index("+ (REFRESH_BACKING_EXPORT,)") < arena.index("+ NATIVE_AUDIO")


def test_all_audited_device_call_sites_are_retargeted():
    with (ROOT / "docs/engine/audio-native/title-audio-callsites.tsv").open(encoding="utf8") as handle:
        rows = list(csv.DictReader(handle, delimiter="\t"))
    device_rows = [row for row in rows if row["library"] in ("libSceAudioOut", "libSceAudioOut2")]
    assert len(device_rows) == 58
    native = {name[4:] for name, *_ in edge.PLT}
    assert all(row["import"] in native for row in device_rows)
    # The other audited imports remain executing-base consumers, not migrated output.
    remaining = [row for row in rows if row["import"] not in native]
    assert len({row["import"] for row in remaining}) == 37
    assert len([row for row in remaining if row["site"]]) == 64
    assert len([row for row in remaining if not row["site"]]) == 1  # sceVoiceStart


def check_install(read):
    scene, patches = bytearray(b"\xcc" * 7), []
    iat = {export: IAT + 8 * index for index, export in enumerate(edge.EXPORTS)}
    edge.install_native_audio(scene, SCENE, iat.__getitem__,
                              lambda rva, stock, target, opcode: patches.append((rva, stock, target, opcode)),
                              read)
    assert len(patches) == 24 and len(scene) == 7 + 24 * 6
    for index, ((name, _, export, got), (rva, stock, target, opcode)) in enumerate(zip(edge.PLT, patches)):
        assert rva == sym(name) + edge.PE_SHIFT and opcode == b"\xe9"
        # The patched bytes are the stock `jmp [GOT]`.
        assert bytes.fromhex(stock)[:2] == b"\xff\x25"
        assert rva - edge.PE_SHIFT + 6 + struct.unpack("<i", bytes.fromhex(stock)[2:])[0] == got
        # The thunk is `jmp [iat]` of this import's export.
        assert target == SCENE + 7 + 6 * index
        thunk = scene[target - SCENE:target - SCENE + 6]
        assert thunk[:2] == b"\xff\x25"
        assert target + 6 + struct.unpack("<i", thunk[2:])[0] == iat[export]


def test_install_against_the_carrier_bytes():
    check_install(carrier_reader())


def test_install_against_the_retail_elf():
    elf = next((p for p in (ROOT / "_decomp/ps5-retail/eboot.elf",
                            main_checkout() / "_decomp/ps5-retail/eboot.elf") if p.exists()), None)
    if elf is None:
        print("retail ELF not present; checked against the carrier bytes only")
        return
    check_install(elf_reader(elf.read_bytes()))


def test_unexpected_plt_bytes_are_refused():
    read = carrier_reader()

    def tampered(rva, size):
        data = bytearray(read(rva, size))
        if rva == sym("Plt_sceAudioOut2ContextPush") + edge.PE_SHIFT:
            data[2] ^= 0x08  # another GOT slot
        return bytes(data)
    try:
        edge.install_native_audio(bytearray(), SCENE, lambda export: IAT, lambda *args: None, tampered)
    except ValueError as error:
        assert "aII9h5nli9U" in str(error)
    else:
        raise AssertionError("a PLT entry with another GOT slot was accepted")


if __name__ == "__main__":
    for name, test in sorted(globals().items()):
        if name.startswith("test_"):
            test()
    print("native audio owner boundary: ok")
