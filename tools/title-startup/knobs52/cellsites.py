import sys,json,numpy as np
sys.path.insert(0,'.')
from elf import *
va0,fs,o0,ms,fl=SEG[0]
arr=np.frombuffer(M,dtype=np.uint8,count=fs,offset=o0)
T={'cell':0xE76F510,'getter':0x1D2B6B0}
res={k:[] for k in T}
CH=1<<24
for s in range(0,fs-8,CH):
    e=min(fs-4,s+CH+4)
    a=arr[s:e+3].astype(np.uint32)
    n=e-s
    u=(a[0:n]|(a[1:n+1]<<8)|(a[2:n+2]<<16)|(a[3:n+3]<<24)).astype(np.int64)
    u=np.where(u>=2**31,u-2**32,u)
    pos=np.arange(s,e,dtype=np.int64)
    for k,t in T.items():
        for extra in (0,1,4):
            exp=t-(va0+pos+4+extra)
            for p in np.nonzero(u==exp)[0]:
                res[k].append((int(pos[p]),extra))
out={}
for k,l in res.items():
    ok=[]
    for p,extra in l:
        for st in range(p-5,p):
            ins=list(md.disasm(bytes(arr[st:st+15]),va0+st,1))
            if not ins: continue
            i=ins[0]
            if st+i.size!=p+4+extra: continue
            hit=False
            if i.mnemonic in('call','jmp') and i.operands[0].type==2 and i.operands[0].imm==T[k] and k=='getter': hit=True
            for o in i.operands:
                if o.type==3 and o.mem.base and i.reg_name(o.mem.base)=='rip' and i.address+i.size+o.mem.disp==T[k]: hit=True
            if hit: ok.append((va0+st,i.mnemonic+' '+i.op_str)); break
    out[k]=ok; print(k,len(ok))
json.dump(out,open('cellsites.json','w'))
