"""Read original ELF only; private static evidence, never runtime/IDA writes."""
from pathlib import Path
import hashlib,json,struct
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
ROOT=Path(__file__).resolve().parent
ELF=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
b=ELF.read_bytes();sha=hashlib.sha256(b).hexdigest()
assert sha=='8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
ph=struct.unpack_from('<Q',b,32)[0];psz,n=struct.unpack_from('<HH',b,54)
seg=[]
for i in range(n):
 t,f,o,v,_,sz,_,_=struct.unpack_from('<IIQQQQQQ',b,ph+i*psz)
 if t==1:seg.append((v,o,sz))
def data(v,n):
 for base,off,size in seg:
  if base<=v and v+n<=base+size:return b[off+v-base:off+v-base+n]
 raise ValueError(hex(v))
md=Cs(CS_ARCH_X86,CS_MODE_64);md.detail=True
out=ROOT/'data';out.mkdir(exist_ok=True)
ranges=[('copy',0x26A900,0x26C218),('selected',0x384AE66,0x384B602),('formats',0x1342F90,0x1343389),('init',0x3949ED0,0x394A392),('metadata_layout',0x256670,0x25694A),('backing_layout',0x1BCC4E0,0x1BCDEE3),('backing_desc_init',0x1BCC370,0x1BCC4DB),('destination_creator',0x3FD140C,0x3FD15C1)]
receipt={'elf_sha256':sha,'ranges':[]}
for name,lo,hi in ranges:
 raw=data(lo,hi-lo);ins=list(md.disasm(raw,lo))
 assert ins[-1].address+ins[-1].size==hi
 (out/(name+'.asm')).write_text('\n'.join(f'{i.address:08X}: {i.bytes.hex()} {i.mnemonic} {i.op_str}' for i in ins)+'\n')
 receipt['ranges'].append(dict(name=name,start=f'{lo:08X}',end=f'{hi:08X}',sha256=hashlib.sha256(raw).hexdigest(),instructions=len(ins)))
# Export relevant numeric tables with raw byte receipts, not source payloads.
tables={}
for name,va,n in [('components',0x9E8D0F4,128*4),('numeric',0x9EC51A0,183*8),('encoding',0x9EC5CB0,320*4)]:
 raw=data(va,n);tables[name]={'va':f'{va:08X}','sha256':hashlib.sha256(raw).hexdigest(),'bytes':raw.hex()}
 if name=='components':tables[name]['selected']={str(fmt):struct.unpack_from('<I',raw,4*(fmt-1))[0] for fmt in [20,40]}
 if name=='numeric':tables[name]['selected_16']=struct.unpack_from('<Q',raw,8*0x16)[0]
 if name=='encoding':tables[name]['selected_244_plus_numeric16_low32']=struct.unpack_from('<I',raw,4*(244+(struct.unpack('<Q',data(0x9EC51A0+8*0x16,8))[0]&0x3f)))[0]
(out/'tables.json').write_text(json.dumps(tables,indent=2)+'\n')
# Original serialized Sh effect: local payload only, not mounted SGD5.
raw=data(0xAAFC0E0,144517);assert raw[:4]==bytes.fromhex('53680601')
private=Path.cwd()/'target/depth-copy';private.mkdir(parents=True,exist_ok=True)
(private/'copy.sgd').write_bytes(raw)
receipt['embedded']={'va':'0AAFC0E0','size':len(raw),'sha256':hashlib.sha256(raw).hexdigest(),'magic':raw[:4].decode()}
(out/'receipt.json').write_text(json.dumps(receipt,indent=2)+'\n')
print(json.dumps(receipt,indent=2));print(json.dumps(tables,indent=2))
