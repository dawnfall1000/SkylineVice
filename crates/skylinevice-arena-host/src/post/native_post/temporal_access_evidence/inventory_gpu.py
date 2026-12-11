"""Inventory actual original ISA and lowered SPIR-V, never reflection alone.
Offline analysis of existing private artifacts; no builds, tests, GPU or title.
Run from this worktree using py -3.12. Generated shader payloads stay private.
"""
from pathlib import Path
import csv,hashlib,json,re,struct,subprocess
R=Path(__file__).parent
REF=Path('D:/SkylineVice/.worktrees/t_58f7ef37/crates/skylinevice-arena-host/src/post/native_post')
INPUT=Path('D:/SkylineVice/.worktrees/t_c31c3a1a/target/post-diagnosis')
DIS=Path('D:/SkylineVice/.worktrees/t_25a39780/target/private-analysis/debug/disasm.exe')
SDK=Path('D:/VulkanSDK/1.4.363.1')
P=R/'gpu';P.mkdir(exist_ok=True)
def sha(b):return hashlib.sha256(b).hexdigest()
def tsv(name,head,rows):
 with (P/name).open('w',newline='',encoding='utf-8') as f:
  w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(head.split());w.writerows([[('-' if x=='' else x) for x in row] for row in rows])
meta=list(csv.DictReader((REF/'diagnosis/data/semantic-routes.tsv').open(),delimiter='\t'))
stages=list(csv.DictReader((REF/'diagnosis/data/stage-contracts.tsv').open(),delimiter='\t'))
with (P/'stage-contracts.tsv').open('w',newline='') as f:
 w=csv.DictWriter(f,fieldnames=stages[0].keys(),delimiter='\t',lineterminator='\n');w.writeheader();w.writerows(r for r in stages if r['ordinal'] in ['2640','2646','2644','2645','2641','2642'] and r['stage']=='CS')
# Preserve authoritative parent rows without importing production source.
selected=[r for r in meta if r['ordinal'] in ['2640','2646','2644','2645','2641','2642'] and r['stage']=='CS']
with (P/'semantic-routes.tsv').open('w',newline='') as f:
 w=csv.DictWriter(f,fieldnames=meta[0].keys(),delimiter='\t',lineterminator='\n');w.writeheader();w.writerows(selected)
receipt={'disassembler':str(DIS),'disassembler_sha256':sha(DIS.read_bytes()),'source_commit':'7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542','source_tool':'crates/sv-shader/src/bin/disasm.rs','stages':[]}
for o,key in [(2640,'75ecb14bdf0d8f10'),(2646,'059d7e7f08b83d32'),(2644,'7266706cd550f665'),(2645,'da4a429c9e924503'),(2641,'45ddedddccb53749'),(2642,'89ea2e65da829983')]:
 wrapper=INPUT/'in-complete'/f'40000-5-{o}-{key}.sga'
 spv=INPUT/'lower-complete/spv'/f'40000-CS-{o}-{key}.spv'
 raw=wrapper.read_bytes();hl,cl=struct.unpack_from('<II',raw,8);code=raw[16+hl:16+hl+cl]
 h=raw[16:16+hl];specials=0x28+struct.unpack_from('<Q',h,0x28)[0];dispatch_modifier=struct.unpack_from('<I',h,specials+0x10)[0]
 dis=subprocess.run([str(DIS),str(wrapper)],check=True,capture_output=True,text=True).stdout
 # Exclude shader info/trailing metadata beyond first endpgm, not source instructions.
 ins=[]
 for l in dis.splitlines():
  m=re.match(r'\s*\d+ ([0-9a-f]+) (\S+)\s+(.*)',l)
  if m:ins.append((int(m[1],16),m[2],m[3],l))
  if m and m[2]=='s_endpgm':break
 (P/f'cs{o}.isa.txt').write_text('\n'.join(x[3] for x in ins)+'\n')
 sm={r['ResourcePath']:r['semantic'] for r in meta if r['ordinal']==str(o) and r['stage']=='CS'}
 by={x[0]:k for k,x in enumerate(ins)};succ={};branches=[];last_scc='entry';last_vcc='entry'
 leaders={0};regs={0:('USER[0]',0,'ABI'),2:('USER[2]',0,'ABI')};access=[]
 for k,(pc,n,args,line) in enumerate(ins):
  nxt=ins[k+1][0] if k+1<len(ins) else None
  target=re.search(r'-> 0x([0-9a-f]+)',args)
  if target:
   tar=int(target[1],16);succ[pc]=[tar] if n=='s_branch' else [nxt,tar]
   leaders.add(tar)
   if nxt is not None:leaders.add(nxt)
   if n!='s_branch':branches.append([f'{pc:05X}',n,f'{nxt:05X}',f'{tar:05X}',last_scc if 'scc' in n else last_vcc if 'vcc' in n else 'EXEC as last written by original ISA'])
  else:succ[pc]=[] if n=='s_endpgm' else ([nxt] if nxt is not None else [])
  if n.startswith('s_load_dword'):
   m=re.match(r's(\d+), s\[(\d+)\], off (0x[0-9a-f]+)',args)
   if m:
    dst,base,off=int(m[1]),int(m[2]),int(m[3],16);count=int(n.split('x')[1]) if 'x' in n else 1
    root=regs.get(base,(f'SGPR[{base}]',0,'unresolved'))
    if base in (0,2) and pc<(0x1bd8 if o==2640 else 0x3670 if o==2646 else 1<<30):root=(f'USER[{base}]',0,'ABI')
    path=f'{root[0]}+0x{root[1]+off:x}'
    if count==2 and root[0].startswith('USER'):
     regs[dst]=(f'{root[0]}[0x{root[1]+off:x}]',0,f'{pc:05X}')
     regs[dst+1]=regs[dst]
    else:
     for j in range(count):regs[dst+j]=(root[0],root[1]+off+4*j,f'{pc:05X}')
  if n.startswith('image_'):
   words=args.split(';')[0].split();w0,w1=int(words[0],16),int(words[1],16);reg=((w1>>16)&31)*4
   root=regs.get(reg,(f'SGPR[{reg}]',0,'unresolved'));path=f'{root[0]}+0x{root[1]:x}'
   dmask=(w0>>8)&15
   # Exact CPU-uniform conditions for the two selected resolve tails.
   pred='original CFG reachability and per-invocation EXEC (see cfg/branch/ISA tables)'
   if o in (2640,2646):
    if path=='USER[2]+0x230':pred='u32(A+a4)!=0; EXEC restored to all lanes before tail'
    elif path=='USER[2]+0x250':pred='u32(A+68)!=0; EXEC restored to all lanes before tail'
    elif path=='USER[2]+0x210':pred='u32(A+68)==0; EXEC restored to all lanes before tail'
    elif path in ['USER[2]+0x270','USER[2]+0x1d0','USER[2]+0x1f0']:pred='unconditional tail after EXEC=-1; NOT gated by A+48'
   access.append([f'{pc:05X}',n,f'{dmask:X}',path,sm.get(path,'common/indirect: see semantic-routes'),root[2],pred])
  if n.startswith(('s_cmp','s_and','s_or','s_xor','s_add','s_sub')):last_scc=f'{pc:05X} {n} {args}'
  if n.startswith('v_cmp') or (n.startswith('s_') and args.startswith(('vcc_lo','vcc_hi'))):last_vcc=f'{pc:05X} {n} {args}'
 tsv(f'cs{o}-original-access.tsv','pc operation dmask ResourcePath semantic descriptor_load_pc predicate',access)
 tsv(f'cs{o}-branches.tsv','pc instruction fallthrough taken condition_producer',branches)
 tsv(f'cs{o}-cfg.tsv','pc instruction successors',[[f'{pc:05X}',n,','.join(f'{s:05X}' for s in succ[pc])] for pc,n,_,_ in ins])
 # SPIR-V opcode/byte-offset provenance, including lowerer-only queries/preservation reads.
 gram=json.loads((SDK/'Include/spirv/unified1/spirv.core.grammar.json').read_text());ops={x['opcode']:x for x in gram['instructions']}
 binary=spv.read_bytes();w=struct.unpack('<'+'I'*(len(binary)//4),binary);at=5;roots={};bindings={};types={};records=[];block=0;cfg=[];defs={}
 while at<len(w):
  wc,op=w[at]>>16,w[at]&65535;a=list(w[at+1:at+wc]);spec=ops[op];name=spec['opname'];kinds=[x['kind'] for x in spec.get('operands',[])];rid=a[kinds.index('IdResult')] if 'IdResult' in kinds else None
  if name=='OpDecorate' and len(a)>=3 and a[1]==33:bindings[a[0]]=a[2];roots[a[0]]={a[0]}
  if name.startswith('OpType') and rid is not None:types[rid]=name
  if name=='OpLabel':block=a[0]
  if rid is not None:defs[rid]=(at*4,name,a)
  if name in ['OpBranch','OpBranchConditional','OpSwitch','OpReturn','OpUnreachable','OpStore']:
   cfg.append([f'{at*4:X}',block,name,','.join(map(str,a))])
  if rid is not None:
   src=[]
   if name in ['OpAccessChain','OpInBoundsAccessChain','OpCopyObject','OpImage','OpImageTexelPointer']:src=a[2:3]
   elif name=='OpLoad' and types.get(a[0]) in ['OpTypeImage','OpTypeSampler','OpTypeSampledImage','OpTypePointer']:src=a[2:3]
   elif name=='OpSampledImage':src=a[2:4]
   if src:roots[rid]=set().union(*(roots.get(x,set()) for x in src))
  if name.startswith('OpImage'):
   v=a[0] if name=='OpImageWrite' else a[2] if len(a)>2 else None
   records.append([f'{at*4:X}',block,name,','.join(str(bindings[x]) for x in sorted(roots.get(v,set())) if x in bindings),','.join(map(str,a))])
  at+=wc
 tsv(f'cs{o}-lowered-image-ops.tsv','byte_offset block opcode bindings operands',records)
 tsv(f'cs{o}-lowered-cfg.tsv','byte_offset block opcode operands',cfg)
 needed=set()
 def visit(v):
  if v in needed or v not in defs:return
  needed.add(v);_,name,a=defs[v]
  if name=='OpLoad':visit(a[2])
  elif name in ['OpLogicalAnd','OpLogicalOr','OpLogicalNot','OpIEqual','OpINotEqual','OpULessThan','OpSelect','OpBitwiseAnd','OpShiftRightLogical','OpCompositeExtract','OpImageQuerySize','OpImageQuerySizeLod']:
   for s in a[2:]:visit(s)
 for _,_,name,args in cfg:
  if name=='OpBranchConditional':visit(int(str(args).split(',')[0]))
 tsv(f'cs{o}-lowered-predicate-defs.tsv','result_id byte_offset opcode operands',[[v,f'{defs[v][0]:X}',defs[v][1],','.join(map(str,defs[v][2]))] for v in sorted(needed)])
 val=subprocess.run([str(SDK/'Bin/spirv-val.exe'),'--target-env','vulkan1.3',str(spv)],capture_output=True,text=True)
 receipt['stages'].append(dict(ordinal=o,key=key,dispatch_modifier=f'{dispatch_modifier:08X}',wave32=bool(dispatch_modifier&(1<<15)),wrapper=str(wrapper),wrapper_sha256=sha(raw),code_sha256=sha(code),code_bytes=len(code),spv=str(spv),spv_sha256=sha(binary),image_instructions=len(access),lowered_image_instructions=len(records),static_spirv_val_exit=val.returncode,static_spirv_val_output=val.stdout+val.stderr))
(P/'fingerprints.json').write_text(json.dumps(receipt,indent=2)+'\n')
print(json.dumps(receipt,indent=2))
