import sys,struct,numpy as np
sys.path.insert(0,'.')
from elf import *
va0,fs,o0,ms,fl=SEG[0]
arr=np.frombuffer(M,dtype=np.uint8,count=fs,offset=o0)
def code_xrefs(targets):
    res={t:[] for t in targets}
    CH=1<<24
    for s in range(0,fs-8,CH):
        e=min(fs-4,s+CH+4); n=e-s
        a=arr[s:e+3].astype(np.uint32)
        u=(a[0:n]|(a[1:n+1]<<8)|(a[2:n+2]<<16)|(a[3:n+3]<<24)).astype(np.int64)
        u=np.where(u>=2**31,u-2**32,u)
        pos=np.arange(s,e,dtype=np.int64)
        for t in targets:
            for extra in (0,1,4):
                for p in np.nonzero(u==t-(va0+pos+4+extra))[0]:
                    res[t].append((int(pos[p]),extra))
    out={}
    for t,l in res.items():
        ok=[]
        for p,extra in l:
            for st in range(p-5,p):
                ins=list(md.disasm(bytes(arr[st:st+15]),va0+st,1))
                if not ins or st+ins[0].size!=p+4+extra: continue
                i=ins[0]
                hit=(i.mnemonic in('call','jmp') and i.operands[0].type==2 and i.operands[0].imm==t) or any(o.type==3 and o.mem.base and i.reg_name(o.mem.base)=='rip' and i.address+i.size+o.mem.disp==t for o in i.operands)
                if hit: ok.append((hex(va0+st),i.mnemonic+' '+i.op_str)); break
        out[t]=ok
    return out
# DT_RELA relative relocs
def rela_targets(targets):
    # find .dynamic via PT_DYNAMIC
    phoff=struct.unpack_from('<Q',M,0x20)[0]; phn=struct.unpack_from('<H',M,0x38)[0]
    dyn=None
    for i in range(phn):
        t,fl_,off,va,pa,fsz,msz,al=struct.unpack_from('<IIQQQQQQ',M,phoff+56*i)
        if t==2: dyn=(off,fsz)
    d={}
    for k in range(dyn[1]//16):
        tag,val=struct.unpack_from('<qQ',M,dyn[0]+16*k); d.setdefault(tag,val)
    rela=v2o(d[7]); sz=d[8]
    res={t:[] for t in targets}; ts=set(targets)
    for k in range(sz//24):
        off,info,add=struct.unpack_from('<QQq',M,rela+24*k)
        if add in ts and (info&0xffffffff)==8: res[add].append(hex(off))
    return res
if __name__=='__main__':
    T=[int(x,16) for x in sys.argv[1:]]
    c=code_xrefs(T); r=rela_targets(T)
    for t in T: print(hex(t),'code',c[t][:6],'rela',r[t][:6])
