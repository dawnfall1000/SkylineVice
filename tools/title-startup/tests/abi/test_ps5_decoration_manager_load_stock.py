"""r377: the load of the decoration blend manager at 064A0782 runs stock after attach.

ArenaAttachAnchor912 (inside sub_64A02C0, called from 0148E620 and 0652D330) used to be a UD2 identity
guard that stopped the title when the native decoration owner was live. Independent ELF literal below;
the staged PE is produced by the shipped attach_ps5_arena.py and must keep the window byte-identical.

usage: py -3.12 tools/title-startup/tests/abi/test_ps5_decoration_manager_load_stock.py [--stock-pe PE] [--elf ELF]
"""

import argparse
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())

# (ELF VA, stock bytes: mov r8,[rip+disp32] RetailDecorationBlendManager 0BF71BD0)
SITES = ((0x064A0782, "4c8b054714ad05"),)


def elf_bytes(data, va, size):
    phoff, = struct.unpack_from("<Q", data, 0x20)
    ent, num = struct.unpack_from("<HH", data, 0x36)
    for i in range(num):
        t, _, off, v, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + ent * i)
        if t == 1 and v <= va < v + fs:
            return data[off + va - v:off + va - v + size]
    raise ValueError(hex(va))


def pe_bytes(data, rva, size):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count, = struct.unpack_from("<H", data, pe + 6)
    first = pe + 24 + struct.unpack_from("<H", data, pe + 20)[0]
    for i in range(count):
        vsize, va, rawsize, raw = struct.unpack_from("<IIII", data, first + 40 * i + 8)
        if va <= rva < va + rawsize:
            return data[raw + rva - va:raw + rva - va + size]
    raise ValueError(hex(rva))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path, default=Path("D:/SkylineVice/target/ps5-boot-current/retail.exe"))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    for va, hexed in SITES:
        want = bytes.fromhex(hexed)
        assert elf_bytes(elf, va, 7) == want, f"ELF {va:#x}"
        assert pe_bytes(stock, va + 0x10000, 7) == want, f"stock PE {va:#x}"
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "attached.exe"
        subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                        str(args.stock_pe), str(out)], check=True, cwd=ROOT)
        staged = out.read_bytes()
    for va, hexed in SITES:
        got = pe_bytes(staged, va + 0x10000, 7)
        assert got == bytes.fromhex(hexed), f"ELF {va:#010x} patched after attach: {got.hex()}"
    print(f"{len(SITES)} decoration manager load is stock after attach")


if __name__ == "__main__":
    main()
