"""Read-only original ELF extraction. No title/test/build/IDA side effects.
Run: python docs/engine/native-world-resource-contract/repro.py --source-root D:/SkylineVice
Requires the existing capstone and numpy packages. Evidence spans are NOT installer windows.
"""
from pathlib import Path
from typing import Any
import argparse, bisect, csv, hashlib, importlib.util, json, re, struct, subprocess
import numpy as np
from capstone.x86_const import X86_OP_MEM, X86_OP_IMM, X86_OP_REG, X86_REG_RIP
SHA="8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
BASE="7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542"
RECEIVERS: list[dict[str, str]] = [{'metadata': 'A94BF70', 'singleton': 'A944398', 'factory_vptr': '0A1C4B60', 'factory': '00CCC290', 'constructor': '00CCC290', 'vptr_site': '00CCC356', 'payload_vptr': '0A1C57E0', 'getter': '06738C80', 'type_cell': '0C14F2A4', 'type_id': '08'}, {'metadata': 'A94C058', 'singleton': 'A9443A0', 'factory_vptr': '0A1C4B90', 'factory': '02F61670', 'constructor': '02F616F0', 'vptr_site': '02F61793', 'payload_vptr': '0A1C5860', 'getter': '06738E00', 'type_cell': '0C14F324', 'type_id': '31'}, {'metadata': 'A94B0D0', 'singleton': 'A9443A8', 'factory_vptr': '0A1C4BC0', 'factory': '06732110', 'constructor': '06732110', 'vptr_site': '067321E4', 'payload_vptr': '0A1C58A0', 'getter': '00172780', 'type_cell': '0C14F364', 'type_id': '09'}, {'metadata': 'A9454F8', 'singleton': 'A9443B0', 'factory_vptr': '0A1C4BF0', 'factory': '03985120', 'constructor': '039851A0', 'vptr_site': '0398524E', 'payload_vptr': '0A1C58E0', 'getter': '06738F00', 'type_cell': '0C14F3B4', 'type_id': '0A'}, {'metadata': 'A9455A8', 'singleton': 'A9445C8', 'factory_vptr': '0A1C4D10', 'factory': '06732310', 'constructor': '06732310', 'vptr_site': '067323D6', 'payload_vptr': '0A1C5960', 'getter': '067390D0', 'type_cell': '0C14F5AC', 'type_id': '0C'}, {'metadata': 'A946DD8', 'singleton': 'A9445D0', 'factory_vptr': '0A1C4D40', 'factory': '03DF03F0', 'constructor': '03DF0430', 'vptr_site': '03DF04E1', 'payload_vptr': '0A1C4D70', 'getter': '067390E0', 'type_cell': '0C14F5F4', 'type_id': '0D'}, {'metadata': 'A94B2D8', 'singleton': 'A9445D8', 'factory_vptr': '0A1C4DF0', 'factory': '02F4AAA0', 'constructor': '02F4AAA0', 'vptr_site': '02F4AB6A', 'payload_vptr': '0A1C59A0', 'getter': '067391A0', 'type_cell': '0CD7995C', 'type_id': '0E'}, {'metadata': 'A948F80', 'singleton': 'A9445E0', 'factory_vptr': '0A1C4EE0', 'factory': '03C466F0', 'constructor': '03C46730', 'vptr_site': '03C467E2', 'payload_vptr': '0A1C5A20', 'getter': '067392F0', 'type_cell': '0C14F824', 'type_id': '11'}, {'metadata': 'A945AF8', 'singleton': 'A9445E8', 'factory_vptr': '0A1C4F10', 'factory': '02D1ED60', 'constructor': '02D1EDE0', 'vptr_site': '02D1EE80', 'payload_vptr': '0A1C4F40', 'getter': '06739300', 'type_cell': '0D8271AC', 'type_id': '12'}, {'metadata': 'A94B220', 'singleton': 'A9445F0', 'factory_vptr': '0A1C4F80', 'factory': '067324F0', 'constructor': '067324F0', 'vptr_site': '067325B2', 'payload_vptr': '0A1C6160', 'getter': '0572EAD0', 'type_cell': '0C14F874', 'type_id': '13'}, {'metadata': 'A94B540', 'singleton': 'A9445F8', 'factory_vptr': '0A1C4FB0', 'factory': '0324C5C0', 'constructor': '0324C5C0', 'vptr_site': '0324C691', 'payload_vptr': '0A1C5A60', 'getter': '06739340', 'type_cell': '0C16771C', 'type_id': '14'}, {'metadata': 'A94B890', 'singleton': 'A944600', 'factory_vptr': '0A1C5020', 'factory': '03B45F60', 'constructor': '03B45F60', 'vptr_site': '03B46026', 'payload_vptr': '0A1C5AE0', 'getter': '06739440', 'type_cell': '0C14F954', 'type_id': '16'}, {'metadata': 'A94C2A0', 'singleton': 'A943C08', 'factory_vptr': '0A1C41B0', 'factory': '0364CE40', 'constructor': '0364CE40', 'vptr_site': '0364CF1A', 'payload_vptr': '0A1C4B20', 'getter': '067222E0', 'type_cell': '0C2FD3CC', 'type_id': '17'}, {'metadata': 'A94B9B0', 'singleton': 'A944608', 'factory_vptr': '0A1C5050', 'factory': '02BB1D50', 'constructor': '02BB1D50', 'vptr_site': '02BB1E20', 'payload_vptr': '0A1C5B20', 'getter': '067394F0', 'type_cell': '0C2FD4E4', 'type_id': '18'}, {'metadata': 'A94B060', 'singleton': 'A944610', 'factory_vptr': '0A1C50C0', 'factory': '02FA4380', 'constructor': '02FA4380', 'vptr_site': '02FA444A', 'payload_vptr': '0A1C5080', 'getter': '06739500', 'type_cell': '0C56F82C', 'type_id': '19'}, {'metadata': 'A948948', 'singleton': 'A944618', 'factory_vptr': '0A1C5130', 'factory': '027B6960', 'constructor': '027B6960', 'vptr_site': '027B6A2A', 'payload_vptr': '0A1C50F0', 'getter': '06739510', 'type_cell': '0C14F9AC', 'type_id': '1A'}, {'metadata': 'A948D98', 'singleton': 'A944628', 'factory_vptr': '0A1C51D0', 'factory': '03890610', 'constructor': '03890610', 'vptr_site': '038906D6', 'payload_vptr': '0A1C5B60', 'getter': '06739530', 'type_cell': '0C14F9F4', 'type_id': '1C'}, {'metadata': 'A948B40', 'singleton': 'A944620', 'factory_vptr': '0A1C51A0', 'factory': '028C2130', 'constructor': '028C2130', 'vptr_site': '028C21FA', 'payload_vptr': '0A1C5160', 'getter': '06739520', 'type_cell': '0CC65234', 'type_id': '1B'}, {'metadata': 'A94B640', 'singleton': 'A944638', 'factory_vptr': '0A1C5240', 'factory': '02E384B0', 'constructor': '02E384B0', 'vptr_site': '02E3857A', 'payload_vptr': '0A1C5200', 'getter': '06739540', 'type_cell': '0CC3610C', 'type_id': '1D'}, {'metadata': 'A9492D8', 'singleton': 'A944650', 'factory_vptr': '0A1C5310', 'factory': '03A29260', 'constructor': '03A29260', 'vptr_site': '03A2932A', 'payload_vptr': '0A1C52D0', 'getter': '06739720', 'type_cell': '0C14FC9C', 'type_id': '1F'}, {'metadata': 'A94BEF8', 'singleton': 'A944640', 'factory_vptr': '0A1C5270', 'factory': '00CCAAD0', 'constructor': '00CCB110', 'vptr_site': '00CCB1C1', 'payload_vptr': '0A1C5BE0', 'getter': '00172700', 'type_cell': '0C14FBE4', 'type_id': '20'}, {'metadata': 'A94A9A0', 'singleton': 'A944648', 'factory_vptr': '0A1C52A0', 'factory': '03282130', 'constructor': '03282130', 'vptr_site': '03282201', 'payload_vptr': '0A1C5CA0', 'getter': '06739710', 'type_cell': '0CC36094', 'type_id': '21'}, {'metadata': 'A94BB38', 'singleton': 'A944658', 'factory_vptr': '0A1C5380', 'factory': '067326D0', 'constructor': '067326D0', 'vptr_site': '06732796', 'payload_vptr': '0A1C5CE0', 'getter': '06739830', 'type_cell': '0C14FCFC', 'type_id': '23'}, {'metadata': 'A94BAA0', 'singleton': 'A944660', 'factory_vptr': '0A1C53B0', 'factory': '067328B0', 'constructor': '067328B0', 'vptr_site': '06732976', 'payload_vptr': '0A1C5D20', 'getter': '067398E0', 'type_cell': '0C14FD3C', 'type_id': '24'}, {'metadata': 'A9466B0', 'singleton': 'A944668', 'factory_vptr': '0A1C53E0', 'factory': '00CCAB50', 'constructor': '00CCAED0', 'vptr_site': '00CCAF73', 'payload_vptr': '0A1C5410', 'getter': '00172790', 'type_cell': '0D700094', 'type_id': '25'}, {'metadata': 'A9468F0', 'singleton': 'A944668', 'factory_vptr': '0A1C53E0', 'factory': '00CCAB50', 'constructor': '00CCAED0', 'vptr_site': '00CCAF73', 'payload_vptr': '0A1C5410', 'getter': '00172790', 'type_cell': '0D700094', 'type_id': '25'}, {'metadata': 'A94BC50', 'singleton': 'A944670', 'factory_vptr': '0A1C5490', 'factory': '02D113C0', 'constructor': '02D113C0', 'vptr_site': '02D1148A', 'payload_vptr': '0A1C5DA0', 'getter': '06739A60', 'type_cell': '0C14FE34', 'type_id': '26'}, {'metadata': 'A949D98', 'singleton': 'A944688', 'factory_vptr': '0A1C5520', 'factory': '033C8AD0', 'constructor': '033C8AD0', 'vptr_site': '033C8B9A', 'payload_vptr': '0A1C5EE0', 'getter': '0673A070', 'type_cell': '0C14FF74', 'type_id': '27'}, {'metadata': 'A94A288', 'singleton': 'A944690', 'factory_vptr': '0A1C5590', 'factory': '03909900', 'constructor': '03909900', 'vptr_site': '039099CA', 'payload_vptr': '0A1C5550', 'getter': '0673A080', 'type_cell': '0C14FFBC', 'type_id': '28'}, {'metadata': 'A949948', 'singleton': 'A9446A8', 'factory_vptr': '0A1C56A0', 'factory': '06732E50', 'constructor': '06732E50', 'vptr_site': '06732F16', 'payload_vptr': '0A1C5FE0', 'getter': '0673A3D0', 'type_cell': '0C15009C', 'type_id': '2C'}, {'metadata': 'A94A0C8', 'singleton': 'A9446B0', 'factory_vptr': '0A1C56D0', 'factory': '03A1F180', 'constructor': '03A1F180', 'vptr_site': '03A1F251', 'payload_vptr': '0A1C6020', 'getter': '0673A410', 'type_cell': '0C80457C', 'type_id': '2D'}, {'metadata': 'A947008', 'singleton': 'A9446B8', 'factory_vptr': '0A1C5780', 'factory': '034F7400', 'constructor': '034F7400', 'vptr_site': '034F74CA', 'payload_vptr': '0A1C5740', 'getter': '0673A590', 'type_cell': '0C15016C', 'type_id': '2F'}, {'metadata': 'A94C5C0', 'singleton': 'A9446C0', 'factory_vptr': '0A1C57B0', 'factory': '06733030', 'constructor': '06733030', 'vptr_site': '067330F2', 'payload_vptr': '0A1C60E0', 'getter': '0673A640', 'type_cell': '0C1501D4', 'type_id': '30'}, {'metadata': 'A94ABF8', 'singleton': 'A9446A0', 'factory_vptr': '0A1C5670', 'factory': '038AE140', 'constructor': '038AE140', 'vptr_site': '038AE211', 'payload_vptr': '0A1C5630', 'getter': '0673A1D0', 'type_cell': '0C2FD404', 'type_id': '2A'}, {'metadata': 'A94AE00', 'singleton': 'A944698', 'factory_vptr': '0A1C55C0', 'factory': '06733210', 'constructor': '06733210', 'vptr_site': '067332DA', 'payload_vptr': '0A1C5F60', 'getter': '0673A1B0', 'type_cell': '0C2FD474', 'type_id': '2B'}, {'metadata': 'A94BCE8', 'singleton': 'A944678', 'factory_vptr': '0A1C54C0', 'factory': '06732A90', 'constructor': '06732A90', 'vptr_site': '06732B56', 'payload_vptr': '0A1C5E20', 'getter': '06739CA0', 'type_cell': '0C14FEB4', 'type_id': '32'}, {'metadata': 'A94BDA8', 'singleton': 'A944680', 'factory_vptr': '0A1C54F0', 'factory': '06732C70', 'constructor': '06732C70', 'vptr_site': '06732D36', 'payload_vptr': '0A1C5EA0', 'getter': '06739FF0', 'type_cell': '0C14FF34', 'type_id': '33'}, {'metadata': 'post-loop', 'singleton': 'none', 'factory_vptr': 'none', 'factory': '00CCBD90', 'constructor': '00CCBD90', 'vptr_site': '00CCC00B', 'payload_vptr': '0A1C60A0', 'getter': '0673A570', 'type_cell': '0C150124', 'type_id': '2E'}]

def main():
 p=argparse.ArgumentParser();p.add_argument('--source-root',type=Path,required=True);a=p.parse_args()
 out=Path(__file__).resolve().parent; repo=out.parents[2]; src=a.source_root/'target/pseudoc'
 sp=importlib.util.spec_from_file_location('world_elf',repo/'tools/census/r52_u4/elf.py')
 assert sp is not None and sp.loader is not None
 e=importlib.util.module_from_spec(sp);sp.loader.exec_module(e)
 assert Path(e.ELF).resolve()==(a.source_root/'_decomp/ps5-retail/eboot.elf').resolve()
 assert hashlib.sha256(e.m).hexdigest()==SHA
 eh=next(p for p in e.PH if p[0]==0x6474e550); ev,eo=eh[3],eh[2]
 assert e.m[eo:eo+4]==b'\x01\x1b\x03\x3b'
 n=struct.unpack_from('<I',e.m,eo+8)[0];fdes={}
 for i in range(n):
  pc,rel=struct.unpack_from('<ii',e.m,eo+12+8*i);fv=ev+rel;begin,size=struct.unpack('<iI',e.read(fv+8,8));assert fv+8+begin==ev+pc;fdes[ev+pc]=ev+pc+size
 starts=sorted(fdes)
 def containing(va):
  ix=bisect.bisect_right(starts,va)-1
  return starts[ix] if ix>=0 and va<fdes[starts[ix]] else None
 decoded={}
 def instructions(va):
  if va not in decoded:
   decoded[va]=e.dis(va,fdes[va]-va)
   assert decoded[va] and decoded[va][-1].address+decoded[va][-1].size==fdes[va],hex(va)
  return decoded[va]
 def scan(lo,hi):
  candidates=set()
  for s,end,off in e.code_segments():
   for bo in range(0,end-s,2**21):
    raw=e.m[off+bo:off+min(end-s,bo+2**21+12)]
    for shift in range(4):
     n=(len(raw)-shift)//4; val=np.frombuffer(raw,dtype='<i4',count=n,offset=shift).astype(np.int64)
     pos=s+bo+shift+np.arange(n,dtype=np.int64)*4; dest=pos+4+val
     for tail in (0,1,4):
      for ix in np.flatnonzero((dest+tail>=lo)&(dest+tail<hi)):
       owner=containing(int(pos[ix]))
       if owner is not None:candidates.add(owner)
  rows=[]
  for owner in sorted(candidates):
   for ins in instructions(owner):
    for op in ins.operands:
     if op.type==X86_OP_MEM and op.mem.base==X86_REG_RIP:
      target=ins.address+ins.size+op.mem.disp
      if lo<=target<hi:rows.append(dict(owner=f'{owner:08X}',site=f'{ins.address:08X}',target=f'{target:08X}',instruction=e.fmt(ins),bytes=ins.bytes.hex()))
  return rows
 result: dict[str, Any] = dict(kind='static-world-resource-contract',elf_sha256=SHA,runtime_base=BASE,research='1da32d59cb0568dfc97aeed306f6173daad4a7b8',runtime_observed=False,installed=False,production_acquisition_ready=False,receiver_rows=[],raw_functions={},source_sha256={},missing_pseudoc=[],native_git_blob_sha256={},hook_requests=[])
 text=(src/'02/021BADF0.c').read_text()
 pairs=re.findall(r'sub_21BBE90\(&v10, \*\(unsigned int \*\)\(qword_([A-F0-9]+) \+ 104\)\);\s*if \( v12 == 1 \)\s*\*\(_QWORD \*\)\(v10 \+ 16LL \* v11 \+ 8\) = &unk_([A-F0-9]+);',text)
 assert len(pairs)==37
 assert pairs==[(r['metadata'],r['singleton']) for r in RECEIVERS[:-1]]
 regcalls=[i for i in instructions(0x21BADF0) if i.mnemonic=='call' and i.operands[0].type==X86_OP_IMM and i.operands[0].imm==0x21BBE90]
 assert len(regcalls)==37
 cells={int(r['type_cell'],16) for r in RECEIVERS};initpins: dict[int, dict[str, Any]] = {}
 for start in [0x672CBF0,0x66322F0]:
  seq=instructions(start)
  for ix,ins in enumerate(seq):
   if ins.mnemonic!='mov' or len(ins.operands)!=2:continue
   dst,s=ins.operands
   if dst.type!=X86_OP_MEM or dst.mem.base!=X86_REG_RIP:continue
   cell=ins.address+ins.size+dst.mem.disp+4
   if cell not in cells or s.type!=X86_OP_REG:continue
   for prev in reversed(seq[:ix]):
    if s.reg in prev.regs_access()[1]:
     if prev.mnemonic in ('mov','movabs') and prev.operands[1].type==X86_OP_IMM:
      value=prev.operands[1].imm&0xffffffffffffffff
      initpins[cell]=dict(constant_site=f'{prev.address:08X}',store_site=f'{ins.address:08X}',value=f'{value:016X}',instructions=[e.fmt(prev),e.fmt(ins)])
     break
 assert set(initpins)==cells
 for r in RECEIVERS:
  row: dict[str, Any] = dict(r); v=int(r['payload_vptr'],16);g=int(r['getter'],16);cell=int(r['type_cell'],16);site=int(r['vptr_site'],16);ctor=int(r['constructor'],16)
  assert e.q(v+0x10)==g
  getter=instructions(g);assert len(getter)==2 and getter[0].mnemonic=='mov' and getter[0].operands[0].reg!=0 and getter[0].op_str.startswith('eax, dword ptr [rip') and getter[1].mnemonic=='ret'
  assert getter[0].address+getter[0].size+getter[0].operands[1].mem.disp==cell
  assert int(initpins[cell]['value'],16)>>32==int(r['type_id'],16)
  code=instructions(ctor);ix=next(k for k,i in enumerate(code) if i.address==site);load=code[ix];assert load.mnemonic=='lea' and load.address+load.size+load.operands[1].mem.disp==v
  if r['metadata']!='post-loop':
   assert e.q(int(r['singleton'],16))==int(r['factory_vptr'],16)
   assert e.q(int(r['factory_vptr'],16)+0x10)==int(r['factory'],16)
  row.update(getter_slot_cell=f'{v+0x10:08X}',getter_bytes=e.read(g,fdes[g]-g).hex(),constructor_neighborhood=[e.fmt(i) for i in code[max(0,ix-2):ix+16]],type_initializer=initpins[cell])
  result['receiver_rows'].append(row)
 result['reference_census']={name:scan(lo,hi) for name,lo,hi in [('image_maps',0xCC65B20,0xCC65B60),('structured_map',0xD6FF2C8,0xD6FF2E8),('factory_registry',0xC14F8A0,0xC14F8B0)]}
 funcs={int(r[k],16) for r in RECEIVERS for k in ['factory','constructor','getter']}
 funcs.update([0x21BADF0,0x21BBE90,0x21BBFD0,0xCCB2C0,0xCC9AD0,0xCCB110,0xCCBD90,0xCCC290,0xCCDFC0,0xCCFAC0,0xCD1A60,0xCD16D0,0xCD4D90,0x6738BD0,0x64D9620,0x4090E10,0x4091160,0x64D9830,0x64D9B80,0x64D9EB0,0x64E8860,0x3828380,0x64D9FF0,0x64DA520,0x699D430,0x14C9990,0x1BCBCD0,0x1BCC4E0,0x2253D90,0xC87990,0x2F2490,0x2F2630,0x3E4AEE0,0x672CBF0,0x66322F0,0x650A360,0x28AC9A0])
 for start in sorted(funcs):
  code=instructions(start);result['raw_functions'][f'{start:08X}']=dict(end=f'{fdes[start]:08X}',sha256=hashlib.sha256(e.read(start,fdes[start]-start)).hexdigest(),bytes=e.read(start,fdes[start]-start).hex(),instructions=[e.fmt(i) for i in code])
  path=src/f'{start:08X}'[:2]/f'{start:08X}.c'
  if path.exists():result['source_sha256'][str(path.relative_to(a.source_root))]=hashlib.sha256(path.read_bytes()).hexdigest()
  else:result['missing_pseudoc'].append(f'{start:08X}')
 result['tables']={f'{va:08X}':e.read(va,n).hex() for va,n in [(0x9E1F140,12),(0x9C7AE6C,4)]+[(0x9E8DC40+4*(f-1),4) for f in [0x36,0x22,0xA]]}
 paths=['crates/sv-prim/src/startup_prim_misc.rs','crates/sv-prim/src/startup_prim_rawview.rs','crates/sv-prim/src/startup_prim_texfamily.rs','crates/skylinevice-arena-host/src/abi/startup_texfamily_initial_upload.rs','crates/sv-vkcore/src/vk_formats.rs','crates/sv-vkcore/src/vk_buffers.rs','crates/sv-vkcore/src/vk_upload_ring.rs','crates/sv-stream-bridge/src/stream_upload.rs']
 for path in paths:
  blob=subprocess.run(['git','show',BASE+':'+path],cwd=repo,check=True,capture_output=True).stdout
  result['native_git_blob_sha256'][path]=hashlib.sha256(blob).hexdigest()
 hook_specs=[('WorldRegistryDefinitionAssign', 'CPU-write-domain', 13415104, 'original CPU body under shared writer token; not sufficient alone for prepublished registry pointer'), ('WorldRegistryPublish', 'CPU-write-domain', 13426624, 'enter before publication and hold through extension initialization; nested writers reentrant'), ('WorldRegistryRetire', 'CPU-write-domain', 13433536, 'before first registry/container unlink; original CPU continuation'), ('WorldExtensionClear', 'CPU-write-domain', 13441632, 'full chain clear before first payload destruction'), ('WorldExtensionSpliceA', 'CPU-write-domain', 13440720, 'selective splice; nesting from existing writer must not deadlock'), ('WorldExtensionSpliceB', 'CPU-write-domain', 13454736, 'selective splice before first unlink'), ('BillboardBufferInitialize', 'CPU-write-domain', 58884992, 'default/semantic and nested keyed-map initialization'), ('BillboardBufferInsert', 'CPU-write-domain', 105750512, 'complete primitive including seed and control/key/root stores; do not lock only final store'), ('BillboardImageInitialize', 'CPU-write-domain', 105748000, 'stage2 constructor through semantics and CPU source cleanup; nested publication'), ('BillboardImagePublish', 'CPU-write-domain', 67702288, 'whole default/keyed image map operation; preserve sibling map separate'), ('BillboardImageInsert', 'CPU-write-domain', 105748528, 'complete insert/rehash; root is initialized separately by caller'), ('BillboardImageShutdown', 'CPU-write-domain', 105810016, 'stage1 root drops and map clear, before default first ref decrement; entry JNE rel32 must relocate; preserve non-stage1 exit'), ('BillboardBufferShutdown', 'CPU-write-domain', 110744624, 'keyed roots -> table free -> default root; broad stage callback must coordinate domain'), ('BillboardMapsBootstrap', 'CPU-write-domain', 105408304, 'zero publication cells before first admitted reader; original stage/bootstrap order'), ('BillboardCurveImageCreate', 'source-fingerprint-owner-request', 67703136, 'shared image producer 128x1x1 1D half float; no new per-callsite thunk'), ('BillboardCurveSamples', 'source-fingerprint-not-detour', 105750192, '128 CPU-generated samples; preserve half conversion rounding immediate3')]
 for name,kind,va,note in hook_specs:
  code=instructions(va);window=[];size=0
  for i in code:
   window.append(i);size+=i.size
   if size>=5:break
  result['hook_requests'].append(dict(name=name,kind=kind,va=f'{va:08X}',bytes=e.read(va,size).hex(),whole_instruction_bytes=size,requirement=note))
 globals_specs=[('WorldExtensionFactoryRegistry',0xC14F8A0),('WorldRegistryTable',0xE758058),('WorldRegistryStride',0xE758060),('WorldRegistryPresence',0xE758078),('BillboardBufferMap',0xD6FF2D8),('BillboardBufferDefault',0xD6FF2C8),('BillboardBufferSemantic',0xD6FF2D0),('BillboardImageMapCount',0xCC65B38),('BillboardImageMapStorage',0xCC65B40),('BillboardImageDefault',0xCC65B20),('BillboardImageSemantic',0xCC65B58),('BillboardSiblingMapCount',0xCC65B48),('BillboardSiblingMapStorage',0xCC65B50),('BillboardSiblingDefault',0xCC65B30),('BillboardSiblingSemantic',0xCC65B5A),('BillboardCurveConfiguration',0xE7C42A0)]
 for name,va in globals_specs:
  result['hook_requests'].append(dict(name=name,kind='version-resolved-global',va=f'{va:08X}',bytes='',whole_instruction_bytes=0,requirement='named per-eboot symbol request; no guessed VA carry-over'))
 result['counts']=dict(registrations=len(pairs),unique_factories=len({r['factory'] for r in RECEIVERS[:-1]}),factory_receivers=len({r['payload_vptr'] for r in RECEIVERS[:-1]}),closed_receivers=len({r['payload_vptr'] for r in RECEIVERS}),receiver_rows=len(RECEIVERS),raw_functions=len(result['raw_functions']),hook_requests=len(result['hook_requests']))
 result['limits']=['Static source contract, not execution or installed hook coverage.','RIP census is decoded original FDE-covered direct references, not proof against arbitrary computed pointers or unframed code.','Original FDE function bytes are fingerprints. Only hook_requests executable entries are whole-instruction installation requests; fingerprints are not detours.','Native source hashes seal canonical Git blob bytes, not Windows CRLF checkout bytes.','Production map exclusion, coherent owner acquisition and multichannel image seed correction remain engineering dependencies.']
 result['review']={'reviewer':'Reviewer-Claude','scope':'independent source/ELF load-bearing claims; not exhaustive buffer-template replay','corrections_applied':['secondary optional buffer binding included','CC9AD0 type0A constructor included','member-subobject vptr wording','group count vs entry count','stage1 entry conditional branch relocation','bootstrap header vs group wording','capacity bound not original cfg length read'],'runtime_checked':False}
 (out/'evidence.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
 with (out/'hook-plan.tsv').open('w',encoding='utf-8',newline='') as f:
  w=csv.DictWriter(f,fieldnames=['name','kind','va','bytes','whole_instruction_bytes','requirement'],delimiter='\t',lineterminator='\n');w.writeheader();w.writerows(result['hook_requests'])
 print(json.dumps(result['counts'],indent=2))
if __name__=='__main__':main()
