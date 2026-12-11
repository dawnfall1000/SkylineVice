"""CPU-only original-ELF/selected-shader evidence. No test/GPU/title execution.
The SPIR-V surgery is a diagnostic experiment, NOT an installed transformer.
All payloads and native modules stay in private target; tracked output is metadata.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path

import struct
import subprocess
from typing import Any
from capstone import Cs, CS_ARCH_X86, CS_MODE_64

p = argparse.ArgumentParser()
p.add_argument('--repo', type=Path, default=Path.cwd())
p.add_argument('--source-root', type=Path, default=Path('D:/SkylineVice'))
p.add_argument('--diagnostic-root', type=Path, default=Path('D:/SkylineVice/.worktrees/t_c31c3a1a/target/post-diagnosis'))
p.add_argument('--sdk', type=Path, default=Path('D:/VulkanSDK/1.4.363.1/Bin'))
a = p.parse_args()
a.repo = a.repo.resolve()
out = a.repo / 'target/depth-static'
out.mkdir(parents=True, exist_ok=True)
evidence = Path(__file__).resolve().parent
sha = lambda b: hashlib.sha256(b).hexdigest()
receipt: dict[str, Any] = {'scope': 'static diagnosis and module validation only; not production lowering or GPU equivalence', 'commands': [], 'sources': [], 'elf': [], 'tests_executed': False, 'gpu_title_executed': False}
def run(cmd):
    r = subprocess.run([str(x) for x in cmd], cwd=a.repo, capture_output=True, text=True)
    receipt['commands'].append({'argv': [str(x) for x in cmd], 'exit_code': r.returncode, 'stdout': r.stdout, 'stderr': r.stderr})
    if r.returncode: raise RuntimeError(receipt['commands'][-1])
    return r.stdout

def source(path, spans=()):
    b = path.read_bytes()
    entry = {'path': str(path), 'bytes': len(b), 'sha256': sha(b)}
    if spans:
        lines = b.decode('utf-8').splitlines()
        entry['excerpts'] = [{'first': lo, 'last': hi, 'text': '\n'.join(f'{i+1}: {lines[i]}' for i in range(lo-1, min(hi, len(lines))))} for lo,hi in spans]
    receipt['sources'].append(entry)
    return b

elf = source(a.source_root / '_decomp/ps5-retail/eboot.elf')
assert sha(elf) == '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
phoff = struct.unpack_from('<Q',elf,32)[0]
psz,pnum = struct.unpack_from('<HH',elf,54)
segs = [struct.unpack_from('<IIQQQQQQ',elf,phoff+i*psz) for i in range(pnum)]
def data(va,n):
    s = next(s for s in segs if s[0]==1 and s[3]<=va and va+n<=s[3]+s[5])
    return elf[s[2]+va-s[3]:s[2]+va-s[3]+n]
md = Cs(CS_ARCH_X86,CS_MODE_64)
for name,lo,hi in [('depth_selected',0x384AE66,0x384B542),('depth_publish_dependency',0x384B542,0x384B602),('post_dispatch_flush',0x384B99A,0x384B9C8),('destination_creator',0x3FD140C,0x3FD15C1),('destination_depth_flag',0x3FD1862,0x3FD186B),('source_creator',0x42385EF,0x4238671),('extent_minimum_init',0x3838AB2,0x3838AC4)]:
    b = data(lo,hi-lo)
    ins = list(md.disasm(b,lo))
    assert ins and sum(i.size for i in ins)==hi-lo
    entry = dict(name=name,start=f'{lo:08X}',end=f'{hi:08X}',sha256=sha(b),instructions=len(ins))
    receipt['elf'].append(entry)
    (out/(name+'.asm')).write_text('\n'.join(f'{i.address:08X} {i.bytes.hex()} {i.mnemonic} {i.op_str}' for i in ins)+'\n')
literal_va=0x3838AB2+9+struct.unpack('<i',data(0x3838AB2+5,4))[0]
assert struct.unpack('<H',data(literal_va,2))[0]==1
seed_va=0x3FD155C+8+struct.unpack('<i',data(0x3FD155C+4,4))[0]
seed=list(struct.unpack('<4I',data(seed_va,16)))
assert seed==[2,0,15,0]
receipt['literals']={'extent_minimum':{'va':f'{literal_va:08X}','u16':1},'depth_alias_request_seed':{'va':f'{seed_va:08X}','dwords':seed},'depth_flag_side_branch':'03FD1586 -> 03FD1862 sets request byte0x18 to1 ->03FD15AD'}

# Pooled canonical export and coherent native owner, not a private renamed DB.
source(a.source_root/'target/pseudoc/03/03FCFED0.c',[(1263,1336)])
source(a.source_root/'target/pseudoc/03/03837D00.c',[(1,8)])
for rel,spans in [
 ('crates/skylinevice-arena-host/src/post/startup_display_direct_suffix.rs',[(74,129),(233,283),(355,363),(390,398),(452,468)]),
 ('crates/skylinevice-arena-host/src/startup_output.rs',[(2896,2906),(2914,2937),(2954,2959)]),
 ('crates/sv-shader/src/mem/spirv.rs',[(332,375),(1103,1147)]),
 ('crates/sv-shader/src/reflect.rs',[(871,887),(1823,1839),(1843,1859)]),
 ('crates/sv-vkcore/src/vk_targets.rs',[(28,35),(96,123)]),
 ('crates/sv-vkcore/src/vk_formats.rs',[(268,276)]),
]: source(a.repo/rel,spans)

inputs = a.diagnostic_root / 'in-complete'
with (inputs/'manifest.tsv').open(encoding='utf-8') as f:
    reader = csv.DictReader(f,delimiter='\t')
    fields=reader.fieldnames
    rows=[r for r in reader if r['effect']=='postfx' and r['family']=='5' and r['ordinal']=='935' and r['archive_offset']=='0x40000']
assert len(rows)==1 and rows[0]['key']=='db0928cbb39a1194'
assert fields is not None
row=rows[0]
stages=out/'selected'
stages.mkdir(exist_ok=True)
sga=source(inputs/row['blob'])
(stages/row['blob']).write_bytes(sga)
with (stages/'manifest.tsv').open('w',newline='',encoding='utf-8') as f:
    w=csv.DictWriter(f,fields,delimiter='\t',lineterminator='\n');w.writeheader();w.writerow(row)
run([a.repo/'target/static-build/debug/sga_code.exe',stages/row['blob'],out/'cs935.bin'])
code=(out/'cs935.bin').read_bytes()
assert len(code)==448
isa=run([a.repo/'target/static-build/debug/disasm.exe',out/'cs935.bin'])
(out/'cs935.isa.txt').write_text(isa)
# Executable body ends at 0x9c. Padded/literal data after that is not another reachable store.
assert '0007c image_gather4_lz' in isa and '00094 image_store' in isa and '0009c s_endpgm' in isa
executable_listing=isa.split('0009c s_endpgm',1)[0]
assert len([line for line in executable_listing.splitlines() if 'image_' in line])==2
w0,w1=struct.unpack_from('<II',code,0x94)
assert (w0>>8)&15 == 1 and (w0>>18)&127 == 8
assert (w1&255, (w1>>8)&255, ((w1>>16)&31)*4)==(4,0,8)
receipt['shader']={'manifest_row':row,'sga_sha256':sha(sga),'code_sha256':sha(code),'reachable_end':'000A0','gather_pc':'0007C','store_pc':'00094','store_dmask':1,'store_address_first_vgpr':4,'store_data_vgpr':0,'store_first_sgpr':8,'original_destination_loads':0}
run([a.repo/'target/static-build/debug/lower_all.exe','--manifest',stages/'manifest.tsv','--out',out/'original-lower','--report',out/'original-lower.tsv','--jobs','1','--spirv-val',a.sdk/'spirv-val.exe','--target-env','vulkan1.3'])
with (out/'original-lower.tsv').open() as f:
    report=list(csv.DictReader(f,delimiter='\t'))
assert len(report)==1 and report[0]['lower']=='pass' and report[0]['spirv_val']=='pass'
receipt['original_lower_report']=report
spv=(out/'original-lower/spv/40000-CS-935-db0928cbb39a1194.spv').read_bytes()
prior=source(a.diagnostic_root/'lower-complete/spv/40000-CS-935-db0928cbb39a1194.spv')
assert spv==prior,'coherent lower differs from diagnostic artifact'
words=list(struct.unpack('<'+'I'*(len(spv)//4),spv))
inst=[];k=5
while k<len(words):
    count=words[k]>>16;op=words[k]&65535
    assert count>0
    inst.append((op,words[k+1:k+count]));k+=count
assert k==len(words)
reads=[x for op,x in inst if op==98]
assert len(reads)==1
read=reads[0]
extracts=[x for op,x in inst if op==81 and len(x)==4 and x[2]==read[1]]
assert sorted(x[3] for x in extracts)==[1,2,3]
oldcomps={x[1] for x in extracts}
constructs=[x for op,x in inst if op==80 and len(x)==6 and set(x[3:])==oldcomps]
assert len(constructs)==1
construct=constructs[0]
storage_types=[x for op,x in inst if op==25 and len(x)==8 and x[6]==2]
assert len(storage_types)==1 and storage_types[0][-1]==0
storage=storage_types[0]
float_type=storage[1]
zero=words[3];header=words[:5];header[3]+=1
new=[];inserted=False
for op,x in inst:
    if op==17 and x[0] in (55,56): continue
    if op==98 and x==read: continue
    if op==81 and x[1] in oldcomps: continue
    if op==25 and x==storage: x=x[:-1]+[3]  # ImageFormat R32f.
    if op==80 and x==construct: x=x[:3]+[zero]*3
    if op==54 and not inserted:
        new += [(4<<16)|43,float_type,zero,0]  # float32 zero, dead GBA values.
        inserted=True
    new += [((len(x)+1)<<16)|op]+x
assert inserted
candidate=struct.pack('<'+'I'*(len(header)+len(new)),*(header+new))
(out/'diagnostic-r32f.spv').write_bytes(candidate)
run([a.sdk/'spirv-val.exe','--target-env','vulkan1.3',out/'diagnostic-r32f.spv'])
run([a.sdk/'spirv-val.exe','--target-env','vulkan1.3',out/'original-lower/spv/40000-CS-935-db0928cbb39a1194.spv'])
receipt['diagnostic_delta']={'original_sha256':sha(spv),'candidate_sha256':sha(candidate),'production_transformer_changed':False,'original_image_reads':1,'candidate_image_reads':0,'image_writes':1,'removed_extracts':[1,2,3],'format':'Unknown -> R32f','unchanged':'all instructions except typed image declaration, dead-channel construction, preservation read/extracts, formatless capabilities and new float zero constant','spirv_val':'pass'}
for stage in ['vert','frag']:
    glsl=evidence/('depth_resolve.'+stage)
    source(glsl)
    run([a.sdk/'glslangValidator.exe','-V','--target-env','vulkan1.3','-S',stage,'-o',out/('depth_resolve.'+stage+'.spv'),glsl])
    run([a.sdk/'spirv-val.exe','--target-env','vulkan1.3',out/('depth_resolve.'+stage+'.spv')])
    receipt['diagnostic_delta'][stage+'_module_sha256']=sha((out/('depth_resolve.'+stage+'.spv')).read_bytes())
    run([a.sdk/'spirv-dis.exe',out/('depth_resolve.'+stage+'.spv'),'-o',out/('depth_resolve.'+stage+'.spvasm')])
frag=(out/'depth_resolve.frag.spvasm').read_text()
assert frag.count('OpImageFetch ')==1 and 'OpImageRead ' not in frag
assert 'DepthReplacing' in frag and 'EarlyFragmentTests' not in frag
assert 'OpKill' not in frag and 'OpDemote' not in frag and 'OpImageSample' not in frag
receipt['diagnostic_delta']['fragment_access']='one mip0 OpImageFetch, extract X, write FragDepth; no discard/sample/destination-read/early-tests'
(out/'receipt.json').write_text(json.dumps(receipt,indent=2)+'\n')
print(json.dumps({'elf_ranges':len(receipt['elf']),'original_lower':report[0]['lower'],'original_spirv_val':report[0]['spirv_val'],'diagnostic_r32f_spirv_val':'pass','native_resolve_modules':'both compiled and validated','original_spv_matches_prior':True,'output':str(out/'receipt.json')},indent=2))
