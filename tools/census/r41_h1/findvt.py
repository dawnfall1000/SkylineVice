import sys
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
import io, contextlib
sys.argv=['x']
with contextlib.redirect_stdout(io.StringIO()):
    import ptrrefs
from elfdis import dis
rel = {a: ad for a, ty, ad in ptrrefs.rela}
addrs = sorted(rel)
# runs
runs=[]; s=addrs[0]; p=s
for a in addrs[1:]:
    if a!=p+8:
        runs.append((s,p)); s=a
    p=a
runs.append((s,p))
cands=[]
for s,e in runs:
    n=(e-s)//8+1
    if n<0x60: continue
    for base in range(s, e-0x1a0, 8):
        f98=rel.get(base+0x98); f168=rel.get(base+0x168)
        if not f98 or not f168 or f98<0x1000 or f98>0x8f6a000: continue
        try: ins=dis(f98,0xc0)
        except Exception: continue
        txt=' '.join(f'{i.mnemonic} {i.op_str}' for i in ins[:40])
        if '0x6200' in txt or '0x39c0' in txt:
            cands.append((base,f98,f168,txt[:200]))
for c in cands[:20]: print(f'{c[0]:08X} f98={c[1]:08X} f168={c[2]:08X} {c[3]}')
print(len(cands))
