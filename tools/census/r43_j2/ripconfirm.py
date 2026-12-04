import sys, subprocess, capstone
from elfdis import b, segs
from capstone import x86
T=int(sys.argv[1],16); W=int(sys.argv[2]) if len(sys.argv)>2 else 1
lo,hi=T,T+W
out=subprocess.run([__import__('os').environ.get('RIPSCAN','ripscan.exe'),'D:/SkylineVice/_decomp/ps5-retail/eboot.elf','%X'%lo,'%X'%hi],capture_output=True,text=True).stdout.split('\n')
md=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_64); md.detail=True
def v2o(va):
    for s,o,n in segs:
        if s<=va<s+n: return o+va-s
seen=set()
for l in out:
    if not l: continue
    p,extra,t=l.split(); p=int(p,16); extra=int(extra); t=int(t,16)
    for s in range(1,11):
        st=p-s; o=v2o(st)
        ins=list(md.disasm(b[o:o+16],st,count=1))
        if not ins: continue
        i=ins[0]
        if i.address+i.size!=p+4+extra: continue
        ok=False
        for op in i.operands:
            if op.type==x86.X86_OP_MEM and op.mem.base==x86.X86_REG_RIP and i.address+i.size+op.mem.disp==t: ok=True
        if ok and i.address not in seen:
            seen.add(i.address); print('%08X %-8s %s'%(i.address,i.mnemonic,i.op_str))
        if ok: break
