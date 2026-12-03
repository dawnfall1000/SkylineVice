"""ELF-only byte scan: every `mov [rip+disp32], r64` in the PS5 text segment -> target global VA, store site, source reg.

Writes target/census/cha/gwriters.tsv (global_va, site_va, reg). Analysis input for indirect_refine.py; no IDA.
"""
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
ELF = REPO / '_decomp/ps5-retail/eboot.elf'
REGS = ['rax', 'rcx', 'rdx', 'rbx', 'rsp', 'rbp', 'rsi', 'rdi', 'r8', 'r9', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15']


def main():
    f = open(ELF, 'rb')
    h = f.read(64)
    phoff, = struct.unpack_from('<Q', h, 32)
    pes, pn = struct.unpack_from('<HH', h, 54)
    f.seek(phoff)
    seg = None
    for _ in range(pn):
        t, fl, off, va, pa, fs, ms, al = struct.unpack('<IIQQQQQQ', f.read(pes)[:56])
        if t == 1 and va == 0:
            seg = (off, fs)
            break
    f.seek(seg[0])
    text = f.read(seg[1])
    pat = re.compile(rb'[\x48\x4c]\x89[\x05\x0d\x15\x1d\x25\x2d\x35\x3d]', re.S)
    out = []
    for m in pat.finditer(text):
        p = m.start()
        rex, _, modrm = text[p], text[p + 1], text[p + 2]
        disp, = struct.unpack_from('<i', text, p + 3)
        reg = ((modrm >> 3) & 7) | (8 if rex & 4 else 0)
        out.append('%X\t%X\t%s' % (p + 7 + disp, p, REGS[reg]))
    dst = Path(sys.argv[1]) if len(sys.argv) > 1 else REPO / 'target/census/cha/gwriters.tsv'
    dst.write_text('\n'.join(out) + '\n')
    print(len(out), dst)


if __name__ == '__main__':
    main()
