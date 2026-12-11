"""Join metadata/actual static lowering and recover blur config hashes from ELF.
This reports descriptor declarations/lowered paths, NOT owner attestation or GPU execution.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct
import re
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
from capstone.x86_const import X86_OP_MEM,X86_OP_IMM,X86_REG_R14
p=argparse.ArgumentParser();p.add_argument('--input',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--elf',type=Path,default=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf'));a=p.parse_args();a.out.mkdir(parents=True,exist_ok=True)
meta=json.loads((a.input/'fxdb-selected.json').read_text())
init=json.loads((a.input/'fxdb-init.json').read_text())
report=list(csv.DictReader((a.input/'lower-complete-report.tsv').open(),delimiter='\t'))
families={0:'VS',1:'PS',2:'GS',3:'HS',4:'DS',5:'CS'}
by={(r['archive_offset'],r['stage'],int(r['ordinal'])):r for r in report}
def save(n,h,rows):
 with (a.out/n).open('w',newline='',encoding='utf-8') as f:
  w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(h.split())
  for row in rows:
   fields=[x.rstrip() if isinstance(x,str) else x for x in row]
   if fields and fields[-1]=='':fields[-1]='-'
   w.writerow(fields)
links=[];routes=[]
sources=[('0x40000',e) for e in meta['selected']]+[('0xe980000',e) for e in init['selected']]
for member,effect in sources:
 for selector,t in enumerate(effect['techniques']):
  for recipe in t['recipes']:
   stages=recipe['stages'];compute=bool(stages and stages[0]['family']==5)
   flags=0
   for s in stages:flags|=s['metadata_flags']
   indices=stages[0]['compute_side_indices'] if compute else recipe['graphics_side_indices']
   reg=2 if flags>>62 else 0
   for table,idx in enumerate(indices):
    if idx==255:continue
    for key in effect['side_records'][idx]['keys']:
     path=f'USER[{reg}]+{(key["dword"]&0x3ff)*8:#x}'
     for s in stages:
      lower=by.get((member,families[s['family']],s['ordinal']),{})
      # Exact ResourcePath membership; still not instruction read/write liveness.
      reflection=lower.get('reflection','')
      reflected=set(re.findall(r'USER\[\d+\](?:\[0x[0-9a-f]+\])?\+0x[0-9a-f]+',reflection))
      routes.append([member,effect['effect'],selector,t['name'],recipe['relative'],families[s['family']],s['ordinal'],table,idx,key['table'],key['hash'],key['kind'],key['flags'],path,'path-in-reflection' if path in reflected else ('not-directly-reflected' if lower.get('lower')=='pass' else 'UNKNOWN-lowering-failed'),lower.get('lower','NOT_ANALYZED')])
    reg+=2
   for s in stages:
    lower=by.get((member,families[s['family']],s['ordinal']),{})
    links.append([member,effect['effect'],selector,t['name'],t['hash'],recipe['relative'],t['first']+recipe['relative'],families[s['family']],s['ordinal'],s['name'],lower.get('key',''),lower.get('lower','NOT_ANALYZED'),lower.get('spirv_val','NOT_ANALYZED'),lower.get('workgroup',''),lower.get('reflection','')])
save('stage-contracts.tsv','archive_offset effect selector technique technique_hash relative pass stage ordinal program stage_key lower spirv_val workgroup reflection',links)
save('semantic-routes.tsv','archive_offset effect selector technique relative stage ordinal table side_index kind semantic field_kind field_flags ResourcePath inventory_liveness lower',routes)
b=a.elf.read_bytes();phoff=struct.unpack_from('<Q',b,32)[0];psz,pnum=struct.unpack_from('<HH',b,54)
def data(v,n):
 for i in range(pnum):
  t,_,o,base,_,sz,_,_=struct.unpack_from('<IIQQQQQQ',b,phoff+i*psz)
  if t==1 and base<=v and v+n<=base+sz:return b[o+v-base:o+v-base+n]
 raise ValueError(hex(v))
blur=next(e for e in meta['selected'] if e['effect']=='BlurFilters'); techs={int(t['hash'],16):(i,t) for i,t in enumerate(blur['techniques'])}
md=Cs(CS_ARCH_X86,CS_MODE_64);md.detail=True
configs={}
for i in md.disasm(data(0x3944BD0,0x3945C6B-0x3944BD0),0x3944BD0):
 if i.mnemonic!='mov' or len(i.operands)!=2:continue
 dst,src=i.operands
 if dst.type!=X86_OP_MEM or dst.size!=4 or dst.mem.base!=X86_REG_R14 or src.type!=X86_OP_IMM:continue
 off=dst.mem.disp;h=src.imm&0xffffffff
 if 16<=off<=416 and (off-16)%8==0 and h in techs:
  idx=(off-16)//8;selector,t=techs[h]
  old=configs.get(idx)
  assert old is None or old[1]==h
  configs[idx]=(i.address,h,selector,t)
configrows=[]
for idx,(site,h,sel,t) in sorted(configs.items()):
 configrows.append([idx,f'{site:08X}',f'{16+8*idx:X}',f'{12+8*idx:X}',f'{h:08X}',sel,t['name'],','.join(f"{families[s['family']]}{s['ordinal']}" for s in t['recipes'][0]['stages'])])
save('blur-configs.tsv','config original_store hash_offset selector_offset technique_hash selector technique stages',configrows)
counts={'input_sha256':meta['input_sha256'],'init_input_sha256':init['input_sha256'],'effects_decoded':meta['effect_total'],'effects_selected':len(meta['selected']),'links':len(links),'semantic_routes':len(routes),'blur_configs':len(configrows),'lower_stages':len(report),'lower_pass':sum(r['lower']=='pass' for r in report),'spirv_val_pass':sum(r['spirv_val']=='pass' for r in report),'failed_stages':[{k:r[k] for k in ['archive_offset','effect','stage','ordinal','lower']} for r in report if r['lower']!='pass'],'not_analyzed_links':sum(r[11]=='NOT_ANALYZED' for r in links)}
(a.out/'metadata-receipt.json').write_text(json.dumps(counts,indent=2)+'\n')
save('lower-report.tsv',' '.join(report[0].keys()),[list(r.values()) for r in report])
print(json.dumps({k:v for k,v in counts.items() if k!='failed_stages'},indent=2))
