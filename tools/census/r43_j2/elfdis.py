import sys, struct, capstone
ELF='D:/SkylineVice/_decomp/ps5-retail/eboot.elf'
b=open(ELF,'rb').read()
phoff=struct.unpack_from('<Q',b,0x20)[0]; phnum=struct.unpack_from('<H',b,0x38)[0]
segs=[]
for i in range(phnum):
    o=phoff+i*56
    t,fl,off,va,pa,fs,ms,al=struct.unpack_from('<IIQQQQQQ',b,o)
    if t==1: segs.append((va,off,fs))
def v2o(va):
    for s,o,n in segs:
        if s<=va<s+n: return o+va-s
    return None
def dis(va,n):
    md=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_64)
    o=v2o(va); 
    for i in md.disasm(b[o:o+n],va): print('%08X %-8s %s'%(i.address,i.mnemonic,i.op_str))
if __name__=='__main__':
    dis(int(sys.argv[1],16), int(sys.argv[2],16) if len(sys.argv)>2 else 0x80)
