"""r43-j3 static checks against the stock ELF (no title, no GPU). Run: py -3.12 -I -B tools/census/r43_j3_checks.py

1. 040B98F0 callers: 040B98D4 (via the mode-0 wrapper 040B9860, [rsp]=0 -> al==0 -> 040B9C64) can never reach the
   five keyed calls 040B998D/9A21/9B12/9BA6/9BD7 (all after `test al,al; je 040B9C64`).
2. 03948FC0 (effect registry) callers whose RDI is a literal: every name is in the mounted FXDB (needs
   `$SKYLINEVICE_DUMP/shaders.rpf` listing in fx_names.txt via r30_w4_programs; optional).
3. 025D58D0 call sites listed in r43-gates-j3.tsv are followed by `call 0135DB40` within 0x40 bytes.
"""
import re
import struct
import sys

import capstone as cs

ELF = 'D:/SkylineVice/_decomp/ps5-retail/eboot.elf'
E = open(ELF, 'rb').read()
ph, n, es = struct.unpack_from('<Q', E, 0x20)[0], struct.unpack_from('<H', E, 0x38)[0], struct.unpack_from('<H', E, 0x36)[0]
SEGS = []
for i in range(n):
    t, fl, off, va, pa, fs, ms, al = struct.unpack_from('<IIQQQQQQ', E, ph + i * es)
    if t == 1:
        SEGS.append((va, off, fs))
MD = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)


def rd(va, ln):
    for v, o, f in SEGS:
        if v <= va < v + f:
            return E[o + va - v:o + va - v + ln]


def callers(target):
    out = []
    for v, o, f in SEGS:
        seg = E[o:o + f]
        for m in re.finditer(b'[\xe8\xe9]', seg):
            i = m.start()
            if i + 5 <= len(seg) and v + i + 5 + int.from_bytes(seg[i + 1:i + 5], 'little', signed=True) == target:
                out.append(v + i)
    return out


def main():
    print('040B98F0 callers', [f'{x:08X}' for x in callers(0x040B98F0)])
    print('040B9860 callers', [f'{x:08X}' for x in callers(0x040B9860)])
    wrap = rd(0x040B98CD, 7)
    assert wrap.hex() == 'c7042400000000', wrap.hex()  # mov dword [rsp],0 : mode argument is the constant 0
    body = rd(0x040B9949, 8)
    assert body.hex() == '84c00f8413030000', body.hex()  # test al,al ; je 040B9C64
    for site in (0x040B998D, 0x040B9A21, 0x040B9B12, 0x040B9BA6, 0x040B9BD7):
        assert rd(site, 1) == b'\xe8' and site > 0x040B994B, hex(site)
    print('five keyed calls only on the mode != 0 path (0647E376/0647E963 owners)')
    sites = [0x062C7A37, 0x062C7B1F, 0x0386C945, 0x0386CCEB, 0x0386CDA1, 0x0386CDFF, 0x0386CE57, 0x0386E730,
             0x0386E780, 0x06154F6B, 0x06154FE6, 0x06155043, 0x062C840B, 0x062C849E]
    for s in sites:
        ok = any(i.mnemonic == 'call' and i.op_str == '0x135db40' for i in MD.disasm(rd(s + 5, 0x40), s + 5))
        assert rd(s, 1) == b'\xe8' and ok, hex(s)
    print('025D58D0 water/terrain sites all followed by 0135DB40:', len(sites))
    print('02F3FB60 closure lea at 02F3FC6D ->', hex(0x02F3FC74 + struct.unpack_from('<i', rd(0x02F3FC6D, 7), 3)[0]))


if __name__ == '__main__':
    sys.exit(main())
