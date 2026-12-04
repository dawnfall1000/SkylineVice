import json, sys, re
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
from elfdis import dis
d=json.load(open('vread.json'))
PATS={"488b4018c5fa6f00":0x40,"488b5218c5fe6f02":0x30,"488b5218c5fa6f02":0x30}
known={0x0006EDC7,0x0006F320,0x0006F370,0x0006F3C0,0x0008E4B7,0x0008EA20,0x0008EA70,0x0008EAC0,0x0026B877,0x0026BA64}
rows=[]
for x in d:
    va=x['site']
    # find slot-table load feeding the view register within 0x60 bytes before
    reg=x['mov'].split()[1].rstrip(',')
    src=None
    for back in range(4,0x80):
        try: ins=dis(va-back,back+1)
        except Exception: continue
        if ins and ins[-1].address==va and sum(i.size for i in ins[:-1])==back:
            for i in reversed(ins[:-1]):
                if i.mnemonic=='mov' and i.op_str.startswith(reg+',') and '*8' in i.op_str:
                    src=i.op_str; break
            if src: break
    m=re.search(r'\+ (0x[0-9a-f]+)\]', src or '')
    table=m.group(1) if m else None
    rows.append((va,x['fn'],x['bytes'],table,src))
for r in rows: print(f"{r[0]:08X} {r[1]:08X} {r[2]:18s} {r[3]} {'KNOWN' if r[0] in known else ''} {r[4]}")
json.dump([dict(site=r[0],fn=r[1],bytes=r[2],table=r[3],src=r[4],known=r[0] in known) for r in rows],open('emit.json','w'),indent=0)
