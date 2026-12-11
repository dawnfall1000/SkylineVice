"""Pin evidence and validate reference shaders only. No tests/GPU/title."""
from pathlib import Path
import hashlib,json,struct,subprocess,csv
root=Path(__file__).resolve().parent;out=root/'data';private=Path.cwd()/'target/depth-copy'
sha=lambda b:hashlib.sha256(b).hexdigest()
def git(*args):return subprocess.check_output(['git',*args])
baseline='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542';sibling=git('rev-parse','3e63b08d').decode().strip()
prefix='crates/skylinevice-arena-host/src/post/native_post/output_initialization_evidence/'
pins={'baseline':baseline,'unequal_prerequisite':sibling,'sources':[],'commands':[],'scope':'static diagnosis, not native runtime implementation or acceptance'}
# Preserve pooled query results and selected pseudocode, never write any DB.
for src,name in [(Path.cwd()/'target/query-copy.txt','pooled-copy.txt'),(Path.cwd()/'target/query-deserialize.txt','pooled-deserialize.txt')]:
 z=src.read_bytes();(out/name).write_bytes(z);pins['sources'].append({'path':str(src),'sha256':sha(z),'published':name})
for addr in ['0026A900','00219770','01342F90','03949ED0','08512C90','08516CB0','00256670','01BCC4E0','01BCC370','0386A690','040D4180']:
 src=Path('D:/SkylineVice/target/pseudoc')/addr[:2]/(addr+'.c');z=src.read_bytes();(out/(addr+'.c')).write_bytes(z)
 pins['sources'].append({'path':str(src),'sha256':sha(z),'published':addr+'.c'})
for p in ['crates/skylinevice-arena-host/src/startup_output.rs','crates/skylinevice-arena-host/src/post/startup_display_direct_suffix.rs','crates/sv-shader/src/decode.rs','crates/sv-shader/src/optab_ext.inc','third_party/KytyPS5/src/graphics/shader/recompiler/frontend/decode/ImageOps.cpp','third_party/KytyPS5/src/graphics/guest_gpu/gpu_defs.h','third_party/KytyPS5/src/libs/agc.cpp','third_party/KytyPS5/src/graphics/shader/shader.h']:
 z=git('show',baseline+':'+p);live=(Path.cwd()/p).read_bytes();assert live.replace(b'\r\n',b'\n')==z.replace(b'\r\n',b'\n'),p
 pins['sources'].append({'revision':baseline,'path':p,'blob':git('rev-parse',baseline+':'+p).decode().strip(),'sha256':sha(z),'worktree_sha256':sha(live),'comparison':'identical after CRLF normalization'})
for n in ['CONTRACT.md','depth_resolve.vert','depth_resolve.frag']:
 z=git('show',sibling+':'+prefix+n);(private/n).write_bytes(z)
 pins['sources'].append({'revision':sibling,'path':prefix+n,'blob':git('rev-parse',sibling+':'+prefix+n).decode().strip(),'sha256':sha(z)})
# Complete the exact missing MIMG09 tail without changing the shared decoder.
z=(private/'stage120.sga').read_bytes();h,c=struct.unpack_from('<II',z,8);head=z[16:16+h];code=z[16+h:]
w0,w1=struct.unpack_from('<II',code,0x44)
tail=dict(pc='00044',opcode=((w0>>18)&127)|((w0&1)<<7),raw_words=[f'{w0:08X}',f'{w1:08X}'],name='image_store_mip',dmask=(w0>>8)&15,dimension=(w0>>3)&7,vaddr=w1&255,vdata=(w1>>8)&255,srsrc=((w1>>16)&31)*4,d16=bool(w1>>31),a16=bool((w1>>30)&1),next_pc='0004C',next_word=f'{struct.unpack_from("<I",code,0x4c)[0]:08X}',source='pinned Kyty ImageOps.cpp DecodeMimgOpcode / DecodeMimg / operand extraction; shared disasm output stops at44')
assert (tail['opcode'],tail['dmask'],tail['dimension'],tail['vaddr'],tail['vdata'],tail['srsrc'],tail['d16'],tail['a16'],tail['next_word'])==(9,1,1,4,0,8,False,False,'BF810000')
regs_start=32+struct.unpack_from('<Q',head,32)[0];regs=dict(struct.unpack_from('<II',head,regs_start+8*k) for k in range(head[92]));assert [regs[k] for k in [0x207,0x208,0x209]]==[8,8,1]
specials_at=0x28+struct.unpack_from('<Q',head,0x28)[0];modifier=struct.unpack_from('<I',head,specials_at+0x10)[0];assert (specials_at,modifier)==(0x60,0x21)
(out/'isa-tail.json').write_text(json.dumps({'tail':tail,'workgroup':[8,8,1],'specials':{'header_field_offset':'28','field_relative_value':'38','resolved_header_offset':'60','dispatch_modifier_offset':'70','dispatch_modifier':modifier,'enabled_bit0':bool(modifier&1)},'shader_executable_end':'00050','code_carrier_sha256':sha(code),'data_bitpath':'load source R32UInt X -> same VGPR0 -> store destination R32UInt X; no FP arithmetic or destination read'},indent=2)+'\n')
# Revalidate the sibling's unmodified helper as a static native route reference.
sdk=Path('D:/VulkanSDK/1.4.363.1/Bin')
for stage in ['vert','frag']:
 src=private/('depth_resolve.'+stage);spv=private/(src.name+'.spv')
 for cmd in [[str(sdk/'glslangValidator.exe'),'-V','--target-env','vulkan1.3','-S',stage,'-o',str(spv),str(src)],[str(sdk/'spirv-val.exe'),'--target-env','vulkan1.3',str(spv)],[str(sdk/'spirv-dis.exe'),str(spv)]]:
  r=subprocess.run(cmd,capture_output=True,text=True);assert r.returncode==0,(cmd,r.stdout,r.stderr)
  pins['commands'].append(dict(argv=cmd,exit_code=r.returncode,stdout=r.stdout if 'spirv-dis' not in cmd[0] else 'retained as helper-'+stage+'.spvasm',stderr=r.stderr))
  if 'spirv-dis' in cmd[0]:(out/('helper-'+stage+'.spvasm')).write_text(r.stdout)
 pins['sources'].append({'path':str(spv),'sha256':sha(spv.read_bytes()),'payload':'private target only'})
frag=(out/'helper-frag.spvasm').read_text();assert frag.count('OpImageFetch')==1 and 'OpKill' not in frag and 'EarlyFragmentTests' not in frag and 'OpImageWrite' not in frag
assert 'FragDepth' in frag and 'DepthReplacing' in frag
# Narrow official-doc receipts: no full-doc mirror outside exclusive evidence scope.
specsha='5adf3d5f0c06dabf6c532aa263d2dcade334341a'
selection={'images':[(114,173)],'fragops':[(1069,1077),(1911,1955),(2088,2122)],'spirvenv':[(3800,3852)],'renderpass':[],'copies':[],'formats':[],'textures':[]}
sections=[]
for name,spans in selection.items():
 src=Path.cwd()/('target/spec/'+name+'.adoc');z=src.read_bytes();lines=z.decode().splitlines();pins['sources'].append({'url':f'https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/{specsha}/'+('appendices/' if name=='spirvenv' else 'chapters/')+name+'.adoc','sha256':sha(z),'authority':'official Khronos Vulkan-Docs source; spec main commit pinned; downloaded source not hardware observation'})
 for lo,hi in spans:sections.append(f'## {name}.adoc lines{lo}..{hi}\n'+ '\n'.join(f'{k+1}: {lines[k]}' for k in range(lo-1,hi)))
(out/'spec-excerpts.md').write_text('# Official Vulkan source excerpts\n\nPin '+specsha+'\n\n'+'\n\n'.join(sections)+'\n')
(out/'build.log').write_bytes((Path.cwd()/'target/static-build.log').read_bytes())
pins['checks']={'elf_decode':'eight whole ranges decoded; see receipt.json','program_join_rows':sum(1 for _ in csv.DictReader((out/'program-join.tsv').open(),delimiter='\t')),'selected_index':120,'selected_stage':120,'shader_tail':'manual exact operand decode corroborated by pinned Kyty decoder','reference_helper':'VS/FS freshly compiled and spirv-val pass, not executed','tests_executed':False,'GPU_window_title_executed':False,'canonical_modified':False,'runtime_implementation_claimed':False,'shared_cache_used':False}
# Queue only instruction starts verified in this source-pinned decode.
starts={line.split(':',1)[0] for src in out.glob('*.asm') for line in src.read_text().splitlines() if ':' in line}
queue=list(csv.DictReader((root/'names-queue.tsv').open(),delimiter='\t'));assert len(queue)==9
assert all(row['kind']!='site' or row['va'] in starts for row in queue)
pins['checks']['names_queued']=len(queue)
pins['published_text_normalization']='Generated evidence text uses LF, strips trailing horizontal whitespace and excess final blank lines; source_sha256 entries hash original inputs before normalization.'
(out/'sources.json').write_text(json.dumps(pins,indent=2)+'\n')
for artifact in out.iterdir():
 if artifact.is_file():
  text=artifact.read_text();artifact.write_text('\n'.join(line.rstrip() for line in text.splitlines()).rstrip()+'\n',newline='\n')
manifest=[{'path':str(p.relative_to(root)).replace('\\','/'),'bytes':p.stat().st_size,'sha256':sha(p.read_bytes())} for p in sorted(root.rglob('*')) if p.is_file() and p.name!='file-manifest.json' and '__pycache__' not in p.parts]
(root/'file-manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
print(json.dumps(pins['checks'],indent=2))
