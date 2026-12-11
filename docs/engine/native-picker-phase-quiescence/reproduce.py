"""Static R2 extraction only. Writes the owned evidence.json; never runs title code.
Canonical output/source manifest uses Git-clean blob bytes, not checkout CRLF.
"""
from pathlib import Path
import argparse, bisect, csv, hashlib, importlib.util, json, struct, subprocess
from capstone.x86_const import X86_OP_IMM, X86_OP_MEM, X86_OP_REG, X86_REG_RBP, X86_REG_RIP
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = '1909055378555a221399c0ef6543b10d0c77ab8c'
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
INCOMING = [{'append': '042C33D1', 'load': '042C33BA', 'slot': '-188', 'save': '042BC3A4', 'register': '042BC396', 'key': 'DAA25741', 'callback': '0622F390', 'kind': 'saved-register'}, {'append': '042C34A5', 'load': '042C348E', 'slot': '-230', 'save': '042B58CB', 'register': '042B58BD', 'key': '36A97B5A', 'callback': '06225CB0', 'kind': 'saved-register'}, {'append': '042C3579', 'load': '042C3562', 'slot': '-228', 'save': '042B9088', 'register': '042B907A', 'key': 'A23CD90D', 'callback': '0622C8C0', 'kind': 'saved-register'}, {'append': '042C364D', 'load': '042C3636', 'slot': '-178', 'save': '042C035D', 'register': '042C034F', 'key': '4840D234', 'callback': '06235070', 'kind': 'saved-register'}, {'append': '042C3723', 'load': '042C370C', 'slot': '-240', 'save': '042B15F5', 'register': '042B15E7', 'key': 'FB9287CF', 'callback': '06216340', 'kind': 'saved-register'}, {'append': '042C37FA', 'load': '042C37E3', 'slot': '-158', 'save': '042B1413', 'register': '042B1407', 'key': '0A475D5A', 'callback': '069A74F0', 'kind': 'helper-return'}, {'append': '042C38D1', 'load': '042C38BA', 'slot': '-1B8', 'save': '042C08D8', 'register': '042C08BC', 'key': '0347BE64', 'callback': '062350F0', 'kind': 'saved-register'}, {'append': '042C39A8', 'load': '042C3991', 'slot': '-140', 'save': '042A7BB2', 'register': '042A7BA4', 'key': 'A56DB768', 'callback': '062198A0', 'kind': 'saved-register'}, {'append': '042C3A7F', 'load': '042C3A68', 'slot': '-248', 'save': '042ADADD', 'register': '042ADACF', 'key': '0F68A535', 'callback': '062227F0', 'kind': 'saved-register'}, {'append': '042C3B56', 'load': '042C3B3F', 'slot': '-160', 'save': '042BE693', 'register': '042BE685', 'key': '9EDD8BE7', 'callback': '062303E0', 'kind': 'saved-register'}, {'append': '042C3C2D', 'load': '042C3C16', 'slot': '-258', 'save': '042A5CAB', 'register': '042A5BAA', 'key': 'F57AB340', 'callback': '01914620', 'kind': 'saved-register'}, {'append': '042C3D04', 'load': '042C3CED', 'slot': '-1F0', 'save': '042A3FB1', 'register': '042A3EA5', 'key': 'B24A020F', 'callback': '01914620', 'kind': 'saved-register'}, {'append': '042C3DDB', 'load': '042C3DC4', 'slot': '-198', 'save': '042C0DD3', 'register': '042C0DC5', 'key': '10BC7BF7', 'callback': '062351E0', 'kind': 'saved-register'}, {'append': '042C3EB2', 'load': '042C3E9B', 'slot': '-190', 'save': '042BF62F', 'register': '042BF621', 'key': '4BBEF3CD', 'callback': '06234260', 'kind': 'saved-register'}, {'append': '042C3F89', 'load': '042C3F72', 'slot': '-250', 'save': '042ADA74', 'register': '042AD97D', 'key': '40DED139', 'callback': '01914620', 'kind': 'saved-register'}, {'append': '042C4060', 'load': '042C4049', 'slot': '-148', 'save': '042B9627', 'register': '042B9622', 'key': '9C9C1A97', 'callback': '069A74F0', 'kind': 'helper-return'}, {'append': '042C4137', 'load': '042C4120', 'slot': '-180', 'save': '042B502C', 'register': '042B4EEA', 'key': 'EF78B920', 'callback': '06225660', 'kind': 'helper-latest-row'}, {'append': '042C420E', 'load': '042C41F7', 'slot': '-150', 'save': '042A95F4', 'register': '042A905E', 'key': '9107C953', 'callback': '0621AA80', 'kind': 'latest-row'}, {'append': '042C42E5', 'load': '042C42CE', 'slot': '-260', 'save': '042A3995', 'register': '042A3987', 'key': '3B60C318', 'callback': '06215440', 'kind': 'saved-register'}, {'append': '042C43BC', 'load': '042C43A5', 'slot': '-1E0', 'save': '042BED3C', 'register': '042BED2E', 'key': '87DF2DFD', 'callback': '062341C0', 'kind': 'saved-register'}, {'append': '042C4493', 'load': '042C447C', 'slot': '-170', 'save': '042C22DB', 'register': '042C22CD', 'key': '6145A448', 'callback': '062370A0', 'kind': 'saved-register'}, {'append': '042C456A', 'load': '042C4553', 'slot': '-1A8', 'save': '042C2945', 'register': '042C2937', 'key': 'EE702C43', 'callback': '06237D80', 'kind': 'saved-register'}, {'append': '042C464A', 'load': '042C4632', 'slot': '-1C0', 'save': '042C1D7C', 'register': '042C1D6E', 'key': 'F821A555', 'callback': '06236E80', 'kind': 'saved-register'}, {'append': '042C4729', 'load': '042C4711', 'slot': '-268', 'save': '042A4013', 'register': '042A3FFE', 'key': 'B764ABC2', 'callback': '062158D0', 'kind': 'saved-register'}, {'append': '042C4808', 'load': '042C47F0', 'slot': '-238', 'save': '042B527E', 'register': '042B5262', 'key': 'B1E79C53', 'callback': '06225980', 'kind': 'saved-register'}, {'append': '042C48D7', 'load': '042C48B6', 'slot': '-1D8', 'save': '042C1389', 'register': '042C1374', 'key': 'B9955C1A', 'callback': '06236D60', 'kind': 'saved-register'}]
FUNCTIONS = """042A3490 042A34C0 042A38A0 0283DB90 03797920 069A7200
069A74F0 069A7510 069A7180 06293D30 069A9370 069A99F0 06239980
01963020 06457910 01914620 00011550 0036E3F0 01EB3210 0645C4D0
036E01B0 03FB9710 044A1010 0472C820 06457520 06457710 036DC7C0
036DC5F0 037D1B40 037D2CA0 037D4110 037D5130 037D5290 037D5980
03731150 04498930 04499530 044998C0 0449BF50 08C01D50 08C021A0
064C0B00 069A1170 04FC2740 06998570 0699D430 037D3B40 037D3D80
01848C70 0124DBD0 008DE790 064FE420 042CDE70 06221690 064AA440 064CF3D0 03E9F500""".split()
# Selected spans, not a census of either giant builder or the 22 ingress callers.
SLICES = [(0x042C2E5E,0x042C2F04),(0x042C32F2,0x042C48E8),
 (0x042B4E8D,0x042B5033),(0x042A95B1,0x042A95FB),
 (0x042B13EB,0x042B141A),(0x042B95E4,0x042B962E),
 (0x044989D0,0x04498A6B),(0x044993E8,0x04499420),
 (0x044996CD,0x04499743),(0x044999E3,0x04499A54),
 (0x0449C0D5,0x0449C0F6),(0x037D1C1E,0x037D1C45),
 (0x037D281B,0x037D2833),(0x037D4477,0x037D4488),
 (0x037D48EA,0x037D48FB),(0x037D4BE0,0x037D4BF1),
 (0x037D57BA,0x037D57CB),(0x037D59FE,0x037D5A0F),
 (0x037D5C06,0x037D5C17),(0x037D68E4,0x037D68F5),
 (0x037D3BBE,0x037D3BCF),(0x069A4533,0x069A45A4),
 (0x069A030F,0x069A038A),(0x06999097,0x069990A3),
 (0x04FCA5D0,0x04FCA7B0),(0x0623AA18,0x0623AABC),
 (0x0645C697,0x0645C6E2),(0x064C0B00,0x064C0CC7),(0x04498974,0x044989A8),
 (0x0124DCBE,0x0124DCD9),(0x01849225,0x0184923B),(0x064FE5DD,0x064FE5F6),
 (0x042A6D70,0x042A6DF4)]


def main():
 p=argparse.ArgumentParser();p.add_argument('--source-root',default='D:/SkylineVice');p.add_argument('--verify-only',action='store_true');args=p.parse_args()
 source=Path(args.source_root)
 spec=importlib.util.spec_from_file_location('original_elf',ROOT/'tools/census/r52_u4/elf.py')
 assert spec is not None and spec.loader is not None
 el=importlib.util.module_from_spec(spec);spec.loader.exec_module(el)
 assert hashlib.sha256(el.m).hexdigest()==ELF_SHA
 eh=next(p for p in el.PH if p[0]==0x6474E550); va,off=eh[3],eh[2]
 assert el.m[off:off+4]==b'\x01\x1b\x03\x3b'
 ends={};fde_records={}
 for i in range(struct.unpack_from('<I',el.m,off+8)[0]):
  pc,rel=struct.unpack_from('<ii',el.m,off+12+8*i);fde,start=va+rel,va+pc
  begin,size=struct.unpack('<iI',el.read(fde+8,8));assert fde+8+begin==start
  ends[start]=start+size;fde_records[start]=dict(fde=f'{fde:08X}',header=el.read(fde,16).hex())
 starts=sorted(ends);cache={}
 def owner(site):
  a=starts[bisect.bisect_right(starts,site)-1];assert site<ends[a];return a
 def decode(a):
  if a not in cache:
   cache[a]=list(el.cs.disasm(el.read(a,ends[a]-a),a));assert sum(x.size for x in cache[a])==ends[a]-a,f'incomplete FDE {a:08X}'
  return cache[a]
 def exact(site):return next(x for x in decode(owner(site)) if x.address==site)
 def span(lo,hi):
  a=owner(lo);xs=[x for x in decode(a) if lo<=x.address<hi];assert xs and owner(hi-1)==a
  lo,hi=xs[0].address,xs[-1].address+xs[-1].size
  return dict(fde_start=f'{a:08X}',fde_end=f'{ends[a]:08X}',start=f'{lo:08X}',end=f'{hi:08X}',bytes=el.read(lo,hi-lo).hex(),instructions=[el.fmt(x) for x in xs])
 def writes_slot(x,disp):return bool(x.operands and x.operands[0].type==X86_OP_MEM and x.operands[0].mem.base==X86_REG_RBP and x.operands[0].mem.disp==disp and x.mnemonic=='mov')
 builder=decode(0x042A38A0)
 camera_calls=[x for x in builder if 0x042C2EC0<x.address<0x042C4A32 and x.mnemonic=='call']
 assert {x.op_str for x in camera_calls}=={'0x5d0100','0x8f67840','0x3a4ca0','0x3797920'}
 # Recover every append in THIS camera configuration interval, including final RCX/RAX arm.
 # Explicit addressing-pattern match excludes capacity/base and count stores.
 appends=[x.address for x in builder if 0x042C32F2<=x.address<0x042C48E8 and x.mnemonic=='mov' and (x.op_str.startswith('qword ptr [rbx + rdx*8],') or x.op_str.startswith('qword ptr [rbx + rax*8],'))]
 assert appends==[int(r['append'],16) for r in INCOMING]
 source_spans=[]
 for r in INCOMING:
  save,load,reg=[int(r[k],16) for k in ['save','load','register']];disp=-int(r['slot'][1:],16)
  assert writes_slot(exact(save),disp)
  latest=next(x for x in reversed(builder) if x.address<load and writes_slot(x,disp));assert latest.address==save
  ins=exact(load);assert ins.operands[1].type==X86_OP_MEM and ins.operands[1].mem.base==X86_REG_RBP and ins.operands[1].mem.disp==disp
  assert exact(reg).mnemonic=='call'
  if r['kind']=='helper-return':
   assert exact(reg).op_str=='0x69a7200'
   assert any(x.mnemonic=='mov' and x.op_str==f'edx, 0x{int(r["key"],16):x}' for x in builder if reg-50<x.address<reg)
  else:
   assert exact(reg).op_str==('0x69a9370' if r['kind']=='helper-latest-row' else '0x283db90')
   idx=next(i for i,x in enumerate(builder) if x.address==reg)
   st=next(x for x in reversed(builder[:idx]) if writes_slot(x,-0x68))
   sr=st.operands[1].reg;df=next(x for x in reversed(builder) if x.address<st.address and x.operands and x.operands[0].type==X86_OP_REG and x.operands[0].reg==sr)
   assert df.mnemonic=='lea' and df.address+df.size+df.operands[1].mem.disp==int(r['callback'],16)
   key=next(x.operands[1].imm for x in reversed(builder[:idx]) if x.mnemonic=='mov' and x.op_str.startswith('esi, 0x'))
   assert key==int(r['key'],16)
  source_spans.append(span(reg-115,save+7))
 # Original semantic joins: helper really registers, returns original row; +70 is actual ring drain.
 for r in INCOMING:
  if r['kind'] in ['latest-row','helper-latest-row']:
   reg,save=int(r['register'],16),int(r['save'],16)
   assert all(x.op_str in {'0x5d0100','0x8f67840','0x3a4ca0','0x8f67830','0x3797920'} for x in builder if reg<x.address<save and x.mnemonic=='call'),'intervening row mutation frontier'
 assert exact(0x069A725C).op_str=='0x283db90'
 assert exact(0x069A943F).op_str=='0x283db90'
 assert el.q(0xA1B7E60)==0x069A7180 and el.q(0xA1B7E78)==0x06293D30
 assert el.q(0xA1BAEB8)==0x06457910 and el.q(0xA1BAE90)==0x0036E3F0
 assert el.q(0xA1BAEB0)==0x00011550
 assert exact(0x064579BF).op_str.endswith('0x41f00000')
 assert exact(0x0472C82E).op_str=='eax, eax'
 assert exact(0x04498A4A).mnemonic=='call' and exact(0x04498A45).op_str=='edi, 1'
 assert exact(0x037D3B49).op_str.endswith(', 2')
 assert exact(0x0699909E).op_str=='0x4fc2740'
 assert exact(0x0449898E).op_str=='0x4499530' and exact(0x0449899E).op_str=='0x44998c0'
 assert exact(0x064C0BF5).op_str=='0x3a4ca0' and exact(0x064C0CAB).op_str=='0x3a4ca0'
 assert exact(0x069A4558).op_str=='0x8f67830'
 assert exact(0x0124DCCC).op_str=='word ptr [r14 + 8]'
 assert exact(0x064FE5DD).op_str=='word ptr [rbx + 0x10c8]'
 assert exact(0x01849236).op_str=='0x124dbd0'
 assert exact(0x064FE5F1).op_str=='0x8de790'
 assert exact(0x069A0365).op_str=='0x6998570'
 for a,t in [(0x064C0B43,0xC2F9E60),(0x069A4589,0xC2F9E60)]:
  x=exact(a);assert x.operands[0].type==X86_OP_MEM and x.address+x.size+x.operands[0].mem.disp==t
 rela_tables=[];relocs={}
 for kind,at,sz in [('dynamic',7,8),('plt',23,2)]:
  rva,size=el._tags.get(at,0),el._tags.get(sz,0)
  if not rva or not size:continue
  rela_tables.append(dict(kind=kind,va=f'{rva:08X}',size=size,sha256=hashlib.sha256(el.read(rva,size)).hexdigest()))
  for i in range(size//24):
   cell,info,addend=struct.unpack_from('<QQq',el.m,el.va2o(rva)+i*24)
   relocs.setdefault(cell,[]).append(dict(table=kind,index=i,cell=f'{cell:08X}',info=f'{info:016X}',addend=f'{addend & ((1<<64)-1):08X}'))
 cells={f'{c:08X}':dict(raw=el.read(c,8).hex(),resolved=f'{el.q(c) or 0:08X}',rela=relocs.get(c,[])) for c in [0xA1B7E60,0xA1B7E78,0xA1BAEB0,0xA1BAEB8,0xA1BAE90,0xA3BAAD8,0xA2BBDE0]}
 funcs=sorted({int(a,16) for a in FUNCTIONS}|{int(r['callback'],16) for r in INCOMING})
 originals={};exports={};missing=[]
 for a in funcs:
  xs=decode(a);raw=el.read(a,ends[a]-a);key=f'{a:08X}';f=source/'target/pseudoc'/key[:2]/(key+'.c')
  originals[key]=dict(start=key,end=f'{ends[a]:08X}',size=len(raw),sha256=hashlib.sha256(raw).hexdigest(),instruction_count=len(xs),**fde_records[a])
  if f.exists():exports[key]=dict(path=f'target/pseudoc/{key[:2]}/{key}.c',sha256=hashlib.sha256(f.read_bytes()).hexdigest(),decompile_failed='decompile failed:' in f.read_text(errors='replace'))
  else:missing.append(key)
  # Missing/skipped decompiles retain full original bytes; huge builder uses full bytes plus selected instruction slices, never pseudo-C attribution.
  if not f.exists() or 'decompile failed:' in f.read_text(errors='replace'):originals[key]['bytes']=raw.hex()
  if len(raw)<4096:originals[key]['instructions']=[el.fmt(x) for x in xs]
 spans=[span(lo,hi) for lo,hi in SLICES]+source_spans
 deps={}
 dep_paths=['tools/census/r52_u4/elf.py']+[f'docs/engine/{d}/{f}' for d in ['native-picker-receiver-closure','native-picker-seal-callbacks','native-world-capture-seal'] for f in ['README.md','contracts.tsv','names.tsv','evidence.json','reproduce.py']]+['docs/engine/native-world-list-contract/scheduler-closure.md']
 for path in dep_paths:
  raw=subprocess.check_output(['git','show',f'{BASE}:{path}'],cwd=ROOT);deps[path]=dict(revision=BASE,git_blob=subprocess.check_output(['git','rev-parse',f'{BASE}:{path}'],cwd=ROOT,text=True).strip(),sha256=hashlib.sha256(raw).hexdigest())
 def canonical(path):
  rel=path.relative_to(ROOT).as_posix();oid=subprocess.check_output(['git','hash-object','--path='+rel,str(path)],cwd=ROOT,text=True).strip();raw=path.read_bytes().replace(b'\r\n',b'\n')
  assert subprocess.check_output(['git','hash-object','--stdin'],input=raw,cwd=ROOT).decode().strip()==oid,'unexpected clean filter; do not silently normalize'
  return dict(git_blob=oid,sha256=hashlib.sha256(raw).hexdigest())
 manifest={p.name:canonical(p) for p in [HERE/'README.md',HERE/'contracts.tsv',HERE/'names.tsv',HERE/'reproduce.py']}
 with (HERE/'contracts.tsv').open(newline='',encoding='utf-8') as f:contracts=list(csv.DictReader(f,delimiter='\t'))
 with (HERE/'names.tsv').open(newline='',encoding='utf-8') as f:names=list(csv.DictReader(f,delimiter='\t'))
 assert all(len(r)==10 and None not in r and all(r.values()) for r in contracts)
 assert all(len(r)==4 and None not in r and all(r.values()) for r in names)
 out=dict(schema='skylinevice-picker-phase-quiescence-v1',baseline=BASE,elf=dict(path=str(source/'_decomp/ps5-retail/eboot.elf'),sha256=ELF_SHA),scope='static configured camera incoming slice and concrete lifecycle dispatch; no runtime',
 gates=dict(camera_incoming_saved_pointer_definitions_closed=True,configured_camera_incoming_slice_closed=True,phase_lifecycle_quiescence_closed=False,visibility_reset_repopulation_schedule_closed=False,picker_camera_epoch_closed=False,completed_ingress_reentrancy_closed=False,deadlock_safe_capture_schedule_closed=False,all_selected_receivers_closed=False,whole_world_source_lifetime_closed=False,production_borrow_issuer_exists=False),
 camera_incoming=INCOMING,original_fdes=originals,original_spans=spans,rela_tables=rela_tables,cells=cells,source_exports=exports,missing_exports=missing,source_pins=deps,canonical_git_blob_manifest=manifest,
 frontiers=[dict(id='R2-C',from_node='CA04800 camera0692AC8F and actual26predecessors',to_node='C354748 ingress06265E50/06267E80 and snapshot0645C6DC',missing='actual task/child acknowledgement ofC354748+10C0 gate linkedconditionallyby0124DBD0;alreadyactivearm;CA04800+70 ringcallbacks and+2B8 object/obj+E0 children;survivingingressintervals;no sameepochassumption'),dict(id='R2-L',from_node='04498930 event1;04499530 event8;069A1170 kind2 reset',to_node='all actual ingress/phase readers, source reset/repopulation and event20 reconstruction',missing='event8 at0449898E resets/refdrops/frees064C0B00 BEFOREAD94DB0 wait; prove actual prior reader receipt;kind2 firstbulkclear069A4558 to camera launch;event1/event20 recovery;notprovider-lockanalysis')],
 counts=dict(camera_incoming=len(INCOMING),full_original_fdes=len(originals),original_spans=len(spans),missing_exports=len(missing),contracts=len(contracts),aliases=len(names),source_pins=len(deps)))
 dest=HERE/'evidence.json'
 if args.verify_only:
  old=json.loads(dest.read_text());assert old==out,'receipt differs from fresh original extraction'
 else:dest.write_text(json.dumps(out,indent=2)+'\n',encoding='utf-8')
 print(json.dumps(dict(counts=out['counts'],gates=out['gates'],verified=args.verify_only),indent=2))

if __name__=='__main__':main()
