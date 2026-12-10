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
from collections import Counter
import re
import struct
import subprocess

import installers.av.attach_ps5_native_audio as edge
from installers.symbols import sym

ROOT = _SV_ROOT
SCENE, IAT = 0x10010000, 0x10020000
DEVICE_LIBS = {"libSceAudioOut": 5, "libSceAudioOut2": 19}
SERVICE_MODULES = {"libSceAjm": "ajm", "libSceAcm": "acm", "libSceAvPlayer": "avplayer",
                   "libSceVoice": "voice"}
IMPORT_COUNTS = DEVICE_LIBS | {"libSceAjm": 13, "libSceAcm": 6, "libSceAvPlayer": 15, "libSceVoice": 3}
IMPORT_COUNT = 61
SITE_COUNT = 122


def audited_rows():
    with (ROOT / "docs/engine/audio-native/title-audio-callsites.tsv").open(encoding="utf8") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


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
    names = {name for name, *_ in edge.PLT}
    rows = {}
    with (ROOT / "tools/title-startup/installers/retail-1.0-symbols.tsv").open(encoding="utf8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            if row["name"] in names:
                va = int(row["va"], 16)
                assert va not in rows and row["kind"] == "site" and int(row["size"]) == 16, row
                rows[va] = bytes.fromhex(row["stock_bytes"])
    assert len(rows) == IMPORT_COUNT
    return lambda rva, size: rows[rva - edge.PE_SHIFT][:size]


def test_table_matches_the_audit_and_the_carrier():
    assert len(edge.PLT) == len(set(edge.EXPORTS)) == IMPORT_COUNT
    assert len({got for *_, got in edge.PLT}) == IMPORT_COUNT
    audit = {}
    for row in audited_rows():
        identity = (row["nid"], int(row["plt"], 16), row["library"])
        assert audit.setdefault(row["import"], identity) == identity, row
    assert Counter(library for _, _, library in audit.values()) == IMPORT_COUNTS
    assert len({va for _, va, _ in audit.values()}) == IMPORT_COUNT
    assert {name[4:] for name, *_ in edge.PLT} == audit.keys()
    assert edge.EXPORTS == tuple(export for _, _, export, _ in edge.PLT)
    for name, nid, export, _ in edge.PLT:
        assert name.startswith("Plt_")
        assert audit[name[4:]][:2] == (nid, sym(name)), name

    # The original 24 exports were ordered by PLT address, before any service imports.
    device = sorted((va, name) for name, (_, va, lib) in audit.items() if lib in DEVICE_LIBS)
    assert [name[4:] for name, *_ in edge.PLT[:24]] == [name for _, name in device]


def test_exports_exist_with_the_sysv_abi():
    facade = (ROOT / "crates/skylinevice-arena-host/src/av/sv_audio_facade.rs").read_text(encoding="utf8")
    crate_src = ROOT / "crates/sv-audio/src"
    guest = (crate_src / "guest.rs").read_text(encoding="utf8")
    sources = {lib: (crate_src / f"{module}.rs").read_text(encoding="utf8")
               for lib, module in SERVICE_MODULES.items()}
    libraries = {row["import"]: row["library"] for row in audited_rows()}
    for name, nid, export, _ in edge.PLT:
        name = name[4:]
        export = export.decode()
        service = sources.get(libraries[name])
        source = facade if service is None else service
        declaration = re.search(
            r'^((?:///[^\n]*\n)+)' + (r'#\[unsafe\(no_mangle\)\]\n' if service is None else '') +
            r'pub (?:unsafe )?extern "sysv64" fn %s\(' % re.escape(export), source, re.M)
        assert declaration, export
        assert re.search(r'\b%s\b' % re.escape(name), declaration[1]) and nid in declaration[1], export
        if service is not None:
            wrappers = (ROOT / "crates/skylinevice-arena-host/src/av/sv_audio_services.rs").read_text(encoding="utf8")
            assert re.search(r'#\[unsafe\(no_mangle\)\]\s+pub (?:unsafe )?extern "sysv64" fn %s\(' % re.escape(export), wrappers), export
        if service is None:
            entry = export.removeprefix("skylinevice_native_")
            assert re.search(r'/// %s %s[\s\S]{0,400}?extern "sysv64" fn %s\('
                             % (re.escape(nid), re.escape(name), re.escape(entry)), guest), entry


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
    assert len(calls) == 1, "all audio imports must be installed together exactly once"
    assert all(isinstance(arg, ast.Name) for arg in calls[0].args)
    assert [arg.id for arg in calls[0].args if isinstance(arg, ast.Name)] == [
        "scene_code", "scene_code_rva", "export_iat_rva", "app_retarget", "read_instructions"]
    assert arena.count("+ NATIVE_AUDIO") == 1
    assert arena.index("+ (REFRESH_BACKING_EXPORT,)") < arena.index("+ NATIVE_AUDIO")


def test_all_audited_call_sites_are_retargeted():
    rows = audited_rows()
    patched = check_install(carrier_reader())
    assert {sym(f"Plt_{row['import']}") + edge.PE_SHIFT for row in rows} == patched
    sites = [row for row in rows if row["site"]]
    assert len(sites) == len({row["site"] for row in sites}) == SITE_COUNT
    assert sum(row["library"] in DEVICE_LIBS for row in sites) == 58
    assert [(row["import"], row["kind"]) for row in rows if not row["site"]] == [("sceVoiceStart", "none")]


def check_install(read):
    scene, patches = bytearray(b"\xcc" * 7), []
    iat = {export: IAT + 8 * index for index, export in enumerate(edge.EXPORTS)}
    edge.install_native_audio(scene, SCENE, iat.__getitem__,
                              lambda rva, stock, target, opcode: patches.append((rva, stock, target, opcode)),
                              read)
    assert len(patches) == IMPORT_COUNT and len(scene) == 7 + IMPORT_COUNT * 6
    for index, ((name, _, export, got), (rva, stock, target, opcode)) in enumerate(zip(edge.PLT, patches)):
        assert rva == sym(name) + edge.PE_SHIFT and opcode == b"\xe9"
        # The patched bytes are the stock `jmp [GOT]`.
        assert bytes.fromhex(stock) == read(rva, 6)
        assert bytes.fromhex(stock)[:2] == b"\xff\x25"
        assert rva - edge.PE_SHIFT + 6 + struct.unpack("<i", bytes.fromhex(stock)[2:])[0] == got
        # The thunk is `jmp [iat]` of this import's export.
        assert target == SCENE + 7 + 6 * index
        thunk = scene[target - SCENE:target - SCENE + 6]
        assert thunk[:2] == b"\xff\x25"
        assert target + 6 + struct.unpack("<i", thunk[2:])[0] == iat[export]
    return {rva for rva, *_ in patches}


def test_install_against_the_carrier_bytes():
    check_install(carrier_reader())


def test_install_against_the_retail_elf():
    elf = next((p for p in (ROOT / "_decomp/ps5-retail/eboot.elf",
                            main_checkout() / "_decomp/ps5-retail/eboot.elf") if p.exists()), None)
    if elf is None:
        print("retail ELF not present; checked against the carrier bytes only")
        return
    read = elf_reader(elf.read_bytes())
    patched = check_install(read)
    carrier = carrier_reader()
    for rva in patched:
        assert read(rva, 16) == carrier(rva, 16), hex(rva)
    for row in audited_rows():
        if row["site"]:
            site = int(row["site"], 16) + edge.PE_SHIFT
            data = read(site, 5)
            assert data[0] == {"call": 0xe8, "tail_jump": 0xe9}[row["kind"]], row
            target = site + 5 + struct.unpack_from("<i", data, 1)[0]
            assert target == int(row["plt"], 16) + edge.PE_SHIFT and target in patched, row
    print(f"retail ELF: verified {len(patched)} PLTs and {SITE_COUNT} direct call/jump sites")


def test_unexpected_plt_bytes_are_refused():
    read = carrier_reader()
    scene, patches = bytearray(), []

    def tampered(rva, size):
        data = bytearray(read(rva, size))
        if rva == sym("Plt_sceVoiceGetBitRate") + edge.PE_SHIFT:
            data[2] ^= 0x08  # another GOT slot
        return bytes(data)
    try:
        edge.install_native_audio(scene, SCENE, lambda export: IAT, lambda *args: patches.append(args), tampered)
    except ValueError as error:
        assert "cJLufzou6bc" in str(error)
    else:
        raise AssertionError("a PLT entry with another GOT slot was accepted")
    assert not scene and not patches, "invalid service PLT must not leave a partial migration"


if __name__ == "__main__":
    for name, test in sorted(globals().items()):
        if name.startswith("test_"):
            test()
    print("native audio owner boundary: ok")
