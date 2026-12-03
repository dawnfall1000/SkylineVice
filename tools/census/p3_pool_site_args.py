"""p3: decode the argument setup in front of every pool-sink producer site (static).

For each site (call to 01BCBCD0 / 01BCA490 / 01BC6540 / 08516FE0 / 01BCADB0 / 040D4180 ...)
prints the call target and the instructions that write the register arguments within a
short backwards window of the same basic block, so the cfg (initial data) argument of
01BCBCD0 and the transient/immediate arm selectors can be classified without a boot.

usage: python -I p3_pool_site_args.py ELF SITES.txt [window_bytes]
"""
import struct
import sys

from capstone import CS_ARCH_X86, CS_MODE_64, Cs
from capstone.x86 import X86_OP_REG


def load(path):
    d = open(path, "rb").read()
    phoff, = struct.unpack_from("<Q", d, 0x20)
    phentsize, phnum = struct.unpack_from("<HH", d, 0x36)
    segs = []
    for i in range(phnum):
        t, fl, off, va, pa, fsz, msz, al = struct.unpack_from("<IIQQQQQQ", d, phoff + i * phentsize)
        if t == 1:
            segs.append((va, fsz, off))
    return d, segs


def va_bytes(d, segs, va, n):
    for sva, fsz, off in segs:
        if sva <= va < sva + fsz:
            return d[off + va - sva: off + va - sva + n]
    return None


def main():
    elf, sites = sys.argv[1], sys.argv[2]
    window = int(sys.argv[3]) if len(sys.argv) > 3 else 96
    d, segs = load(elf)
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True
    for line in open(sites):
        s = line.split()
        if not s:
            continue
        site = int(s[0], 16)
        best = None
        for back in range(window, 0, -1):  # resync: choose the decode start that lands a call exactly on `site`
            start = site - back
            code = va_bytes(d, segs, start, back + 5)
            if code is None:
                continue
            ins = list(md.disasm(code, start))
            if ins and ins[-1].address == site and ins[-1].mnemonic == "call":
                best = ins
                break
        if not best:
            print(f"{site:08X}  <no decode>")
            continue
        call = best[-1]
        print(f"{site:08X}  call {call.op_str}")
        for i in best[-14:-1]:
            print(f"    {i.address:08X}  {i.mnemonic} {i.op_str}")


main()
