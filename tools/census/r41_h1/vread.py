"""Find `mov rX,[rY+0x18]` immediately followed by a 16/32-byte VEX load from [rX] (descriptor copy)."""
import sys, re
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
from elfdis import elf, dis
from fstart import fstart
TEXT = 0x8f692dc
raw = bytes(elf[0x4000:0x4000+TEXT])
pat = re.compile(rb'[\x48\x49\x4c\x4d]\x8b[\x40-\x7f]\x18(?:\xc5[\xf8-\xff\x78-\x7f]|\xc4[\x01-\xff][\x78-\x7f\xf8-\xff])[\x10\x6f\x28]')
hits=[]
for m in pat.finditer(raw):
    va = m.start()
    try:
        ins = dis(va, 16)
    except Exception: continue
    if len(ins) < 2 or ins[0].address != va: continue
    a, b = ins[0], ins[1]
    dst = a.op_str.split(',')[0].strip()
    if f'[{dst}]' not in b.op_str: continue
    hits.append((va, a, b))
import collections
byf = collections.defaultdict(list)
for va,a,b in hits:
    byf[fstart(va)].append(va)
print(len(hits), 'hits in', len(byf), 'functions')
for f, v in sorted(byf.items(), key=lambda kv: kv[0] or 0):
    print(f'{(f or 0):08X} {len(v):3d} ' + ' '.join(f'{x:08X}' for x in v[:8]))
import json
out=[]
for va,a,b in hits:
    out.append(dict(site=va, fn=fstart(va) or 0, mov=f'{a.mnemonic} {a.op_str}', load=f'{b.mnemonic} {b.op_str}', bytes=(a.bytes+b.bytes).hex(), size=b.size))
json.dump(out, open('vread.json','w'), indent=0)
