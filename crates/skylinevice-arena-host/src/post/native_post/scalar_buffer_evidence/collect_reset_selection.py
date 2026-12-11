"""Offline original-byte check for the bounded AD6537CB source-selection follow-up."""
from pathlib import Path
import hashlib, json, subprocess
from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_OP_MEM, x86_const
from elftools.elf.elffile import ELFFile

D=Path(__file__).parent
ROOT=D.parents[5]
ELF=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
PIN='8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
COMMIT='0764a16e872d95bb7cb6d1d15c0a48f5810a002a'
SOURCE='crates/skylinevice-arena-host/src/post/native_post/temporal_access_evidence/cpu/normal.asm'

def main():
 data=ELF.read_bytes();assert hashlib.sha256(data).hexdigest()==PIN
 with ELF.open('rb') as f:segments=[dict(s.header) for s in ELFFile(f).iter_segments() if s['p_type']=='PT_LOAD']
 def raw(a,b):
  s=next(s for s in segments if s['p_vaddr']<=a and b<=s['p_vaddr']+s['p_filesz'])
  return data[s['p_offset']+a-s['p_vaddr']:s['p_offset']+b-s['p_vaddr']]
 normal=subprocess.check_output(['git','-C',str(ROOT),'show',COMMIT+':'+SOURCE])
 normal_lines=normal.decode().splitlines();checked=0
 for line in normal_lines:
  a,encoded,*_=line.split();a=int(a.rstrip(':'),16);encoded=bytes.fromhex(encoded)
  assert raw(a,a+len(encoded))==encoded;checked+=1
 (D/'normal-source-selection.asm').write_bytes(normal)
 md=Cs(CS_ARCH_X86,CS_MODE_64);md.detail=True
 ins=list(md.disasm(raw(0x03837D00,0x03842171),0x03837D00))
 selected=[i for i in ins if 0x03842125<=i.address<=0x03842169]
 assert selected[-1].address==0x03842169 and selected[-1].address+selected[-1].size==0x03842171
 (D/'outer-source-selection.asm').write_text('\n'.join(f'{i.address:08X} {i.bytes.hex()} {i.mnemonic} {i.op_str}'.rstrip() for i in selected)+'\n')
 targets={}
 for i in selected:
  for op in i.operands:
   if op.type==CS_OP_MEM and op.mem.base==x86_const.X86_REG_RIP:targets[f'{i.address:08X}']=f'{i.address+i.size+op.mem.disp:08X}'
 assert targets['0384212D']=='0BF0E718' and targets['0384214F']=='0E769EF0'
 record=dict(status='pass',elf_sha256=PIN,normal_source_commit=COMMIT,normal_source_path=SOURCE,normal_git_blob_sha256=hashlib.sha256(normal).hexdigest(),normal_instructions_checked_against_original_elf=checked,outer_decode_entry='03837D00',outer_selected_start='03842125',outer_selected_end='03842171',outer_sha256=hashlib.sha256(raw(0x03842125,0x03842171)).hexdigest(),rip_targets=targets,tests_builds_gpu_title_executed=False)
 (D/'reset-selection-receipt.json').write_text(json.dumps(record,indent=2)+'\n');print(json.dumps(record,indent=2))

if __name__=='__main__':main()
