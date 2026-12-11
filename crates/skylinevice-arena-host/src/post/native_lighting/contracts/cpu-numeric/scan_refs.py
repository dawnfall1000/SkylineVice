"""Original-byte RIP reference scan; metadata/data never executed."""
from pathlib import Path
import struct,json
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
from elftools.elf.elffile import ELFFile
R=Path(__file__).parent
p=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
targets={0xA3E9C98,0xBE779F8,0xBE77810,0xBE779F0,0xBE77800}
cs=Cs(CS_ARCH_X86,CS_MODE_64); cs.detail=True
refs=[]
with p.open('rb') as f:
 e=ELFFile(f)
 for s in e.iter_segments():
  if s['p_type']=='PT_LOAD' and s['p_flags']&1:
   data=s.data(); va=int(s['p_vaddr'])
   # Find RIP disp32 candidates first, then decode up to 12 bytes before it.
   for pos in range(len(data)-4):
    disp=struct.unpack_from('<i',data,pos)[0]
    for tail in (0,1,2,4):
     target=va+pos+4+tail+disp
     if target not in targets:continue
     for start in range(max(0,pos-11),pos):
      ins=next(cs.disasm(data[start:pos+12],va+start,count=1),None)
      if not ins or not(ins.address+ins.size==va+pos+4+tail):continue
      for op in ins.operands:
       if op.type==3 and ins.reg_name(op.mem.base)=='rip' and ins.address+ins.size+op.mem.disp==target:
        refs.append({'va':f'{ins.address:08X}','target':f'{target:08X}','bytes':ins.bytes.hex(),'mnemonic':ins.mnemonic,'operands':ins.op_str,'access':op.access})
   print('scanned',hex(va),len(data),flush=True)
 rows={r['va']+r['bytes']:r for r in refs};refs=sorted(rows.values(),key=lambda x:x['va'])
 (R/'global-refs.json').write_text(json.dumps(refs,indent=2)+'\n')
 print('refs',len(refs),'callback writes/addresses',[x for x in refs if x['target']=='0A3E9C98' and (x['access']&2 or x['mnemonic']=='lea')])
 # Callback cell bytes and segment protection.
 for s in e.iter_segments():
  if s['p_type']=='PT_LOAD' and s['p_vaddr']<=0xA3E9C98<s['p_vaddr']+s['p_filesz']:
   f.seek(s['p_offset']+0xA3E9C98-s['p_vaddr']);print('cell',f.read(8).hex(),'segment_flags',s['p_flags'])
