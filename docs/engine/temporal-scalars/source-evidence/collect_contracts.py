"""Join committed real-emission receipts with scalar producer contracts; offline only."""
from pathlib import Path
import subprocess, hashlib, csv, io, json, re
from typing import Any

OUT=Path(__file__).parent
ROOT=OUT.parents[5]
SHADER='4de2ce6757dc806b6b8cafb3abfac487346a0d05'
CPU='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542'
STATIC='0764a16e872d95bb7cb6d1d15c0a48f5810a002a'
P='crates/skylinevice-arena-host/src/'
pins=[]
def blob(commit,path,dest=None):
 raw=subprocess.check_output(['git','-C',str(ROOT),'show',commit+':'+path])
 pins.append(dict(commit=commit,path=path,sha256=hashlib.sha256(raw).hexdigest()))
 if dest: (OUT/dest).write_bytes(raw)
 return raw

def main():
 raw=blob(SHADER,'crates/sv-shader/evidence/temporal/required.tsv')
 rows=list(csv.DictReader(io.StringIO(raw.decode()),delimiter='\t'))
 buffers=[r for r in rows if r['kind']=='StorageBuffer']
 assert len(buffers)==206
 with (OUT/'emitted-required-buffers.tsv').open('w',newline='',encoding='utf-8') as f:
  w=csv.DictWriter(f,fieldnames=rows[0].keys(),delimiter='\t');w.writeheader();w.writerows(buffers)
 # Preserve authoritative immutable owner sources, not another worker's mutable worktree.
 for path,dest in [
  ('sched/native_mainview/camera.rs','native-camera.source.rs.txt'),
  ('sched/native_mainview/job.rs','native-job.source.rs.txt'),
  ('startup_output.rs','native-camera-packer.source.rs.txt'),
 ]: blob(CPU,P+path,dest)
 original: list[dict[str, Any]] = []
 for n in [2640,2641,2642,2644,2645,2646]:
  text=blob(STATIC,P+f'post/native_post/temporal_access_evidence/gpu/cs{n}.isa.txt',f'cs{n}.isa.txt').decode()
  scalar_base={2640:80,2646:60,2641:0,2642:0,2644:106,2645:106}[n]
  local_path={2640:'USER[2][0x298]+0x0',2646:'USER[2][0x298]+0x0',2641:'USER[2][0x80]+0x0',2642:'USER[2][0x80]+0x0',2644:'USER[2][0xe0]+0x0',2645:'USER[2][0x60]+0x0'}[n]
  for line in text.splitlines():
   m=re.match(r'\s*\d+\s+([0-9a-f]+)\s+(s_(?:buffer_)?load_dword(?:x(\d+))?)\s+s\d+, s\[(\d+)\], off (0x[0-9a-f]+)',line)
   if not m:continue
   pc,op,count,base,offset=m.groups(); count=int(count or 1)*4; base=int(base); offset=int(offset,16); path=None
   if op.startswith('s_load') and base==scalar_base and not (n==2641 and int(pc,16)<0xdc): path=local_path
   if n in [2640,2646] and op.startswith('s_load') and base==106 and offset in [0x160,0x1a0]:path='USER[2][0x290]+0x0'
   if op.startswith('s_buffer'):
    if n==2640:path={12:'USER[2]+0x0',64:'USER[0]+0x40',76:'USER[0]+0x70'}.get(base)
    if n==2646:path={4:'USER[2]+0x0',56:'USER[0]+0x40',20:'USER[0]+0x70'}.get(base)
    if n==2641:path='USER[0]+0x60'
    if n==2645:path='USER[0]+0x40'
   if path:original.append(dict(ordinal=n,path=path,pc=pc,opcode=op,byte_start=offset,byte_end=offset+count))
 with (OUT/'original-buffer-reads.tsv').open('w',newline='',encoding='utf-8') as f:
  w=csv.DictWriter(f,fieldnames=original[0].keys(),delimiter='\t');w.writeheader();w.writerows(original)
 for key in sorted({(x['ordinal'],x['path']) for x in original}):
  spans=sorted((x['byte_start'],x['byte_end']) for x in original if (x['ordinal'],x['path'])==key)
  merged=[]
  for a,b in spans:
   if merged and a<=merged[-1][1]:merged[-1][1]=max(b,merged[-1][1])
   else:merged.append([a,b])
  print(key,';'.join(f'[{a:#x},{b:#x})' for a,b in merged))
 unique: dict[tuple[str, str], dict[str, Any]] = {}
 for r in buffers:
  k=(r['ordinal'],r['source'])
  if k not in unique: unique[k]=dict(ordinal=r['ordinal'],source=r['source'],variants=0,bindings=set(),buffer_reads=set())
  v=unique[k];v['variants']+=1;v['bindings'].add(r['binding']);v['buffer_reads'].add(r['buffer_reads'])
 for v in unique.values():
  v['bindings']=sorted(v['bindings'],key=int);v['buffer_reads']=sorted(v['buffer_reads'],key=int)
 assert len(unique)==16
 blob(STATIC,P+'post/native_post/temporal_access_evidence/gpu/fingerprints.json','original-shader-fingerprints.json')
 (OUT/'receipt.json').write_text(json.dumps(dict(authority='canonical git blob bytes',cpu_baseline=CPU,original_isa=STATIC,actual_emission=SHADER,emitted_variants=len({(r['ordinal'],r['bits']) for r in rows}),required_buffers=len(buffers),unique_stage_buffer_paths=len(unique),summary=list(unique.values()),pins=pins,tests_builds_gpu_title_executed=False),indent=2)+'\n')
 print(json.dumps(dict(buffer_rows=len(buffers),unique_paths=len(unique),source_pins=len(pins),summary=list(unique.values())),indent=2))

if __name__=='__main__':main()
