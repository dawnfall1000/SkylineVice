"""r50-r1: find every stock derivation of a 062C5FB0 tile's CPU data VA (no execution).

062C5FB0 fills a tile cell {root wrapper, alias record, data VA}; it never writes cell+0x10.
Callers that need CPU access derive it themselves:  data_va = [[cell] + 8] + 0x18
(wrapper -> backing -> backing+0x18, the console address of the linear texture storage).
This scans the stock ELF .text for `mov rax,[rax+8]; mov rax,[rax+0x18]` and prints the
surrounding instructions plus the enclosing function start.

Usage: py -3.12 r50_r1_datava_sites.py <workspace>
"""
import re
import struct
import sys
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64

ws = Path(sys.argv[1])
data = (ws / '_decomp/ps5-retail/eboot.elf').read_bytes()
o, e, n = struct.unpack_from('<Q14xHH', data, 32)
for i in range(n):
    kind, flags, off, base, _, filesz, *_ = struct.unpack_from('<II6Q', data, o + i * e)
    if kind == 1 and base == 0:
        segoff, seglen = off, min(filesz, 0x08F6A000)
        break
md = Cs(CS_ARCH_X86, CS_MODE_64)
PAT = re.compile(re.escape(bytes.fromhex('488b4008488b4018')))
text = data[segoff:segoff + seglen]


def fstart(va):
    for d in range(0, 0x40000):
        if text[va - d:va - d + 4] == b'\x55\x48\x89\xe5':
            return va - d
    return None


for m in PAT.finditer(text):
    va = m.start()
    # previous instruction (try decoding back 3..8 bytes) and the following store
    prev = ''
    for back in range(3, 9):
        ins = next(md.disasm(text[va - back:va - back + 16], va - back), None)
        if ins and ins.address + ins.size == va:
            prev = f'{ins.mnemonic} {ins.op_str}'
            break
    nxt = list(md.disasm(text[va + 8:va + 8 + 16], va + 8))[:1]
    store = f'{nxt[0].mnemonic} {nxt[0].op_str}' if nxt else ''
    fs = fstart(va)
    print(f'{va:08X}\tfn={fs:08X}\tprev={prev}\tnext={store}' if fs else f'{va:08X}\tfn=?\tprev={prev}\tnext={store}')
