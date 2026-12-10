"""G5 installer test: the eight C25 producer call windows are stock bytes after attach.

GPU-free. Applies `install_row180_ph_g5` to an in-memory copy of the baseline retail PE (patches
written into the copy), then compares each producer call of `064D2A90` against independent ELF
literals (address, bytes, callee) and checks the callee. Also rejects a corrupted window and
checks that no detour overlaps a producer call.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_ph_g5.py --pe <retail.exe>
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
import os
from pathlib import Path
import struct
import sys

# Independent literals from the retail ELF (pseudo-C 064D2A90.c:5333-5706, c25-sites.tsv):
# (call site ELF VA, `call rel32` bytes, callee ELF VA).
C25_PRODUCER_CALLS = (
    (0x064D864B, "e880d20ffc", 0x025D58D0),  # typed grid root, 0x1ADC0 x 100 B
    (0x064D8683, "e848d20ffc", 0x025D58D0),  # typed grid root, 3 * [0C62B9E0] x 76 B
    (0x064D86B7, "e8d412fffa", 0x014C9990),  # structured 0xFFFF x 64 B
    (0x064D86F0, "e84b54e8fa", 0x0135DB40),  # raw view of root 0
    (0x064D8718, "e82354e8fa", 0x0135DB40),  # raw view of root 1
    (0x064D876A, "e82112fffa", 0x014C9990),  # loop: structured 260 x 4 B
    (0x064D87A3, "e8e811fffa", 0x014C9990),  # loop: structured 256 x 16 B
    (0x064D880E, "e87d11fffa", 0x014C9990),  # structured 1 x 68 B, seeded
)
RETIRED_EXPORTS = (b"skylinevice_row180_ph_g5_cut", b"skylinevice_row180_ph_g5_retire")


def load_pe(pe_path):
    data = bytearray(pe_path.read_bytes())
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8)
                for i in range(count)]
    return data, sections


def file_offset(sections, rva, size):
    for _, va, raw_size, raw in sections:
        if va <= rva and rva + size <= va + raw_size:
            return raw + rva - va
    raise ValueError(f"No file-backed section for {rva:#x}")


def attach(module, data, sections):
    """Install on `data` in place; returns (detour count, patched ELF ranges, fragment)."""
    names = list(module.EXPORTS)
    patched, code = [], bytearray()

    def read_bytes(rva, size):
        at = file_offset(sections, rva, size)
        return bytes(data[at:at + size])

    def app_retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = file_offset(sections, site, len(expected))
        assert data[at:at + len(expected)] == expected, f"unexpected bytes at {site:#x}"
        data[at:at + len(expected)] = (opcode + struct.pack("<i", target - site - 5)).ljust(
            len(expected), b"\x90")
        patched.append((site - 0x10000, len(expected)))

    detours = module.install_row180_ph_g5(
        code, 0x20000000, lambda name: 0x30000000 + 8 * names.index(name),
        app_retarget, read_bytes)
    return detours, patched, code


def run_preflight(pe_paths):
    import installers.sched.attach_ps5_row180_ph_g5 as module

    assert not hasattr(module, "_CUTS") and not hasattr(module, "CUT_SITES"), "producer cuts remain"
    assert not hasattr(module, "_TEARDOWN"), "teardown loads of the retired cells remain"
    for name in RETIRED_EXPORTS:
        assert name not in module.EXPORTS, name
    # The installer's own check-only table equals the independent literals.
    assert [(s, o) for s, o in module.C25_PRODUCER_CALLS] == [(s, o) for s, o, _ in C25_PRODUCER_CALLS]
    for pe_path in pe_paths:
        data, sections = load_pe(pe_path)
        baseline = bytes(data)
        detours, patched, code = attach(module, data, sections)
        assert detours == len(patched) == module.detour_count(), detours
        for site, original, callee in C25_PRODUCER_CALLS:
            rva = site + 0x10000
            at = file_offset(sections, rva, 5)
            stock = bytes.fromhex(original)
            # Independent of the installer: bytes before and after attach are the stock call.
            assert baseline[at:at + 5] == stock, f"baseline {site:#x} is not the expected call"
            assert bytes(data[at:at + 5]) == stock, f"{site:#x} patched by an installer"
            target = (site + 5 + struct.unpack("<i", stock[1:])[0]) & 0xFFFFFFFF
            assert target == callee, f"{site:#x} calls {target:#x}, expected {callee:#x}"
            assert not any(a < site + 5 and site < a + n for a, n in patched), (
                f"a detour overlaps the producer call at {site:#x}")
        # A corrupt producer window refuses the whole attach (it is byte-checked, not patched).
        for site, _, _ in (C25_PRODUCER_CALLS[0], C25_PRODUCER_CALLS[-1]):
            corrupt = bytearray(baseline)
            corrupt[file_offset(sections, site + 0x10000, 1)] ^= 0xFF
            try:
                attach(module, corrupt, sections)
            except ValueError:
                continue
            raise AssertionError(f"corrupted producer window {site:#x} was accepted")
        # Every other detour still refuses a corrupt window.
        for site in module.sample_windows():
            corrupt = bytearray(baseline)
            corrupt[file_offset(sections, site + 0x10000, 1)] ^= 0xFF
            try:
                attach(module, corrupt, sections)
            except ValueError:
                continue
            raise AssertionError(f"corrupted ELF {site:#x} was accepted")
        print(f"{pe_path}: {detours} detours, 8 C25 producer calls are stock bytes after attach, "
              f"fragment {len(code)} bytes")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pe", type=Path, action="append", default=[],
                        help="baseline retail.exe (default: $SKYLINEVICE_BASELINE_PE)")
    args = parser.parse_args()
    pes = args.pe or ([Path(os.environ["SKYLINEVICE_BASELINE_PE"])]
                      if os.environ.get("SKYLINEVICE_BASELINE_PE") else [])
    if not pes:
        sys.exit("pass --pe or set SKYLINEVICE_BASELINE_PE")
    run_preflight(pes)
    print("ok")


if __name__ == "__main__":
    main()
