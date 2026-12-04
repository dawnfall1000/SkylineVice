import sys,numpy as np
sys.path.insert(0,r'D:/SkylineVice-wt/r40-g3/tools/census/r40_g3')
from xref import *
def fast(targets):
    res={}
    for s,e,o in code():
        a=np.frombuffer(m[o:o+e-s],dtype=np.uint8)
        n=len(a)-4
        d=(a[:n].astype(np.uint32)|(a[1:n+1].astype(np.uint32)<<8)|(a[2:n+2].astype(np.uint32)<<16)|(a[3:n+3].astype(np.uint32)<<24)).astype(np.int64)
        d=np.where(d>=2**31,d-2**32,d)
        pos=np.arange(n,dtype=np.int64)+s
        for T in targets:
            for k in range(0,5):
                idx=np.nonzero(pos+4+k+d==T)[0]
                for i in idx: res.setdefault(T,[]).append((int(pos[i]),k))
    return res
def show(T,cands):
    out=[]
    for p,k in cands:
        # find instruction start: try starts p-1..p-8 that decode to cover and have rip mem
        for st in range(p-9,p):
            ins=dis(st,16)
            if ins and ins[0].address==st and st+ins[0].size==p+4+k:
                i=ins[0]
                if any(op.type==X86_OP_MEM and op.mem.base==X86_REG_RIP for op in i.operands):
                    out.append((st,i.mnemonic+' '+i.op_str));break
    return sorted(set(out))
if __name__=='__main__':
    ts=[int(a,16) for a in sys.argv[1:]]
    r=fast(ts)
    for T in ts:
        print('==%08X'%T)
        for st,t in show(T,r.get(T,[])): print('  %08X %s'%(st,t))
