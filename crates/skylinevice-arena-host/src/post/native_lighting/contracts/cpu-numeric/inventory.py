from pathlib import Path
import struct,json,collections
from elftools.elf.elffile import ELFFile
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
R=Path(__file__).parent
with Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf').open('rb') as f:
 e=ELFFile(f); segs=list(e.iter_segments())
 def rd(a,n):
  for s in segs:
   if s['p_type']=='PT_LOAD' and s['p_vaddr']<=a and a+n<=s['p_vaddr']+s['p_filesz']:
    f.seek(s['p_offset']+a-s['p_vaddr']);return f.read(n)
  return None
 cs=Cs(CS_ARCH_X86,CS_MODE_64);cs.detail=True
 ins=list(cs.disasm(rd(0xC90510,0xC933B6-0xC90510),0xC90510))
 globals=collections.defaultdict(list)
 for i in ins:
  for o in i.operands:
   if o.type==3 and i.reg_name(o.mem.base)=='rip':globals[i.address+i.size+o.mem.disp].append((f'{i.address:08X}',i.mnemonic,o.size))
 with (R/'global-operands.tsv').open('w') as out:
  out.write('address\twidths\tinitial_hex\tsites\n')
  for a,items in sorted(globals.items()):
   b=rd(a,max(x[2] for x in items))
   out.write(f'{a:08X}\t{sorted(set(x[2] for x in items))}\t{b.hex() if b else "BSS"}\t{items}\n')
 dyn=next(s for s in segs if s['p_type']=='PT_DYNAMIC');tags=dict(struct.iter_unpack('<QQ',dyn.data()))
 sce=next((s for s in segs if int(s['p_type'])==0x61000000),None) if any(isinstance(s['p_type'],int) and s['p_type']==0x61000000 for s in segs) else None
 tables=[]
 for addr,sz in [(tags.get(7),tags.get(8,0)),(tags.get(23),tags.get(2,0))]:
  if addr and sz:
   data=rd(addr,sz)
   if data:tables.append((addr,data))
 if sce:
  for ot,st in [(0x6100002F,0x61000031),(0x61000029,0x6100002D)]:
   if ot in tags and st in tags:
    f.seek(sce['p_offset']+tags[ot]);tables.append((tags[ot],f.read(tags[st])))
 reloc=[]; marker_addresses=[]
 for a,t in tables:
  for site,info,addend in struct.iter_unpack('<QQq',t):
   if site==0xA3E9C98 or 0xC90510<=site<0xC933B6:reloc.append((hex(site),hex(info),hex(addend)))
   if addend==0xA3E9C98:marker_addresses.append((hex(site),hex(info),hex(addend)))
 (R/'callback-relocations.json').write_text(json.dumps({'dynamic_tags':{hex(k):hex(v) for k,v in tags.items()},'tables':[(hex(a),len(t)) for a,t in tables],'callback_or_C90510_relocations':reloc,'marker_address_addends':marker_addresses},indent=2)+'\n')
print('globals',len(globals),'relocations',reloc)
