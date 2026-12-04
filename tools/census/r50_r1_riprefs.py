"""r50-r1: RIP-relative data references into an ELF VA range (stock PS5 retail ELF, no execution).

Usage: py -3.12 -I r50_r1_riprefs.py <workspace> <lo_hex> <hi_hex>
Candidates are 4-byte displacements whose (end-of-instruction) target falls in [lo,hi) for an
instruction ending 0..5 bytes after the displacement; each is confirmed by capstone decoding the
instruction that contains it. Prints `insn_va  target  mnemonic op_str`.
"""
import re
import struct
import sys
from pathlib import Path

import numpy as np
from capstone import Cs, CS_ARCH_X86, CS_MODE_64

ws = Path(sys.argv[1])
lo, hi = int(sys.argv[2], 16), int(sys.argv[3], 16)
data = (ws / '_decomp/ps5-retail/eboot.elf').read_bytes()
o, e, n = struct.unpack_from('<Q14xHH', data, 32)
text_end = 0x08F6A000
for i in range(n):
    kind, flags, off, base, _, filesz, *_ = struct.unpack_from('<II6Q', data, o + i * e)
    if kind == 1 and base == 0:
        seg = np.frombuffer(data, dtype=np.uint8, count=min(filesz, text_end), offset=off)
        segoff = off
        break
size = len(seg) - 8
d = (seg[0:size].astype(np.int64) | (seg[1:size + 1].astype(np.int64) << 8)
     | (seg[2:size + 2].astype(np.int64) << 16) | (seg[3:size + 3].astype(np.int64) << 24))
d = np.where(d >= 1 << 31, d - (1 << 32), d)
pos = np.arange(size, dtype=np.int64)
md = Cs(CS_ARCH_X86, CS_MODE_64)
seen = set()
for k in range(0, 6):  # immediate bytes after the displacement
    t = pos + 4 + k + d
    for p in np.nonzero((t >= lo) & (t < hi))[0]:
        p = int(p)
        for s in range(max(0, p - 7), p):
            ins = next(md.disasm(data[segoff + s:segoff + s + 16], s), None)
            if not ins or ins.address + ins.size != p + 4 + k:
                continue
            m = re.search(r'\[rip ([+-]) (0x[0-9a-f]+)\]', ins.op_str)
            if not m:
                continue
            dd = int(m.group(2), 16) * (1 if m.group(1) == '+' else -1)
            tgt = ins.address + ins.size + dd
            if lo <= tgt < hi and ins.address not in seen:
                seen.add(ins.address)
                print(f'{ins.address:08X}  {tgt:08X}  {ins.mnemonic} {ins.op_str}')
            break
