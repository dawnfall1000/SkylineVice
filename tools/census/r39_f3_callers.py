import struct,sys
d=open('D:/SkylineVice/_decomp/ps5-retail/eboot.elf','rb').read()
po=struct.unpack_from('<Q',d,0x20)[0]
t,f,off,va,pa,fs,ms,al=struct.unpack_from('<IIQQQQQQ',d,po)
text=d[off:off+0x8F692DC]
targets={int(a,16) for a in sys.argv[1:]}
import re
for m in re.finditer(b'[\xe8\xe9]',text):
    i=m.start()
    if i+5>len(text):break
    rel=struct.unpack_from('<i',text,i+1)[0]
    t=i+5+rel
    if t in targets: print(f'{t:08X} <- {i:08X} {"call" if text[i]==0xe8 else "jmp"}')
