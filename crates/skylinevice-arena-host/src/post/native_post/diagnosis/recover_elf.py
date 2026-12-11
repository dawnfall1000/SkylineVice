"""Static source evidence only: decode verified ranges from the original ELF.
No title execution, database writes, shader payload publication or GPU work.
Output includes complete basic blocks; instruction inventories are not semantic closure.
"""
import argparse
import bisect
import csv
import hashlib
import json
from pathlib import Path
import struct
from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_GRP_JUMP, CS_GRP_RET
from capstone.x86_const import X86_OP_MEM, X86_OP_IMM, X86_REG_RIP, X86_REG_RSP

p=argparse.ArgumentParser()
p.add_argument('--elf',type=Path,default=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf'))
p.add_argument('--out',type=Path,required=True)
a=p.parse_args();a.out.mkdir(parents=True,exist_ok=True)
b=a.elf.read_bytes(); seg=[]
phoff=struct.unpack_from('<Q',b,32)[0]; psz,pnum=struct.unpack_from('<HH',b,54)
for i in range(pnum):
 t,f,o,v,_,sz,_,_=struct.unpack_from('<IIQQQQQQ',b,phoff+i*psz)
 if t==1:seg.append((v,o,sz,f))
def data(v,n):
 for base,off,size,flags in seg:
  if base<=v and v+n<=base+size:return b[off+v-base:off+v-base+n]
 raise ValueError(hex(v))
md=Cs(CS_ARCH_X86,CS_MODE_64);md.detail=True
ranges=[('outer',0x3837D00,0x3859A8F),('blur',0x62A1300,0x62A372E),
 ('blur_draw',0x62A0980,0x62A0E34),('callback_prefix',0x113C130,0x113DCFD),
 ('compose',0x2F5F0C0,0x2F5FB76),('blur_init',0x3944BD0,0x3945C6B),
 ('blur_pyramid',0x62B3420,0x62B3D3B),('turbulent',0x62BA480,0x62BABDF),
 ('final_raster',0x12DE6D0,0x12DE84F),('final_draw',0x197AF70,0x197B398),
 ('overlay_constants',0x62BB670,0x62BB914),('index_buffer_init',0x2992DC0,0x2992E83),
 ('structured_root',0x14C9990,0x14C9D34),('resolve_selector',0x62EA570,0x62EA5AA),
 ('blur_prepare',0x62B3070,0x62B341C),('blur_copy',0x62A0E40,0x62A0F4E),
 ('blur_hdr_copy',0x62A0F50,0x62A12F3),('post_targets',0x3FCFED0,0x3FD193A),
 ('luminance_init',0x29936B0,0x2993F8F),('luminance_release',0x3865E40,0x3866189),
 ('luminance_levels_release',0x3865B70,0x3865E39),('post_release',0x3865290,0x38652E4),
 ('frame_advance',0x626AB70,0x626AC24),
 ('footage',0x6493D50,0x6495662),('footage_init',0x29A17C0,0x29A203D),
 ('footage_layers',0x64939E0,0x6493D48),('footage_embed_init',0x3E8D5D0,0x3E8D68B),
 ('lut_bake',0x6492830,0x64939D1),('lut_init',0x29A0700,0x29A0DE9),
 ('mask_fullscreen',0x646CA00,0x646D2B3),('mask_init',0x29A0F70,0x29A146E)]
receipt={'elf_sha256':hashlib.sha256(b).hexdigest(),'ranges':[]}
def save(name,head,rows):
 with (a.out/name).open('w',newline='',encoding='utf-8') as f:
  w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(head);w.writerows(rows)
for name,start,end in ranges:
 ins=list(md.disasm(data(start,end-start),start)); by={i.address:i for i in ins}
 assert ins and ins[-1].address+ins[-1].size==end,(name,'incomplete decode')
 leaders={start}
 for i in ins:
  if i.group(CS_GRP_JUMP):
   if i.operands[0].type==X86_OP_IMM and start<=i.operands[0].imm<end:leaders.add(i.operands[0].imm)
   if i.address+i.size<end:leaders.add(i.address+i.size)
  elif i.group(CS_GRP_RET) and i.address+i.size<end:leaders.add(i.address+i.size)
 leaders=sorted(leaders)
 assert all(x in by for x in leaders)
 blocks=[];writes=[];refs=[];calls=[]
 for k,lo in enumerate(leaders):
  hi=leaders[k+1] if k+1<len(leaders) else end
  body=[i for i in ins if lo<=i.address<hi];last=body[-1]
  edges=[]
  if last.group(CS_GRP_JUMP):
   if last.operands[0].type==X86_OP_IMM:edges.append(f'{last.mnemonic}:{last.operands[0].imm:08X}')
   else:edges.append('INDIRECT:'+last.op_str)
   if last.mnemonic!='jmp' and hi<end:edges.append(f'not-{last.mnemonic}:{hi:08X}')
  elif not last.group(CS_GRP_RET) and hi<end:edges.append(f'next:{hi:08X}')
  text=' ; '.join(f'{i.address:08X} {i.mnemonic} {i.op_str}'.rstrip() for i in body)
  blocks.append([f'{lo:08X}',f'{hi:08X}','|'.join(edges),text])
 for ix,i in enumerate(ins):
  block=leaders[bisect.bisect_right(leaders,i.address)-1]
  text=f'{i.mnemonic} {i.op_str}'.rstrip()
  if i.mnemonic=='call':calls.append([f'{i.address:08X}',f'{block:08X}',i.op_str,' ; '.join(f'{j.address:08X} {j.mnemonic} {j.op_str}'.rstrip() for j in ins[max(0,ix-12):ix])])
  for op in i.operands:
   if op.type!=X86_OP_MEM:continue
   m=op.mem
   if m.base==X86_REG_RIP:refs.append([f'{i.address:08X}',f'{block:08X}',f'{i.address+i.size+m.disp:08X}',op.size,op.access,text])
   if m.base==X86_REG_RSP and not m.index and any(m.disp<base+56 and m.disp+op.size>base for base in [0x280,0x2E0]):
    writes.append([f'{i.address:08X}',f'{block:08X}',f'{m.disp:X}',op.size,op.access,text])
 save(name+'-cfg.tsv',['block','end','successors','instructions'],blocks)
 save(name+'-tuple-accesses.tsv',['site','block','stack_offset','bytes','capstone_access','instruction'],writes)
 save(name+'-rip.tsv',['site','block','global','bytes','capstone_access','instruction'],refs)
 save(name+'-calls.tsv',['site','block','target','preceding_12_instructions_not_a_dataflow_proof'],calls)
 (a.out/(name+'.asm')).write_text('\n'.join(f'{i.address:08X}: {i.bytes.hex()} {i.mnemonic} {i.op_str}'.rstrip() for i in ins)+'\n')
 receipt['ranges'].append(dict(name=name,start=f'{start:08X}',end=f'{end:08X}',sha256=hashlib.sha256(data(start,end-start)).hexdigest(),instructions=len(ins),blocks=len(blocks),calls=len(calls),tuple_accesses=len(writes)))
# The indirect blur dispatch is missing from Hex-Rays' collapsed default.
table=0x9D2EF8C
# Discover actual RIP LEA table base at 062A21C3, not an assumed constant.
i=next(md.disasm(data(0x62A21C3,7),0x62A21C3));table=i.address+i.size+i.operands[1].mem.disp
receipt['blur_dispatch_table']=f'{table:08X}'
receipt['blur_dispatch_targets']=[f'{table+struct.unpack("<i",data(table+4*k,4))[0]:08X}' for k in range(5)]
# Preserve only numeric/file-backed rodata reads for CPU reconstruction.
# Dynamic globals are identities, not usable initial-resource contents.
literals={}
for start,end in [(0x62A1300,0x62A372E),(0x29936B0,0x2993F8F)]:
 for i in md.disasm(data(start,end-start),start):
  for op in i.operands:
   if op.type==X86_OP_MEM and op.mem.base==X86_REG_RIP:
    va=i.address+i.size+op.mem.disp
    if 0x9C00000<=va<0x9E40000 and i.mnemonic!='lea':
     n=max(op.size,4)
     literals[f'{va:08X}']={'bytes':data(va,n).hex(),'size':n,'site':f'{i.address:08X}','kind':'file-backed read; numeric interpretation follows instruction'}
for va,n in [(0x9D2EF78,20),(0x9D2EF8C,20),(0x9C921A0,32),(0x9DCA888,16)]:
 literals[f'{va:08X}']={'bytes':data(va,n).hex(),'size':n,'kind':'verified dispatch/cap table','i32':list(struct.unpack('<'+'i'*(n//4),data(va,n)))}
(a.out/'literal-data.json').write_text(json.dumps(literals,indent=2)+'\n')
(a.out/'elf-receipt.json').write_text(json.dumps(receipt,indent=2)+'\n')
print(json.dumps(receipt,indent=2))
