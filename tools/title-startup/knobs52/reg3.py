import sys,re,json
sys.path.insert(0,'.')
from elf import *
CELL=0xE76F510
va0,fs,o0,ms,fl=SEG[0]
text=M[o0:o0+fs]
sites=[va0+m.start() for m in re.finditer(rb'\xff[\x90-\x97]\xe0\x00\x00\x00',text)]
sites+=[va0+m.start()+0 for m in re.finditer(rb'\x48\x8b[\x80-\x87]\xe0\x00\x00\x00',text)]
res=[]
for s in sites:
    best=None
    for back in (0x90,0x60,0x40):
        for off in range(0,16):
            ins=list(md.disasm(rd(s-back+off,back-off),s-back+off))
            if ins and ins[-1].address+ins[-1].size==s: best=ins;break
        if best: break
    if not best: continue
    cell=False;cb=[]
    for i in best:
        for o in i.operands:
            if o.type==3 and o.mem.base and i.reg_name(o.mem.base)=='rip':
                t=i.address+i.size+o.mem.disp
                if t==CELL: cell=True
                elif i.mnemonic=='lea' and 0x1000<t<0x9000000: cb.append(t)
    if cell and cb: res.append((hex(s),[hex(c) for c in cb]))
print(len(sites),len(res))
for r in res: print(r[0],r[1][:4])
json.dump(res,open('reg3.json','w'))
