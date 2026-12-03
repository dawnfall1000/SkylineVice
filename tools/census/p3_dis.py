"""p3: linear disassembly of an ELF VA range. usage: p3_dis.py ELF VA LEN"""
import struct
import sys

from capstone import CS_ARCH_X86, CS_MODE_64, Cs

d = open(sys.argv[1], "rb").read()
phoff, = struct.unpack_from("<Q", d, 0x20)
es, n = struct.unpack_from("<HH", d, 0x36)
segs = []
for i in range(n):
    t, fl, off, va, pa, fsz, msz, al = struct.unpack_from("<IIQQQQQQ", d, phoff + i * es)
    if t == 1:
        segs.append((va, fsz, off))
va = int(sys.argv[2], 16)
ln = int(sys.argv[3], 16)
for s, f, o in segs:
    if s <= va < s + f:
        code = d[o + va - s: o + va - s + ln]
        break
for i in Cs(CS_ARCH_X86, CS_MODE_64).disasm(code, va):
    print(f"{i.address:08X} {i.mnemonic} {i.op_str}")
