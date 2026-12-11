"""Offline original-ELF evidence helper; no title execution or database writes."""
import argparse
import hashlib
import json
import re
import struct
from pathlib import Path
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86_const import X86_OP_MEM, X86_REG_RIP

p = argparse.ArgumentParser()
p.add_argument('--elf', default='D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
p.add_argument('--range', nargs=2, type=lambda s: int(s, 16))
p.add_argument('--refs', nargs=2, type=lambda s: int(s, 16))
p.add_argument('--out')
a = p.parse_args()
b = Path(a.elf).read_bytes()
phoff = struct.unpack_from('<Q', b, 32)[0]
phsize, phnum = struct.unpack_from('<HH', b, 54)
segs = []
for i in range(phnum):
    typ, flags, off, va, _, fs, _, _ = struct.unpack_from('<IIQQQQQQ', b, phoff+i*phsize)
    if typ == 1:
        segs.append((off, va, fs, flags))
md = Cs(CS_ARCH_X86, CS_MODE_64)
md.detail = True
lines = [f'# ELF SHA256 {hashlib.sha256(b).hexdigest()}']
def render(ins):
    return f'{ins.address:08X}: {ins.bytes.hex():32} {ins.mnemonic} {ins.op_str}'.rstrip()
if a.range:
    lo, hi = a.range
    for off, va, fs, flags in segs:
        if va <= lo < hi <= va+fs:
            lines += [render(ins) for ins in md.disasm(b[off+lo-va:off+hi-va], lo)]
            break
if a.refs:
    lo, hi = a.refs
    found = {}
    for off, va, fs, flags in segs:
        if not flags & 1:
            continue
        for m in re.finditer(rb'[\x05\x0d\x15\x1d\x25\x2d\x35\x3d]', b[off:off+fs]):
            pos = off+m.start()
            if pos+5 > off+fs:
                continue
            disp = struct.unpack_from('<i', b, pos+1)[0]
            for tail in (0, 1, 2, 4):
                target = va+pos-off+5+tail+disp
                if not lo <= target < hi:
                    continue
                for back in range(1, 6):
                    st = pos-back
                    ins = next(md.disasm(b[st:st+15], va+st-off, count=1), None)
                    if not ins or ins.address+ins.size != va+pos-off+5+tail:
                        continue
                    if any(op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP and ins.address+ins.size+op.mem.disp == target for op in ins.operands):
                        found[ins.address] = render(ins)+f' # -> {target:08X} [candidate; validate instruction boundary]'
    lines += [found[k] for k in sorted(found)]
s = '\n'.join(lines)+'\n'
if a.out:
    Path(a.out).write_text(s, encoding='utf8')
else:
    print(s)
