"""Static source/recipe audit only. Never executes title, helpers or recipe."""
from pathlib import Path
import collections,hashlib,json,re,struct,subprocess
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
from elftools.elf.elffile import ELFFile
R=Path(__file__).parent
p=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
cs=Cs(CS_ARCH_X86,CS_MODE_64);cs.detail=True
with p.open('rb') as f:
 e=ELFFile(f);segments=list(e.iter_segments())
 def rd(a,n):
  for s in segments:
   if s['p_type']=='PT_LOAD' and s['p_vaddr']<=a and a+n<=s['p_vaddr']+s['p_filesz']:
    f.seek(s['p_offset']+a-s['p_vaddr']);return f.read(n)
  raise ValueError(hex(a))
 source_data=rd(0xC90510,0xC933B6-0xC90510)
 range_sha=hashlib.sha256(source_data).hexdigest()
 orig=list(cs.disasm(source_data,0xC90510))
 assert sum(i.size for i in orig)==0xC933B6-0xC90510
 stores=[];writers={i:[] for i in range(512)}
 for i in orig:
  # Every non-stack store is to one of the four output aliases.
  for oi,o in enumerate(i.operands):
   if o.type==3 and (o.access&2 or (oi==0 and i.mnemonic.startswith(('mov','vmov','vpextr','vextract')))) and i.reg_name(o.mem.base)!='rbp':
    b=i.reg_name(o.mem.base)
    assert b in ['rdi','rbx','r8'],(hex(i.address),i.op_str)
    assert o.mem.index==0
    off=o.mem.disp;n=o.size
    assert 0<=off<=off+n<=512
    for k in range(off,off+n):writers[k].append(f'{i.address:08X}')
    stores.append((i.address,off,n,i.bytes.hex(),i.mnemonic+' '+i.op_str))
 assert all(writers.values()),[hex(k) for k,v in writers.items() if not v]
 (R/'output-stores.tsv').write_text('va\toffset\twidth\tbytes\toperation\n'+'\n'.join(f'{a:08X}\t{o:03X}\t{n}\t{b}\t{op}' for a,o,n,b,op in stores)+'\n')
 (R/'byte-coverage.tsv').write_text('offset\toriginal_writer_sites\n'+'\n'.join(f'{k:03X}\t'+','.join(v) for k,v in writers.items())+'\n')
 helpers={}
 for name,start,end in [('engine_slot',0xE414F0,0xE419EE),('residency_lookup',0x697B90,0x697CF9),('proxy_radius',0x1FA93A0,0x1FA9593)]:
  data=rd(start,end-start);ii=list(cs.disasm(data,start));calls=[];tls=[];wr=[]
  for i in ii:
   if i.mnemonic=='call':calls.append({'va':f'{i.address:08X}','target':i.op_str})
   if 'fs:' in i.op_str or 'gs:' in i.op_str:tls.append({'va':f'{i.address:08X}','operation':i.mnemonic+' '+i.op_str})
   for o in i.operands:
    if o.type==3 and o.access&2 and i.reg_name(o.mem.base) not in ['rbp','rsp']:
     wr.append({'va':f'{i.address:08X}','operation':i.mnemonic+' '+i.op_str})
  helpers[name]={'range':[f'{start:08X}',f'{end:08X}'],'sha256':hashlib.sha256(data).hexdigest(),'calls':calls,'TLS':tls,'nonstack_writes':wr}
  (R/f'{start:08X}-helper.asm').write_text('\n'.join(f'{i.address:08X} {i.bytes.hex():<30} {i.mnemonic} {i.op_str}'.rstrip() for i in ii)+'\n')
 (R/'helpers.json').write_text(json.dumps(helpers,indent=2)+'\n')
 assert not helpers['engine_slot']['calls'] and not helpers['engine_slot']['TLS'] and not helpers['engine_slot']['nonstack_writes']
 assert not helpers['proxy_radius']['nonstack_writes']
recipe=(R/'numeric_recipe.S').read_text();code='\n'.join(x.split('#')[0] for x in recipe.splitlines())
assert not re.search(r'\b(call|insertq)\b|\b[fg]s:',code)
assert '[r11 + 0xc]' not in code and '[r11 + 0x10]' not in code
for site in ['00C91135','00C928E5','00C9131E','00C915C4']:
 snippet=recipe.split('L_'+site+':',1)[1].split('L_',1)[0]
 assert ('shr' in snippet or 'rorx' in snippet) and ', 24' in snippet,(site,snippet)
assert 'rorx ecx, ecx, 24' in recipe
# Static vectors: only exact representables, direct masks and source-defined
# conversion behavior. This is not a run of the numerical code/fixture.
expected={'axes_14':int.from_bytes(struct.pack('<ee',1.0,2.0),'little'),'axes_20':int.from_bytes(struct.pack('<ee',0.5,-1.0),'little'),'axes_18_low':int.from_bytes(struct.pack('<e',4.0),'little'),'previous_masks':[(((x&0xffffffff)<<16)&0x1ff0000) for x in [-1,0,383]],'current_low9':[(x&0x1ff) for x in [-1,0,383]],'tail_aux_plus2':[((x+2)&0xffffffff) for x in [-1,0,383]]}
assert expected['axes_14']==0x40003c00 and expected['axes_20']==0xbc003800
assert expected['previous_masks']==[0x1ff0000,0,0x17f0000]
(R/'direct-vector-expectations.json').write_text(json.dumps(expected,indent=2)+'\n')
# Complete marker xref census (conservative candidate starts, not code execution).
refs=json.loads((R/'global-refs.json').read_text())
callback=[x for x in refs if x['target']=='0A3E9C98']
assert callback and not any(x['access']&2 or x['mnemonic']=='lea' for x in callback)
relocs=json.loads((R/'callback-relocations.json').read_text())
assert not relocs['callback_or_C90510_relocations'] and not relocs['marker_address_addends']
with p.open('rb') as f:source_sha=hashlib.file_digest(f,'sha256').hexdigest()
manifest={x.name:hashlib.sha256(x.read_bytes()).hexdigest() for x in sorted(R.iterdir()) if x.is_file() and x.suffix in ['.S','.rs','.md','.tsv','.asm','.py']}
compiles={}
for label,cmd in [('native_assembly',['clang','-c','-mavx2','-mfma','-mf16c','-mbmi','-mbmi2',str(R/'numeric_recipe.S'),'-o',str(R/'numeric_recipe.obj')]),('Rust_API',['rustc','--edition','2024','-D','warnings','--crate-type','lib','--crate-name','lighting_numeric_contract',str(R/'api.rs'),'-o',str(R/'numeric_contract.rlib')])]:
 run=subprocess.run(cmd,capture_output=True,text=True)
 compiles[label]={'command':cmd,'exit_code':run.returncode,'stdout':run.stdout,'stderr':run.stderr}
 assert run.returncode==0,compiles[label]
result={'source_elf_sha256':source_sha,'source_range_sha256':range_sha,'original_instructions':len(orig),'output_store_sites':len(stores),'initialized_bytes':len(writers),'callback_marker_rip_candidates':len(callback),'callback_writers_or_address_publications':0,'callback_cell_or_function_relocations':0,'checks':{'all_original_bytes_decoded':True,'all_output_writes_in_512':True,'all_512_bytes_initialized':True,'both_30_store_arms_N1':True,'no_native_calls_guest_TLS_SSE4a':True,'no_resource0_1_argument_reads':True,'engine_slot_CPU_leaf':True,'static_vector_masks_and_exact_halfs':True},'compile':compiles,'execution':{'tests':False,'original_helpers':False,'numeric_reference':False,'title_GPU_window':False},'remaining_static_numeric_frontiers':[],'production_owner_installed':False,'lighting_complete':False,'files_sha256':manifest}
(R/'verification.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({k:v for k,v in result.items() if k!='files_sha256'},indent=2))
