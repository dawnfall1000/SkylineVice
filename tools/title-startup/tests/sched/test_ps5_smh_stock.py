"""r310: the row-180 SMH owner is gone; every SMH window stays stock after a full attach.

    py -3.12 -B tools/title-startup/tests/sched/test_ps5_smh_stock.py [--elf E] [--baseline PE]

Runs the complete installer chain (``attach_ps5_arena.attach``) in-process on the
stock baseline conversion, then reads back each former SMH guard, spec, draw-entry
arm, warm thunk and anchor window. The 16-byte literals are the independent ELF
bytes of ``docs/engine/ps5-smh-instance-pool-sites.tsv`` (not the symbol carrier):
the window must equal them in the ELF, in the stock PE and in the attached PE.
GPU-free; never boots. The baseline defaults to ``SKYLINEVICE_BASELINE_PE`` or
``target/ps5-boot-current/retail.exe`` under the repo root.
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
import struct
from pathlib import Path

SHIFT = 0x10000
# ELF VA -> 16 stock bytes, role (sites.tsv rows; verdicts i / ii, none iv).
GUARDS = {
    0x0628A6D1: ("4c8b25c0be3e084531f631db498d0444", "mask-list read, sub_628A6A0"),
    0x0423AB27: ("488b155ab8430a48b900000000ffffff", "instance insertion pool pop, sub_423A150"),
    0x0423B6EF: ("8b15dbae430a8d72ff8b0dd6ae430a48", "handle-ring pop, sub_423A150"),
    0x011ABFC8: ("488b35b9a34c0d4c2b3e8b4e084c89f8", "release A, sub_11ABD60"),
    0x011BBEF7: ("488b358aa44b0d482b1e8b4e084889d8", "release B, sub_11BBD90"),
    0x08B89A35: ("f00fc10debcbae05488b05dccbae0541", "scratch reservation, ReserveHairKeyBankSlot"),
    0x0626EC20: ("488b1561774008c1e910034a103b4a0c", "migration restore, sub_626DF90"),
    0x0626EF80: ("8b05ca75400889c1f7d0c1e91ca9ffff", "migration backing request, sub_626DF90"),
    0x0647E7C0: ("554889e5415741564154534883ec204c", "RecreateHairResourceTails prologue"),
    0x064DE872: ("8b1d7c7d190849bb00000000ffffffff", "teardown read, ShutdownRetailCRenderer"),
}
SPECS = {
    0x0647E19C: ("e87f9c4cfd8b1de95dc9043b1d5f2da8", "call InitializeRetailSmhRegistry 03947E20"),
    0x0626E3F7: ("f68010ffffff067409488b05c16f5508", "before history resets, sub_626DF90"),
    0x0626E6C1: ("488b05c07c4008c5f857c0c5f811052c", "pool capacity read, sub_626DF90"),
}
OTHER = {
    0x02524448: ("e8a3000000488b384885ff741f8a400c", "draw-entry call 025244F0 (kind 2/4/8/16)"),
    0x025244A3: ("e848000000488b384885ff0f84f3feff", "draw-entry call 025244F0 (kind 3)"),
    0x025242C0: ("554889e54157415641554154534883ec", "WarmRetailSmhDrawRecipeTechniques prologue"),
    0x0647E1A1: ("8b1de95dc9043b1d5f2da805760c3b1d", "continuation after 03947E20"),
    0x0626E69B: ("31c08905117f40088905eb7e40088905", "active-count clears"),
    0x0626E6C8: ("c5f857c0c5f811052c7f4008c5f81105", "after pool read"),
    0x0626E6F4: ("3d002000000f42c8c5a22ac1c5fa5905", "capacity clamp"),
    0x0626E71E: ("e8fd9d23fb8b0daf7d4008448b35b47d", "call 014A8520 frame arena alloc"),
    0x0628A6C2: ("8b05ccbe3e084885c00f841f0200004c", "zero-active branch"),
    0x0628A8F0: ("31db4531f64c893504bd3e0848891d05", "mask publication"),
}
WINDOWS = {**GUARDS, **SPECS, **OTHER}


def elf_reader(path):
    data = path.read_bytes()
    phoff, = struct.unpack_from("<Q", data, 0x20)
    size, count = struct.unpack_from("<HH", data, 0x36)
    loads = [struct.unpack_from("<IIQQQQQQ", data, phoff + i * size) for i in range(count)]
    loads = [(va, off, fs) for kind, _, off, va, _, fs, _, _ in loads if kind == 1]

    def read(va, n):
        for v, o, fs in loads:
            if v <= va and va + n <= v + fs:
                return data[o + va - v:o + va - v + n]
        raise ValueError(f"unbacked ELF VA {va:08X}")
    return read


def pe_reader(pe):
    nt, = struct.unpack_from("<I", pe, 0x3C)
    count, = struct.unpack_from("<H", pe, nt + 6)
    opt, = struct.unpack_from("<H", pe, nt + 20)
    sections = [struct.unpack_from("<III", pe, nt + 24 + opt + 40 * i + 12) for i in range(count)]

    def read(va, n):
        rva = va + SHIFT
        for start, raw, off in sections:
            if start <= rva and rva + n <= start + raw:
                return bytes(pe[off + rva - start:off + rva - start + n])
        raise ValueError(f"unbacked RVA {rva:08X}")
    return read


def literals(elf):
    assert len(GUARDS) == 10 and len(SPECS) == 3, "ten guards and three specs"
    for va, (raw, role) in WINDOWS.items():
        assert len(raw) == 32, hex(va)
        assert elf(va, 16).hex() == raw, f"ELF {va:08X} ({role}): {elf(va, 16).hex()} != {raw}"
    print(f"ELF: {len(WINDOWS)} SMH windows match the independent literals")


def removed_owner():
    installers = _SV_START / "installers"
    gone = ("sched/attach_ps5_row180_smh.py", "sched/attach_ps5_row180_smh_draw_entry.py")
    assert not any((installers / name).exists() for name in gone), "SMH installer still present"
    arena = (installers / "abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    for token in ("install_row180_smh", "ROW180_SMH", "skylinevice_prepare_row180_smh",
                  "skylinevice_row180_smh_"):
        assert token not in arena, token
    print("installer chain: no SMH installer, export or call left")


def attached(baseline):
    from installers.abi.attach_ps5_arena import attach
    stock = baseline.read_bytes()
    stock_read = pe_reader(stock)
    for va, (raw, role) in WINDOWS.items():
        assert stock_read(va, 16).hex() == raw, f"stock PE {va:08X} ({role})"
    staged = attach(bytearray(stock))
    read = pe_reader(staged)
    bad = [(va, role, read(va, 16).hex()) for va, (raw, role) in WINDOWS.items() if read(va, 16).hex() != raw]
    assert not bad, "\n".join(f"attached PE {va:08X} ({role}) patched: {got}" for va, role, got in bad)
    print(f"attached PE: {len(GUARDS)} guard + {len(SPECS)} spec + {len(OTHER)} arm/anchor windows are stock bytes")


def main():
    root = _SV_ROOT
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--elf", type=Path, default=root / "_decomp/ps5-retail/eboot.elf")
    parser.add_argument("--baseline", type=Path, default=Path(os.environ.get(
        "SKYLINEVICE_BASELINE_PE", root / "target/ps5-boot-current/retail.exe")))
    args = parser.parse_args()
    literals(elf_reader(args.elf))
    removed_owner()
    attached(args.baseline)
    print("OK")


if __name__ == "__main__":
    main()
