"""Name what sits around a crash pc inside our thunk section of the staged PE:\n  py -3.12 tools/boot/thunk-at.py 0x90ff62181   (run from the repo root)\nPrints nearby jumps back into the title (ELF VA) and imported host functions."""
import struct,sys
d=open('target/stage/retail.exe','rb').read()
pe=struct.unpack_from('<I',d,0x3c)[0]; nsec=struct.unpack_from('<H',d,pe+6)[0]; opt=pe+24; optsz=struct.unpack_from('<H',d,pe+20)[0]
secs=[]
for i in range(nsec):
    o=opt+optsz+i*40; vs,va,rs,ro=struct.unpack_from('<IIII',d,o+8); secs.append((d[o:o+8].rstrip(b'\0'),va,vs,ro,rs))
def off(rva):
    for n,va,vs,ro,rs in secs:
        if va<=rva<va+max(vs,rs): return ro+rva-va
impdir=struct.unpack_from('<II',d,opt+112+8)[0]
names={}; io=off(impdir)
while True:
    ilt,_,_,nm,iat=struct.unpack_from('<IIIII',d,io)
    if not nm: break
    k=0; lo=off(ilt or iat)
    while True:
        v=struct.unpack_from('<Q',d,lo+8*k)[0]
        if not v: break
        if not v>>63:
            no=off(v&0x7fffffff); names[iat+8*k]=d[no+2:d.index(b'\0',no+2)].decode()
        k+=1
    io+=20
rva=int(sys.argv[1],16)-0x900000000+0x10000
o=off(rva)
for i in range(o-0x400,o+0x40):
    if d[i:i+2]==b'\xff\x15':
        disp=struct.unpack_from('<i',d,i+2)[0]; tr=rva-(o-i)+6+disp
        if tr in names: print('call at rva %x (%+d) -> %s'%(rva-(o-i),i-o,names[tr]))
    if d[i]==0xe9:
        disp=struct.unpack_from('<i',d,i+1)[0]; tr=rva-(o-i)+5+disp
        if 0x10000<tr<0x9000000 and abs(i-o)<0x200: print('jmp at %+d -> ELF %08X'%(i-o,tr-0x10000))
