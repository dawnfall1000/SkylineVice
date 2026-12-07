import elfdis,callers,struct
M=0xffffffff
def nh(b):
    h=0
    for c in b:
        c=ord('/') if c==ord('\\') else (c+32 if 65<=c<=90 else c)
        h=((h+c)*1025)&M; h^=h>>6
    h=(h*9)&M
    return (((h^(h>>11))*32769)&M)
fx=set(open('fx_40000.txt').read().split('\n'))|set(open('fx_e980000.txt').read().split('\n'))
byhash={}
for n in fx: byhash.setdefault(nh(n.encode()),[]).append(n)
print('collisions',[v for v in byhash.values() if len(v)>1])
res=[]
for site,k in callers.callers(0x03948FC0):
    code=elfdis.rd(site-64,64); name=None
    for i in range(len(code)-7):
        if code[i:i+3]==b'\x48\x8d\x3d':
            ip=site-64+i+7; a=ip+struct.unpack_from('<i',code,i+3)[0]
            b=(elfdis.rd(a,100) or b"").split(b"\0")[0]
            if all(32<=x<127 for x in b) and b: name=b.decode()
    res.append((site,k,name,name in fx if name else None))
import json
for s,k,n,ok in res:
    if ok is not True: print(f'{s:08X}',k,n,ok)
print(len(res),sum(1 for r in res if r[3]), 'dyn', sum(1 for r in res if r[2] is None))
json.dump([(f'{s:08X}',k,n,ok) for s,k,n,ok in res],open('regnames.json','w'))
