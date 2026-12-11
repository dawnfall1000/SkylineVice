"""Offline evidence consistency checks, not a runtime/renderer test suite."""
from pathlib import Path
import csv, io, json, hashlib, subprocess, re

D=Path(__file__).parent
ROOT=D.parents[5]
def rows(name):
 return list(csv.DictReader(io.StringIO((D/name).read_text()),delimiter='\t'))
def intervals(text):
 return [(int(a,0),int(b,0)) for a,b in re.findall(r'\[([^,]+),([^\)]+)\)',text)]
def byte_set(spans):
 return {i for a,b in spans for i in range(a,b)}

def main():
 required=rows('emitted-required-buffers.tsv'); joins=rows('buffer-joins.tsv'); original=rows('original-buffer-reads.tsv')
 assert len(required)==206 and len(joins)==16
 k=lambda x:(int(x['ordinal']),x.get('path',x.get('source','')).lower())
 assert {k(x) for x in required}=={k(x) for x in joins}=={k(x) for x in original}
 for j in joins:
  rr=[x for x in required if k(x)==k(j)]
  assert len(rr)==int(j['actual_variants'])
  assert byte_set(intervals(j['read_bytes_half_open']))==byte_set([(int(x['byte_start']),int(x['byte_end'])) for x in original if k(x)==k(j)]),j
  assert j['path'].startswith('USER['+j['user_sgpr']+']')
  if j['user_sgpr']=='0':assert j['semantic'] in ['DAAF2AC8','38166770','6E8725E4']
 receipt=json.loads((D/'receipt.json').read_text());assert receipt['emitted_variants']==44
 for pin in receipt['pins']:
  raw=subprocess.check_output(['git','-C',str(ROOT),'show',pin['commit']+':'+pin['path']])
  assert hashlib.sha256(raw).hexdigest()==pin['sha256']
 spans=json.loads((D/'elf-spans.json').read_text());assert len(spans['ranges'])==8
 with open(spans['elf'],'rb') as f:
  assert hashlib.file_digest(f,'sha256').hexdigest()==spans['sha256']
  for s in spans['ranges']:
   a,b=int(s['start'],16),int(s['end'],16);f.seek(s['file_offset']);raw=f.read(b-a)
   encoded=b''.join(bytes.fromhex(line.split()[1]) for line in (D/(s['name']+'.asm')).read_text().splitlines())
   assert encoded==raw and hashlib.sha256(raw).hexdigest()==s['sha256']
 assert len(rows('names-queue.tsv'))==4
 print(json.dumps(dict(status='pass',emitted_buffer_rows=len(required),stage_paths=len(joins),original_scalar_loads=len(original),actual_variants=receipt['emitted_variants'],canonical_source_pins=len(receipt['pins']),whole_original_elf_spans=len(spans['ranges']),names_queued=4,runtime_tests_builds_gpu_title=False),indent=2))

if __name__=='__main__':main()
