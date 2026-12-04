import sys,struct,capstone as cs
E_=open('D:/SkylineVice/_decomp/ps5-retail/eboot.elf','rb').read()
ph,n,es=struct.unpack_from('<Q',E_,0x20)[0],struct.unpack_from('<H',E_,0x38)[0],struct.unpack_from('<H',E_,0x36)[0]
S=[]
for i in range(n):
    t,fl,off,va,pa,fs,ms,al=struct.unpack_from('<IIQQQQQQ',E_,ph+i*es)
    if t==1:S.append((va,off,fs))
def rd(a,l):
    for v,o,f in S:
        if v<=a<v+f:return E_[o+a-v:o+a-v+l]
md=cs.Cs(cs.CS_ARCH_X86,cs.CS_MODE_64)
for a in sys.argv[1:]:
    s=int(a,16);print('--',a)
    for i in md.disasm(rd(s-0x30,0x60),s-0x30):
        print(('>' if i.address==s else ' ')+f'{i.address:08X} {i.mnemonic} {i.op_str}')
