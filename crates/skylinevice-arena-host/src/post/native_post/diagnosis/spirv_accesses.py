"""Offline SPIR-V descriptor-operation inventory, using SDK grammar opcodes.
Tracks only pointer/image preserving operations, never arbitrary numeric ID equality.
Reports static potential accesses, not path-sensitive first-use initialization.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct
p=argparse.ArgumentParser();p.add_argument('--spv',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--grammar',type=Path,default=Path('D:/VulkanSDK/1.4.363.1/Include/spirv/unified1/spirv.core.grammar.json'));a=p.parse_args()
grammar=json.loads(a.grammar.read_text());ops={v['opcode']:v for v in grammar['instructions']}
a.out.parent.mkdir(parents=True,exist_ok=True)
rows=[];unknown=[]
for path in sorted(a.spv.glob('*.spv')):
 raw=path.read_bytes();w=struct.unpack('<'+'I'*(len(raw)//4),raw);assert w[0]==0x07230203
 ins=[];at=5;decor={};types={};variables={};idtype={}
 while at<len(w):
  count,op=w[at]>>16,w[at]&65535;assert count and at+count<=len(w)
  args=list(w[at+1:at+count]);spec=ops[op];name=spec['opname'];descs=spec.get('operands',[])
  fields={};cursor=0
  for d in descs:
   if d.get('quantifier'):break
   if cursor>=len(args):break
   fields[d.get('name',d['kind'])]=(cursor,args[cursor],d['kind']);cursor+=1
  kinds=[d['kind'] for d in descs]
  rid=args[kinds.index('IdResult')] if 'IdResult' in kinds else None
  rt=args[0] if kinds and kinds[0]=='IdResultType' else None
  if rid is not None:idtype[rid]=rt
  if name.startswith('OpType') and rid is not None:types[rid]=name
  if name=='OpVariable':variables[rid]=args[2]
  if name=='OpDecorate' and len(args)>=3 and args[1] in (33,34):decor.setdefault(args[0],{})[args[1]]=args[2]
  ins.append((at,name,args,rid,rt));at+=count
 roots={v:{v} for v,d in decor.items() if 33 in d and 34 in d}
 resource_type=lambda t:types.get(t,'') in ['OpTypeImage','OpTypeSampler','OpTypeSampledImage','OpTypePointer']
 changed=True
 while changed:
  changed=False
  for off,name,args,rid,rt in ins:
   if rid is None:continue
   src=[]
   if name in ['OpAccessChain','OpInBoundsAccessChain','OpPtrAccessChain','OpInBoundsPtrAccessChain','OpCopyObject','OpImage','OpImageTexelPointer']:src=args[2:3]
   elif name=='OpLoad' and resource_type(rt):src=args[2:3]
   elif name=='OpSampledImage':src=args[2:4]
   elif name=='OpPhi' and resource_type(rt):src=args[2::2]
   elif name=='OpSelect' and resource_type(rt):src=args[3:5]
   found=set().union(*(roots.get(x,set()) for x in src))
   if found and not found<=roots.get(rid,set()):roots.setdefault(rid,set()).update(found);changed=True
 access={v:set() for v in roots if v in decor};sites={v:[] for v in access}
 def mark(var,kind,off,name):
  for v in roots.get(var,set()):
   access[v].add(kind);sites[v].append(f'{off*4:X}:{name}')
 for off,name,args,rid,rt in ins:
  if name=='OpLoad' and len(args)>2 and not resource_type(rt):mark(args[2],'R',off,name)
  elif name=='OpStore':mark(args[0],'W',off,name)
  elif name in ['OpCopyMemory','OpCopyMemorySized']:
   mark(args[0],'W',off,name);mark(args[1],'R',off,name)
  elif name.startswith('OpAtomic'):
   ptr=args[0] if name in ['OpAtomicStore','OpAtomicFlagClear'] else args[2]
   mark(ptr,'R' if name=='OpAtomicLoad' else 'W' if name=='OpAtomicStore' else 'RW',off,name)
  elif name=='OpImageWrite':mark(args[0],'W',off,name)
  elif name.startswith(('OpImageSample','OpImageSparseSample','OpImageGather','OpImageDrefGather','OpImageSparseGather','OpImageRead','OpImageSparseRead','OpImageFetch','OpImageSparseFetch')):mark(args[2],'R',off,name)
  elif name.startswith('OpImageQuery'):mark(args[2],'query',off,name)
 for v,d in sorted(decor.items()):
  if v not in access:continue
  rows.append([path.stem,hashlib.sha256(raw).hexdigest(),v,d[34],d[33],','.join(sorted(access[v])) or 'declared-unused',','.join(sites[v])])
with a.out.open('w',newline='',encoding='utf-8') as f:
 writer=csv.writer(f,delimiter='\t',lineterminator='\n');writer.writerow('module spv_sha256 variable descriptor_set binding static_access operation_byte_offsets'.split());writer.writerows(rows)
print(json.dumps({'modules':len(list(a.spv.glob('*.spv'))),'descriptor_rows':len(rows),'grammar_sha256':hashlib.sha256(a.grammar.read_bytes()).hexdigest(),'scope':'static potential operations; not path-sensitive initialized bytes; unsupported lowering has no module'},indent=2))
