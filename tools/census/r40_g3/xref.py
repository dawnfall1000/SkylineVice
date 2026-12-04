import sys,mmap,struct,re
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
from capstone.x86_const import *
ELF=r'D:/SkylineVice/_decomp/ps5-retail/eboot.elf'
f=open(ELF,'rb');m=mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ)
phoff,=struct.unpack_from('<Q',m,32);es,cnt=struct.unpack_from('<HH',m,54)
ph=[struct.unpack_from('<II6Q',m,phoff+i*es) for i in range(cnt)]
loads=[(va,va+n,off,fl) for t,fl,off,va,_,n,_,_ in ph if t==1]
cs=Cs(CS_ARCH_X86,CS_MODE_64);cs.detail=True
def code():
    for s,e,o,fl in loads:
        if fl&1: yield s,e,o
def read(va,n):
    for s,e,o,fl in loads:
        if s<=va<e: return bytes(m[o+va-s:o+va-s+min(n,e-va)])
def dis(va,n=64):
    return list(cs.disasm(read(va,n),va))
def xrefs(targets,width=16):
    out=[]
    ts=set(targets)
    for s,e,o in code():
        buf=bytes(m[o:o+e-s])
        # candidate scan: find rip-rel disp32 by brute decode at every offset of modrm? use linear disasm over whole segment
        for i in cs.disasm(buf,s):
            for op in i.operands:
                if op.type==X86_OP_MEM and op.mem.base==X86_REG_RIP:
                    t=i.address+i.size+op.mem.disp
                    for T in ts:
                        if T<=t<T+width: out.append((T,i.address,i.mnemonic+' '+i.op_str,t-T))
    return out
if __name__=='__main__':
    ts=[int(a,16) for a in sys.argv[1:]]
    for r in sorted(xrefs(ts,1)): print('%08X %08X %s +%d'%r)
