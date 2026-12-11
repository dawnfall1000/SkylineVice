"""Offline original ELF decode/fingerprint. No title or canonical database access."""
from pathlib import Path
import hashlib,json,struct,math
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
from capstone.x86_const import X86_OP_MEM,X86_REG_RIP
ROOT=Path(__file__).parent
p=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf');b=p.read_bytes()
assert hashlib.sha256(b).hexdigest()=='8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
segs=[]
for i in range(struct.unpack_from('<H',b,56)[0]):
 t,f,o,v,_,sz,_,_=struct.unpack_from('<IIQQQQQQ',b,struct.unpack_from('<Q',b,32)[0]+i*struct.unpack_from('<H',b,54)[0])
 if t==1:segs.append((v,o,sz))
def data(va,n):
 for v,o,sz in segs:
  if v<=va and va+n<=v+sz:return b[o+va-v:o+va-v+n]
 raise ValueError(hex(va))
md=Cs(CS_ARCH_X86,CS_MODE_64);md.detail=True
ranges=[('raster-blit',0x62ea5b0,0x62eab82),('raster-selector',0x62ea570,0x62ea5aa),('constructor',0x2afbfc0,0x2afc11b),('jitter',0x62eab90,0x62eadb2),('settings',0x62ecf50,0x62ed313),('normal',0x62eae60,0x62ececa),('owner-init',0x62e8040,0x62e9883),('targets',0x62e9890,0x62e9f14),('setup-a',0x62c5200,0x62c598a),('setup-b',0x62c5990,0x62c5d4a),('nested-create',0x29a0330,0x29a06fa),('nested-dispatch',0x62bb350,0x62bb59f),('copy',0x62ed320,0x62ed4d6),('stencil-creator',0x386a0e0,0x386a644),('alternate-format-word',0x1bc80db,0x1bc8118),('sampled-format-builder',0x8516cb0,0x8516ebf),('stencil-literals-init',0x62954c0,0x62976f9)]
receipt={'elf':str(p),'sha256':hashlib.sha256(b).hexdigest(),'ranges':[]};literals={}
out=ROOT/'cpu';out.mkdir(exist_ok=True)
for name,lo,hi in ranges:
 code=data(lo,hi-lo);ins=list(md.disasm(code,lo))
 # Some IDA padded range endpoints differ: report actual decoded end, never silently extend.
 (out/(name+'.asm')).write_text('\n'.join(f'{i.address:08X}: {i.bytes.hex()} {i.mnemonic} {i.op_str}'.rstrip() for i in ins)+'\n')
 receipt['ranges'].append(dict(name=name,start=f'{lo:08X}',requested_end=f'{hi:08X}',decoded_end=f'{ins[-1].address+ins[-1].size:08X}',sha256=hashlib.sha256(code).hexdigest(),instructions=len(ins)))
 for i in ins:
  for op in i.operands:
   if op.type==X86_OP_MEM and op.mem.base==X86_REG_RIP:
    va=i.address+i.size+op.mem.disp
    if 0x9c00000<=va<0x9e00000:
     n=max(op.size,4);lit=data(va,n)
     literals[f'{va:08X}']={'hex':lit.hex(),'f32':list(struct.unpack('<'+'f'*(n//4),lit)) if n%4==0 else None,'site':f'{i.address:08X}'}
for va,n in [(0x9ac1c20,16),(0x9ab41e0,16),(0x9ac0f90,8),(0x9ab0f20,16),(0x9aac190,16),(0x9c94888,8),(0x9c829e0,32),(0x9c8b5e0,32),(0x9dca7b9,3)]:literals[f'{va:08X}']={'hex':data(va,n).hex(),'i32':list(struct.unpack('<'+'i'*(n//4),data(va,n))) if n%4==0 else None}
for row in literals.values():
 vals=row.get('f32')
 if isinstance(vals,list):row['f32']=[x if isinstance(x,(int,float)) and math.isfinite(x) else repr(x) for x in vals]
(out/'fingerprints.json').write_text(json.dumps(receipt,indent=2)+'\n');(out/'literals.json').write_text(json.dumps(literals,indent=2,allow_nan=False)+'\n')
print(json.dumps(receipt,indent=2))
