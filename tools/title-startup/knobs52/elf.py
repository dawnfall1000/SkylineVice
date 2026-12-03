import struct, mmap, capstone
P='D:/SkylineVice/_decomp/ps5-retail/eboot.elf'
f=open(P,'rb'); M=mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ)
phoff=struct.unpack_from('<Q',M,0x20)[0]; phn=struct.unpack_from('<H',M,0x38)[0]
SEG=[]
for i in range(phn):
    t,fl,off,va,pa,fs,ms,al=struct.unpack_from('<IIQQQQQQ',M,phoff+56*i)
    if t==1: SEG.append((va,fs,off,ms,fl))
def v2o(va):
    for v,fs,o,ms,fl in SEG:
        if v<=va<v+fs: return o+va-v
def rd(va,n):
    o=v2o(va); return bytes(M[o:o+n])
def o2v(o):
    for v,fs,oo,ms,fl in SEG:
        if oo<=o<oo+fs: return v+o-oo
md=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_64); md.detail=True
def dis(va,n): return list(md.disasm(rd(va,n),va))
