import json, sys, re
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
from elfdis import dis
d=json.load(open('emit.json'))
def ctx(va):
    # linear decode from va-0x40 and resync at va
    best=None
    for back in range(0x30,0x50):
        ins=dis(va-back,back+0x20)
        addrs=[i.address for i in ins]
        if va in addrs:
            k=addrs.index(va); best=ins[max(0,k-8):k+4]; break
    if not best: return None
    norm=[]
    for i in best:
        s=f'{i.mnemonic} {i.op_str}'
        s=re.sub(r'0x[0-9a-f]+','N',s)
        norm.append(s)
    return norm, best
refs={}
for va in (0x0008E4B7,0x0008EA20,0x0008EA70,0x0008EAC0):
    refs[va]=ctx(va)
for x in d:
    c=ctx(x['site'])
    if not c: print(hex(x['site']),'nodecode'); continue
    score=max(sum(a==b for a,b in zip(c[0],r[0])) for r in refs.values())
    slot=[f'{i.mnemonic} {i.op_str}' for i in c[1] if '*8' in i.op_str]
    x['score']=score; x['slot']=slot
    print(f"{x['site']:08X} {x['fn']:08X} {x['bytes']} score={score:2d} {slot[:2]}")
json.dump(d,open('emit.json','w'),indent=0)
