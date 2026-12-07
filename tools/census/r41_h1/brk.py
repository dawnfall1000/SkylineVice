import json, sys, struct
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
from elfdis import rd
d=json.load(open('emit.json'))
EMIT={0x000115B0,0x00014620,0x0001F280,0x000500F0,0x0006B7D0,0x00071980,0x00074A50,0x0009B250,0x000AF2A0,0x000B55E0,0x000F22A0,0x001236D0,0x001279C0,0x0014D220,0x002E2040,0x00301320,0x00B76890,0x02E33470,0x085267F0,0}
SPILL={'488b4018':0x40,'488b5218':0x30,'498b7818':0x18}
out=[]
for x in d:
    if x['known'] or x['fn'] not in EMIT: continue
    if x['fn']==0 and x['site'] not in (0xA3CE4,0xA4429,0xA4475,0xA44C1,0x134847,0x134DA0,0x134DF0,0x134E40): continue
    b=x['bytes']; spill=SPILL.get(b[:8])
    if spill is None or len(b)!=16: print('skip shape',hex(x['site']),b); continue
    s=x['site']; lo=s-0x6000; buf=rd(lo,0xC000)
    bad=[]
    for p in range(len(buf)-6):
        op=buf[p]; va=lo+p
        if 0x70<=op<=0x7f or op==0xEB:
            t=va+2+struct.unpack('<b',buf[p+1:p+2])[0]
        elif op==0xE9 or op==0xE8:
            t=va+5+struct.unpack('<i',buf[p+1:p+5])[0]
        elif op==0x0F and 0x80<=buf[p+1]<=0x8f:
            t=va+6+struct.unpack('<i',buf[p+2:p+6])[0]
        else: continue
        if s < t < s+8: bad.append(hex(va))
    out.append(dict(site=s, fn=x['fn'], bytes=b, spill=spill, inner_targets=bad))
for o in out: print(f"{o['site']:08X} {o['fn']:08X} {o['bytes']} {o['spill']:#x} {o['inner_targets'][:3]}")
json.dump(out,open('guard_sites.json','w'),indent=0)
print(len(out))
