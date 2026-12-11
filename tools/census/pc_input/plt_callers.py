import sys,struct,re
d=open(sys.argv[1],'rb').read()
# text: file off 0x4000 <-> va 0, size 0x8f692dc
text=d[0x4000:0x4000+0x8f692dc]
tg={int(a.split('=')[1],16):a.split('=')[0] for a in sys.argv[2:]}
for m in re.finditer(rb'[\xe8\xe9]',text):
    i=m.start()
    if i+5>len(text): break
    t=(i+5+struct.unpack_from('<i',text,i+1)[0])&0xffffffffffffffff
    if t in tg: print('%08X %s %s'%(i,'call' if text[i]==0xe8 else 'jmp',tg[t]))
