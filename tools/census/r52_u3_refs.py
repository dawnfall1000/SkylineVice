import sys,struct,re
E_=open('D:/SkylineVice/_decomp/ps5-retail/eboot.elf','rb').read()
ph=struct.unpack_from('<Q',E_,0x20)[0];es=struct.unpack_from('<H',E_,0x36)[0]
t,fl,o,va,pa,fs,ms,al=struct.unpack_from('<IIQQQQQQ',E_,ph+0*es)
text=E_[o:o+fs]
Ts=[int(a,16) for a in sys.argv[1:]]
res={T:[] for T in Ts}
for m in re.finditer(rb'[\x05\x0d\x15\x1d\x25\x2d\x35\x3d]',text):
    i=m.end()
    if i+4>len(text):continue
    dd=int.from_bytes(text[i:i+4],'little',signed=True)
    for k in (0,1,4):
        tg=va+i+4+k+dd
        if tg in res:res[tg].append((va+i-2,k,text[max(0,i-3):i+4+k].hex()))
for T in Ts:
    print(hex(T),len(res[T]))
    for x in res[T][:80]:print('  %08X imm%d %s'%x)
