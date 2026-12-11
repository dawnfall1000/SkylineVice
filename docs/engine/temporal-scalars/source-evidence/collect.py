"""Offline original-ELF span collector. No execution of title code."""
from pathlib import Path
import hashlib, json
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from elftools.elf.elffile import ELFFile

OUT = Path(__file__).parent
ELF = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
EXPECTED = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
RANGES = [
 ('activation',0x00136AE0,0x0013990B),
 ('projection-p',0x01969FC0,0x0196B01E),
 ('frame-bind',0x0318C870,0x0318D9C1),
 ('frame-row-init',0x0652AB20,0x0652BE05),
 ('frame-row-callback',0x0654C590,0x0654D064),
 ('frame-row-bind-primary',0x065492A0,0x0654ABD9),
 ('frame-row-bind-secondary',0x0654ABE0,0x0654C589),
 ('common-frame-writer',0x0131FD30,0x013362C9),
]

def main():
 data=ELF.read_bytes()
 assert hashlib.sha256(data).hexdigest()==EXPECTED
 with ELF.open('rb') as f:
  elf=ELFFile(f)
  segs=[dict(s.header) for s in elf.iter_segments() if s['p_type']=='PT_LOAD']
 md=Cs(CS_ARCH_X86,CS_MODE_64)
 records=[]
 for name,a,b in RANGES:
  s=next(s for s in segs if s['p_vaddr']<=a and b<=s['p_vaddr']+s['p_filesz'])
  off=s['p_offset']+a-s['p_vaddr']; raw=data[off:off+b-a]
  ins=list(md.disasm(raw,a))
  end=ins[-1].address+ins[-1].size
  assert end==b, (name,hex(end),hex(b))
  (OUT/(name+'.asm')).write_text('\n'.join(f'{i.address:08X} {i.bytes.hex()} {i.mnemonic} {i.op_str}'.rstrip() for i in ins)+'\n',encoding='utf-8')
  records.append(dict(name=name,start=f'{a:08X}',end=f'{b:08X}',file_offset=off,instructions=len(ins),sha256=hashlib.sha256(raw).hexdigest()))
 (OUT/'elf-spans.json').write_text(json.dumps(dict(elf=str(ELF),sha256=EXPECTED,ranges=records),indent=2)+'\n',encoding='utf-8')
 print(json.dumps(records,indent=2))

if __name__=='__main__':
 main()
