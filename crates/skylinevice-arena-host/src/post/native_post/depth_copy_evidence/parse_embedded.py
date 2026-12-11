"""Parse original Sh effect framing recovered from DeserializeFxdbEffect.
Payloads remain private target files. Does not execute title or shaders.
"""
from pathlib import Path
import struct,json,hashlib,csv
root=Path(__file__).resolve().parent
b=(Path.cwd()/'target/depth-copy/copy.sgd').read_bytes();at=8
assert b[:4]==bytes.fromhex('53680601')
def take(n):
 global at
 assert n>=0 and at+n<=len(b),(at,n)
 start=at;at+=n;return b[start:at]
def u32():return struct.unpack('<I',take(4))[0]
def sized():return take(u32())
def name():
 z=take(take(1)[0]);assert z[-1]==0;return z[:-1].decode()
stages=[]
for family in range(6):
 count=u32();fs=[]
 for ordinal in range(count):
  n=name();flags=take(1)[0];wrapper_start=at+4;wrapper=sized();metadata=take(144);extension=sized()
  assert wrapper[:8]==b'sgaProg\0'
  h,c=struct.unpack_from('<II',wrapper,8);assert len(wrapper)==16+h+c
  out=Path.cwd()/f'target/depth-copy/stage{ordinal}.sga'
  if ordinal in [120,124]:out.write_bytes(wrapper)
  fs.append(dict(family=family,ordinal=ordinal,name=n,flags=flags,wrapper_offset=wrapper_start,wrapper_len=len(wrapper),wrapper_sha256=hashlib.sha256(wrapper).hexdigest(),header_sha256=hashlib.sha256(wrapper[16:16+h]).hexdigest(),code_sha256=hashlib.sha256(wrapper[16+h:]).hexdigest(),code_bytes=c,metadata_sha256=hashlib.sha256(metadata).hexdigest(),extension_bytes=len(extension)))
 stages.append(fs)
print('stages',list(map(len,stages)),'at',hex(at))
take(72);take(8)
for stride in [16,24,68,36]:take(u32()*stride)
tech_start=at+4;tech=take(u32()*4);pass_start=at+4;passes=take(u32()*24);take(u32()*4)
print('tech bytes',len(tech),'pass bytes',len(passes),'at',hex(at))
for _ in range(3):sized()
side_count=u32()&0xffffff
for _ in range(side_count):sized()
names_start=at+4;names=sized()
# DeserializeFxdbEffect stops after sized names; retain unexplained file trailer explicitly.
trailing=b[at:];assert trailing==bytes.fromhex('0100000000'),(at,len(b),trailing.hex())
rows=[]
for i in range(len(tech)//4):
 w=struct.unpack_from('<I',tech,4*i)[0];off=w&0x7fff;first=(w>>15)&0x1ff;count=w>>24
 n=names[off:names.index(0,off)].decode();assert count==1
 p=passes[24*first:24*(first+1)];assert p[:5]==bytes(5)
 idx=p[5];assert 0<idx<=len(stages[5]);s=stages[5][idx-1]
 rows.append(dict(table_index=i,technique=n,technique_word=f'{w:08X}',technique_file_offset=tech_start+4*i,pass_index=first,pass_file_offset=pass_start+24*first,pass_compute_one_based=idx,stage_ordinal=s['ordinal'],stage_name=s['name'],wrapper_offset=s['wrapper_offset'],code_sha256=s['code_sha256']))
assert len(rows)==125
with (root/'data/program-join.tsv').open('w',newline='') as f:
 w=csv.DictWriter(f,fieldnames=rows[0].keys(),delimiter='\t',lineterminator='\n');w.writeheader();w.writerows(rows)
selected=rows[120];assert selected['stage_ordinal']==120 and selected['technique']=='CS_CopySubresourceTex_1_Dst2d_Src2d'
(root/'data/embedded.json').write_text(json.dumps(dict(effect_sha256=hashlib.sha256(b).hexdigest(),parsed=at,trailing_hex=trailing.hex(),stage_counts=list(map(len,stages)),techniques=len(rows),selected=selected,stage=stages[5][120],not_selected_depth_stencil=rows[124]),indent=2)+'\n')
print(json.dumps(selected,indent=2))
