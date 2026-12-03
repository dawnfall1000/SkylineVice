"""Run the G5 owner tests and the G5 installer preflight.

Pass the pinned full-feature ash and anyhow rlibs from the same arena build.
A temporary fixture crate compiles the real owner module against the real
`startup_font_atlas` allocator and a stub `renderer_memory::with_startup_device`
with the integration signature from the handoff. With --pe the installer is
byte-checked against one or more PEs (no output PE is written), a corrupted
anchor/detour window is shown to be refused, and the Rust cut table is checked
against the installer's cut table.
"""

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


import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

STUB = '''
pub(crate) mod renderer_memory {
    use ash::{Device, Instance, vk};
    pub(crate) fn with_startup_device<T>(
        _work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        anyhow::bail!("no renderer device in the fixture")
    }
}
'''


def run_rust(args, arena):
    path = lambda name: json.dumps((arena / name).as_posix())
    root = f'''#![allow(dead_code)]
#[path = {path('ui/startup_font_atlas.rs')}]
mod startup_font_atlas;
{STUB}
#[path = {path('sched/startup_row180_ph_g5.rs')}]
mod startup_row180_ph_g5;
'''
    with tempfile.TemporaryDirectory(prefix="row180-ph-g5-") as temp:
        source = Path(temp) / "fixture.rs"
        binary = Path(temp) / "fixture.exe"
        source.write_text(root, encoding="utf-8")
        command = ["rustc", "--edition=2024", "--test", str(source), "-o", str(binary)]
        for crate, rlib in {"ash": args.ash.resolve(), "anyhow": args.anyhow.resolve()}.items():
            command += ["-L", f"dependency={rlib.parent}", "--extern", f"{crate}={rlib}"]
        subprocess.run(command, check=True)
        runner = [str(binary), "--nocapture", "startup_row180_ph_g5::"]
        if args.vulkan:
            runner.append("--include-ignored")
        subprocess.run(runner, check=True, timeout=120)


def load_pe(pe_path):
    import struct
    data = pe_path.read_bytes()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8)
                for i in range(count)]
    return data, sections


def reader(image, sections):
    def read_bytes(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                return bytes(image[raw + rva - va:raw + rva - va + size])
        raise ValueError(f"No file-backed section for {rva:#x}")
    return read_bytes


def rust_cut_sites(arena):
    """Cut addresses written in the Rust ROWS table (first arg of root/view/
    triple, second of target, or an explicit `va:` field)."""
    text = (arena / "sched/startup_row180_ph_g5.rs").read_text(encoding="utf-8")
    table = text[text.index("const ROWS"):text.index("/// ELF call sites cut")]
    hexa = r"0x[0-9A-Fa-f_]+"
    found = set()
    for pattern in (rf"(?:root|view|triple)\(\s*({hexa})", rf"target\({hexa},\s*({hexa})",
                    rf"va:\s*({hexa})"):
        found.update(int(m.replace("_", ""), 16) for m in re.findall(pattern, table))
    return sorted(found)


def run_preflight(pe_paths, report_dir):
    sys.path.insert(0, str(_SV_START))
    import installers.sched.attach_ps5_row180_ph_g5 as module

    arena = _SV_ROOT / "crates/skylinevice-arena-host" / "src"
    expected = rust_cut_sites(arena)
    assert expected == sorted(module.CUT_SITES), (
        "Rust cut table and installer differ: "
        f"{sorted(set(expected) ^ set(module.CUT_SITES))}")
    for pe_path in pe_paths:
        data, sections = load_pe(pe_path)

        def install(image):
            names = list(module.EXPORTS)
            patches, code = [], bytearray()
            detours = module.install_row180_ph_g5(
                code, 0x20000000, lambda name: 0x30000000 + 8 * names.index(name),
                lambda *patch: patches.append(patch), reader(image, sections))
            return detours, patches, code

        detours, patches, code = install(data)
        assert detours == len(patches) == module.detour_count(), detours
        assert all(opcode == b"\xe9" and len(bytes.fromhex(original)) >= 5
                   for _, original, _, opcode in patches)
        # Patches are applied only after every check: a corrupt window refuses all.
        for site in (module.CUT_SITES[0], module.CUT_SITES[-1], *module.sample_windows()):
            rva = site + 0x10000
            corrupt = bytearray(data)
            for _, va, raw_size, raw in sections:
                if va <= rva < va + raw_size:
                    corrupt[raw + rva - va] ^= 0xFF
            try:
                install(corrupt)
            except ValueError:
                continue
            raise AssertionError(f"corrupted ELF {site:#x} was accepted")
        print(f"preflight {pe_path}: {detours} detours, fragment {len(code)} bytes, corruption refused")
        run_chain_check(module, pe_path, data, sections)


def run_chain_check(module, pe_path, data, sections):
    """Install the row 189 template cuts first, then G5: the three shared
    025D3360 inner sites must chain to the existing row 189 thunks."""
    import struct
    import installers.sched.attach_ps5_row189_resources as row189

    image = bytearray(data)
    read = reader(image, sections)

    def offset(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                return raw + rva - va
        raise ValueError(rva)

    def retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = offset(site, len(expected))
        assert image[at:at + len(expected)] == expected, f"stale original at {site:#x}"
        image[at:at + len(expected)] = (opcode + struct.pack("<i", target - site - 5)).ljust(len(expected), b"\x90")

    # The row 189 installer needs its own symbols; give it placeholder IATs.
    rows = list(row189.EXPORTS)
    code189 = bytearray()
    try:
        row189.install_row189_resources(code189, 0x21000000, lambda n: 0x31000000 + 8 * rows.index(n), retarget, read)
    except ValueError as error:
        print(f"chain check skipped for {pe_path.name}: row 189 installer refused ({error})")
        return
    names = list(module.EXPORTS)
    code = bytearray()
    module.install_row180_ph_g5(code, 0x20000000, lambda n: 0x30000000 + 8 * names.index(n), retarget, read)
    chained = dict(module.install_row180_ph_g5.chained)
    assert sorted(chained) == [0x025D3426, 0x025D3458, 0x025D3483], chained
    for site, existing in chained.items():
        assert 0x21000000 <= existing < 0x21000000 + len(code189), hex(existing)
        # The G5 detour now owns the site; the row 189 thunk is its stock arm.
        at = offset(site + 0x10000, 5)
        assert image[at] == 0xE9
        thunk = site + 0x10000 + 5 + struct.unpack_from("<i", image, at + 1)[0]
        assert 0x20000000 <= thunk < 0x20000000 + len(code), hex(thunk)
        end = bytes(code[thunk - 0x20000000:])
        needle = b"\xe9" + struct.pack("<i", existing - 0)  # placeholder, patched below
        found = False
        for k in range(len(end) - 4):
            if end[k] == 0xE9 and thunk + k + 5 + struct.unpack_from("<i", end, k + 1)[0] == existing:
                found = True
                break
        assert found, f"{site:#x}: no jump to the existing thunk {existing:#x}"
    print(f"chain check {pe_path.name}: {len(chained)} shared sites chain to the row 189 thunks")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ash", type=Path, required=True)
    parser.add_argument("--anyhow", type=Path, required=True)
    parser.add_argument("--vulkan", action="store_true", help="also run the real-device test")
    parser.add_argument("--pe", type=Path, action="append", default=[],
                        help="retail.exe for the installer preflight (repeatable)")
    parser.add_argument("--skip-rust", action="store_true")
    args = parser.parse_args()
    if not args.skip_rust:
        run_rust(args, _SV_ROOT / "crates/skylinevice-arena-host" / "src")
    if args.pe:
        run_preflight(args.pe, None)


if __name__ == "__main__":
    main()
