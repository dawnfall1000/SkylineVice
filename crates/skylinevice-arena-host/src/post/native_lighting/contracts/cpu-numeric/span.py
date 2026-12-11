from pathlib import Path
import sys
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
from elftools.elf.elffile import ELFFile
R=Path(__file__).parent
start,end=int(sys.argv[1],16),int(sys.argv[2],16)
with Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf').open('rb') as f:
 e=ELFFile(f)
 for s in e.iter_segments():
  if s['p_type']=='PT_LOAD' and s['p_vaddr']<=start and end<=s['p_vaddr']+s['p_filesz']:
   f.seek(s['p_offset']+start-s['p_vaddr']);b=f.read(end-start);break
 cs=Cs(CS_ARCH_X86,CS_MODE_64)
 out=R/f'{start:08X}-{end:08X}.asm'
 out.write_text('\n'.join(f'{i.address:08X} {i.bytes.hex():<30} {i.mnemonic} {i.op_str}'.rstrip() for i in cs.disasm(b,start))+'\n')
 print(out)
