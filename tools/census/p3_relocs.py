"""Write relative.u64 (pairs r_offset, r_addend as u64) from the pinned PS5 ELF for tools/ida/ps5_indirect_cha.py.

py -3 tools/census/p3_relocs.py <eboot.elf> <out relative.u64>
Pure Python, no IDA.
"""
import struct
import sys
from pathlib import Path

data = Path(sys.argv[1]).read_bytes()
phoff, = struct.unpack_from('<Q', data, 32)
phsz, nph = struct.unpack_from('<HH', data, 54)
segs, dyn, sce = [], None, None
for i in range(nph):
    kind, flags, off, va, _, size, _, _ = struct.unpack_from('<II6Q', data, phoff + i * phsz)
    if kind == 1:
        segs.append((va, va + size, off))
    if kind == 2:
        dyn = (off, size)
    if kind == 0x61000000:
        sce = (off, size)
tags = dict(struct.iter_unpack('<QQ', memoryview(data)[dyn[0]:dyn[0] + dyn[1] - dyn[1] % 16]))
tables = []
if 7 in tags and tags.get(9) == 24:
    t, sz = tags[7], tags.get(8, 0)
    for lo, hi, base in segs:
        if sz and lo <= t and t + sz <= hi:
            tables.append((base + t - lo, sz))
            break
if sce:
    st, sz = tags.get(0x6100002F, -1), tags.get(0x61000031, 0)
    if 0 <= st <= st + sz <= sce[1] and sz:
        tables.append((sce[0] + st, sz))
rel = {}
for off, sz in tables:
    for site, info, addend in struct.iter_unpack('<QQq', memoryview(data)[off:off + sz]):
        if info == 8:
            rel[site] = addend
out = bytearray()
for k in sorted(rel):
    out += struct.pack('<QQ', k, rel[k] & (2**64 - 1))
Path(sys.argv[2]).write_bytes(out)
print(len(rel), 'relative relocs')
