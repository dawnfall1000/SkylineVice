"""Read-only mounted FXDB metadata inventory; mirrors sv-effects' SGD5 framing.
Does not lower shaders, execute the title, or copy program payloads into output.
"""
import argparse, hashlib, json, struct
from pathlib import Path
from typing import Any
p=argparse.ArgumentParser(); p.add_argument('input'); p.add_argument('output'); p.add_argument('--offset',type=lambda x:int(x,0),default=0); p.add_argument('--length',type=lambda x:int(x,0)); a=p.parse_args()
with Path(a.input).open('rb') as f:
 f.seek(a.offset); b=f.read(a.length) if a.length is not None else f.read()
at=0

def take(n):
 global at
 assert 0<=n<=len(b)-at,(hex(at),n,len(b))
 s=at; at+=n; return (s,at)
def raw(n):
 s,e=take(n);return b[s:e]
def word(): return struct.unpack('<I',raw(4))[0]
def sized(): return take(word())
def arr(stride): return take(word()*stride)
def name():
 z=raw(raw(1)[0]); assert z[-1]==0; return z[:-1].decode('ascii')
def bytes_at(r): return b[r[0]:r[1]]
def nhash(z):
 h=0
 for c in z.lower().replace(b'\\',b'/'):
  h=((h+c)*1025)&0xffffffff; h^=h>>6
 h=(h*9)&0xffffffff; return ((h^(h>>11))*32769)&0xffffffff
assert raw(4)==b'SGD5'; headers=[word(),word()]; shared={}
for _ in range(word()):
 r=sized(); assert r[1]-r[0]>=20; shared[struct.unpack_from('<I',b,r[0]+16)[0]]=r
shared_sem=sized(); stages=[]
for family in range(6):
 rows=[]
 for ordinal in range(word()):
  n=name(); flags=raw(1)[0]; wrapper=sized(); key=raw(8).hex(); metadata=take(0x90); extension=sized()
  rows.append(dict(family=family,ordinal=ordinal,name=n,flags=flags,wrapper_span=wrapper,metadata_span=metadata,key=key,metadata_flags=struct.unpack_from('<Q',b,metadata[0]+8)[0],compute_side_indices=list(b[metadata[0]+0x58:metadata[0]+0x5C])))
 stages.append(rows)
selected: list[dict[str, Any]]=[]; total=word()
for ordinal in range(total):
 n=name(); trailing=word(); indices=[]
 for fam in range(6): indices.append(list(struct.unpack('<'+'I'*((lambda r:r[1]-r[0])(r:=arr(4))//4),bytes_at(r))))
 take(0x50)
 for stride in [0x10,0x18,0x44,0x24]: arr(stride)
 techniques=arr(4); passes=arr(24); arr(4)
 size=word()
 if size!=0x80000000: take(size)
 primary=sized(); parameters=sized(); side=[]
 for _ in range(word()&0xffffff):
  size=word(); side.append(shared[word()] if size==0x80000000 else take(size))
 names=sized()
 if n.lower() not in ['taa2','taa2u','postfx','postfx_lut','avgluminancecompute','blurfilters','temporalaa','localexposure','bilateralgrid','postfx_aces','im','postfx_footage','entitymask']: continue
 entry: dict[str, Any]=dict(effect=n,ordinal=ordinal,techniques=[],semantics=[],side_records=[])
 for start in range(techniques[0],techniques[1],4):
  w=struct.unpack_from('<I',b,start)[0]; no=w&0x7fff; first=(w>>15)&0x1ff; count=w>>24
  ns=names[0]+no; ne=b.index(0,ns,names[1]); tn=b[ns:ne]
  recipes=[]
  for relative in range(count):
   row=bytes_at((passes[0]+24*(first+relative),passes[0]+24*(first+relative+1)))
   fs=range(5,6) if row[5] else range(0,5); picked=[]
   for fam in fs:
    if row[fam]:
     stage=stages[fam][indices[fam][row[fam]-1]]
     picked.append({k:stage[k] for k in ['family','ordinal','name','flags','metadata_span','wrapper_span','key','metadata_flags','compute_side_indices']})
   recipes.append(dict(relative=relative,stages=picked,graphics_side_indices=list(row[18:22])))
  entry['techniques'].append(dict(name=tn.decode('ascii'),hash=f'{nhash(tn):08X}',first=first,recipes=recipes))
 if primary[1]>primary[0]:
  num=struct.unpack_from('<H',b,primary[0])[0]
  for i in range(num):
   s=primary[0]+8+24*i
   entry['semantics'].append(dict(class_=(b[s]>>4)&3,hash=f'{struct.unpack_from("<I",b,s+16)[0]:08X}',alternate=f'{struct.unpack_from("<I",b,s+20)[0]:08X}'))
 for i,r in enumerate(side):
  z=bytes_at(r); counts=[z[j] for j in [10,11,12,13,15]]; pos=24; keys=[]
  for kind,num in zip(['A','B','C','D','F'],counts):
   for j in range(num):
    h,k,f,d=struct.unpack_from('<IBBH',z,pos); pos+=8; keys.append(dict(table=kind,hash=f'{h:08X}',kind=k,flags=f,dword=d))
  entry['side_records'].append(dict(index=i,span=r,keys=keys))
 selected.append(entry)
out=dict(input_sha256=hashlib.sha256(b).hexdigest(),input_size=len(b),parsed=at,trailing=b[at:].hex(),effect_total=total,stage_counts=[len(x) for x in stages],selected=selected)
Path(a.output).write_text(json.dumps(out,indent=2)+'\n')
for e in selected:
 print(e['effect'],e['ordinal'])
 for t in e['techniques']:
  if e['effect'] in ['TAA2','TAA2U','postfx']:
   print(' ',t['name'],t['hash'],[(x['relative'],[(s['family'],s['ordinal'],s['name']) for s in x['stages']]) for x in t['recipes']])
print('parsed',at,'of',len(b),'effects',total,'selected',len(selected))