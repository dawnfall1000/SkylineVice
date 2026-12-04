"""Supplemental lower_all manifest for effects the r43 inventory omitted (r53-g3).

  py -3.12 -B tools/shader/supplement_manifest.py <shaders.rpf> <out dir> [effect,effect]

Writes one sgaProg blob per stage (original shader bytes: keep under ignored target/) and manifest.tsv
in extract_inventory format, all passes of the named effects. Default effects: ShallowWaterSim, WaterSimMgr.
"""
import csv,mmap,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE)); sys.path.insert(0,str(HERE.parent/'census'))
from extract_inventory import stage_tables, ARCHIVE_OFFSETS
from r30_w4_programs import parse
out=Path(sys.argv[2] if len(sys.argv)>2 else 'target/shader-cache/supplement/in'); out.mkdir(parents=True,exist_ok=True)
f=open(sys.argv[1] if len(sys.argv)>1 else 'G:/GTAVIPS5/shaders.rpf','rb'); data=mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ)
EFFECTS=sys.argv[3].lower().split(',') if len(sys.argv)>3 else ['shallowwatersim','watersimmgr']
wanted={e:None for e in EFFECTS}
banks={off:stage_tables(data,off) for off in ARCHIVE_OFFSETS}
rows_all=[]; vert={}
for off in banks:
    names=[]
    rows=parse(data,off,wanted,effect_names=names)
    print(hex(off),len(rows),[n for n in names if 'hallow' in n[0] or 'WaterSim' in n[0]])
    for r in rows:
        rows_all.append((off,r))
        if r[6]==0: vert[(off,r[1],r[5])]=r[7]
print(len(rows_all),'pass-stage links')

import csv
banks_cache=banks
found={}
def extract(off,family,ordinal):
    ident=(off,family,ordinal)
    if ident not in found:
        _,key,start,end=banks[off][family][ordinal]
        name=f'{off:x}-{family}-{ordinal}-{key:016x}.sga'
        (out/name).write_bytes(data[start:end]); found[ident]=name
    return found[ident]
wanted_rows={}
for off,r in rows_all:
    effect,eord,tech,sel,var,pas,fam,ordn,prog,key,hf,cf,clen,local=r
    ident=(off,fam,ordn)
    if ident in wanted_rows: continue
    vo=vert.get((off,eord,pas)) if fam==1 else None
    vb=extract(off,0,vo) if vo is not None else ''
    wanted_rows[ident]=(key,fam,ordn,prog,effect,clen,cf,hex(off),extract(*ident),vo if vo is not None else '',vb)
with open(out/'manifest.tsv','w',encoding='utf-8',newline='') as f:
    w=csv.writer(f,delimiter='\t',lineterminator='\n')
    w.writerow(['key','family','ordinal','program','effect','code_len','code_fnv','archive_offset','blob','vertex_ordinal','vertex_blob'])
    w.writerows(wanted_rows.values())
print('manifest rows',len(wanted_rows))
