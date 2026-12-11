"""Content-scan immutable candidate list; no target execution or archive unpack."""
import pathlib,subprocess,json,mmap,hashlib,concurrent.futures,argparse
HERE=pathlib.Path(__file__).resolve().parent
ROOT=HERE.parents[3]
REF='ecff1b54:crates/sv-shader/evidence/ps27-local-toolchain/inventory.json'
def scan(row):
 p=pathlib.Path(row['path']); out={'path':str(p),'bytes':None,'hits':{}}
 try:
  out['bytes']=p.stat().st_size
  if not out['bytes']:return out
  with p.open('rb') as f,mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as d:
   for name,tag in [('sl00',b'sl00'),('barefoot',b'barefoot'),('wide_sl00','sl00'.encode('utf-16le')),('wide_barefoot','barefoot'.encode('utf-16le'))]:
    n=0; pos=0; first=[]
    while (pos:=d.find(tag,pos))!=-1:
     n+=1
     if len(first)<64:first.append(hex(pos))
     pos+=1
    if n:out['hits'][name]={'count':n,'first_offsets':first}
   if out['hits']:out['sha256']=hashlib.sha256(d).hexdigest()
 except Exception as e:out['error']=str(e)
 return out
if __name__=='__main__':
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--fresh',action='store_true');args=ap.parse_args()
 raw=subprocess.check_output(['git','show',REF],cwd=ROOT);inv=json.loads(raw)
 checkpoint=HERE/'content-checkpoint.jsonl'
 previous=[json.loads(line) for line in checkpoint.read_text().splitlines()] if checkpoint.exists() and not args.fresh else []
 done={r['path']:r for r in previous}
 pending=[r for r in inv['artifacts'] if str(pathlib.Path(r['path'])) not in done]
 with checkpoint.open('w' if args.fresh else 'a') as log, concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
  for row in ex.map(scan,pending):
   log.write(json.dumps(row,sort_keys=True)+'\n');log.flush();done[row['path']]=row
   if row['hits']:print(json.dumps(row),flush=True)
 rows=[done[str(pathlib.Path(r['path']))] for r in inv['artifacts']]
 result={'scope':'all 1976 immutable extension-inventory candidates, entire stored contents; no archive expansion, no name filter, no size skip; ASCII/UTF16LE exact markers only, not all possible numeric predicates','inventory_git_blob_sha256':hashlib.sha256(raw).hexdigest(),'scanned':len(rows),'total_bytes':sum(r['bytes'] or 0 for r in rows),'errors':[r for r in rows if 'error'in r],'positives':[r for r in rows if r['hits']]}
 (HERE/'content-receipt.json').write_bytes((json.dumps(result,indent=2,sort_keys=True)+'\n').encode())
 print(json.dumps({k:v for k,v in result.items() if k!='positives'},indent=2))
