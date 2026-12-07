"""r48-o1: direct call/jmp rel32 xrefs to ELF VAs in the stock PS5 retail ELF (no execution).

Usage: py -3.12 -I r48_o1_xrefs.py <workspace> 0x01BCBCD0 [0x... ...]
"""
import struct
import sys
from pathlib import Path

import numpy as np

ws = Path(sys.argv[1])
targets = [int(t, 0) for t in sys.argv[2:]]
data = (ws / '_decomp/ps5-retail/eboot.elf').read_bytes()
o, e, n = struct.unpack_from('<Q14xHH', data, 32)
text_end = 0x08F6A000
for i in range(n):
    kind, flags, off, base, _, filesz, *_ = struct.unpack_from('<II6Q', data, o + i * e)
    if kind == 1 and base == 0:
        seg = np.frombuffer(data, dtype=np.uint8, count=min(filesz, text_end), offset=off)
        break
size = len(seg)
for t in targets:
    hits = []
    for op in (0xE8, 0xE9):
        pos = np.nonzero(seg[:size - 5] == op)[0]
        rel = (seg[pos + 1].astype(np.int64) | (seg[pos + 2].astype(np.int64) << 8)
               | (seg[pos + 3].astype(np.int64) << 16) | (seg[pos + 4].astype(np.int64) << 24))
        rel = np.where(rel >= 1 << 31, rel - (1 << 32), rel)
        dest = pos + 5 + rel
        for p in pos[dest == t]:
            hits.append((int(p), 'call' if op == 0xE8 else 'jmp'))
    print(f'{t:08X}: ' + ' '.join(f'{p:08X}/{k}' for p, k in sorted(hits)))
