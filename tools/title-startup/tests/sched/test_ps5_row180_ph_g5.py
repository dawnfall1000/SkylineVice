"""Run the G5 owner tests and the G5 installer preflight.

Run the locked release tests in the real arena crate, including its workspace
allocator and owner dependencies. With --pe, also verify the installer against
one or more PEs without writing an output PE, reject a corrupted window, and
check the Rust cut table against the installer's cut table.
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
from pathlib import Path
import re
import subprocess
import sys


def run_rust(args):
    command = ["cargo", "test", "--locked", "--release", "-p",
               "skylinevice-arena-host", "--lib", "startup_row180_ph_g5",
               "--", "--test-threads=1"]
    if args.vulkan:
        command.append("--include-ignored")
    subprocess.run(command, cwd=_SV_ROOT, check=True)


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
    """Cut addresses of the Rust ROWS table: the first `elf32!` symbol of every
    root/view row and every explicit `va:` field, resolved through the symbols."""
    from installers.symbols import sym
    text = (arena / "sched/startup_row180_ph_g5.rs").read_text(encoding="utf-8")
    table = text[text.index("static ROWS"):text.index("/// ELF call sites cut")]
    found = set()
    for pattern in (r'(?:root|view)\(\s*elf32!\("(\w+)"\)', r'va:\s*elf32!\("(\w+)"\)'):
        found.update(sym(name) for name in re.findall(pattern, table))
    return sorted(found)


def run_preflight(pe_paths, report_dir):
    sys.path.insert(0, str(_SV_START))
    import installers.sched.attach_ps5_row180_ph_g5 as module

    arena = _SV_ROOT / "crates/skylinevice-arena-host" / "src"
    expected = rust_cut_sites(arena)
    # p2/phg45: only the eight C25 producer cuts remain.
    assert len(expected) == 8, expected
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
    """p2/phg45: G5 no longer cuts the three shared 025D3360 inner sites. Phase 2 (banks)
    removed the row 189 template installer, so there is no chain left to check."""
    try:
        import installers.sched.attach_ps5_row189_resources as row189
    except ImportError:
        print(f"chain check skipped for {pe_path.name}: no row 189 template installer")
        return
    from installers.symbols import sym

    shared = {sym("Row189ResourcesRoot"), sym("Row189ResourcesRoot2"), sym("Row189ResourcesRoot3")}
    assert not shared & set(module.CUT_SITES), "G5 still cuts a 025D3360 inner root"
    patched = []
    names = list(module.EXPORTS)
    module.install_row180_ph_g5(bytearray(), 0x20000000, lambda n: 0x30000000 + 8 * names.index(n),
                                lambda site, *_: patched.append(site - 0x10000), reader(data, sections))
    assert not shared & set(patched) and module.install_row180_ph_g5.chained == []
    assert row189.EXPORTS, "row 189 installer still importable"
    print(f"chain check {pe_path.name}: the shared 025D3360 roots stay with row 189")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--vulkan", action="store_true", help="also run the real-device tests")
    parser.add_argument("--pe", type=Path, action="append", default=[],
                        help="retail.exe for the installer preflight (repeatable)")
    parser.add_argument("--skip-rust", action="store_true")
    args = parser.parse_args()
    if not args.skip_rust:
        run_rust(args)
    if args.pe:
        run_preflight(args.pe, None)


if __name__ == "__main__":
    main()
