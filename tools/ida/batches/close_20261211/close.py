"""One-shot closeout. Run with py -3.12 -I, one phase at a time."""
import sys, subprocess, json, shutil, struct, re
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
from publish_canonical import ROOT,D,DB,BACKUP,PIN,IDA,sha,writer_check
here=Path(__file__).resolve().parent
D.mkdir(exist_ok=True)
def git(*args): return subprocess.check_output(['git',*args],cwd=ROOT).decode('utf8').strip()
def manifest():
    elf=DB.with_name('eboot.elf'); digest=sha(elf)
    assert digest=='8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
    data=elf.read_bytes(); ph=struct.unpack_from('<Q',data,32)[0]; step,num=struct.unpack_from('<HH',data,54)
    seg=[struct.unpack_from('<IIQQQQQQ',data,ph+i*step) for i in range(num)]
    rows={}; sources={}; excluded=[]; seen={}
    for r in json.loads((D.parent/'metadata-reconciliation-t_772cce38/manifest.json').read_text(encoding='utf8'))['rows']:
        for q in r['requests']: seen[r['va'],q['name'],q['comment']]=True
    for path in git('diff','--diff-filter=AM','--name-only','c9d8c90f','HEAD','--','docs','crates').splitlines():
        if not re.search(r'(names|queue).*\.tsv$',path,re.I): continue
        blob=git('rev-parse','HEAD:'+path); key=blob[:12];sources.setdefault(key,[]).append(path)
        for i,line in enumerate(git('show','HEAD:'+path).splitlines(),1):
            if not line.strip() or line.startswith(('va\t','#')):continue
            v,n,k,c=line.split('\t',3); va=int(v,16); v=f'{va:08X}'
            if not va or (v,n,c) in seen:
                excluded.append([key,i,v,'layout' if not va else 'prior']);continue
            _,flags,off,start,_,fs,ms,_=next(s for s in seg if s[0]==1 and s[3]<=va<s[3]+s[6]); delta=va-start
            size=min(16,fs-delta if delta<fs else ms-delta); pos=off+delta if delta<fs else None
            r=rows.setdefault(v,dict(va=v,flags=flags,kind='file' if pos is not None else 'zero',size=size,offset=pos,stock=data[pos:pos+size].hex() if pos is not None else '',requests=[]))
            q=next((x for x in r['requests'] if x['name']==n and x['comment']==c),None)
            if not q:q=dict(name=n,comment=c,kinds=[k],sources=[]);r['requests'].append(q)
            q['sources'].append(key+':'+str(i))
    print(len(sources),len(rows),len(excluded),flush=True)
    (D/'manifest.json').write_text(json.dumps(dict(sha256=digest,source=git('rev-parse','HEAD'),sources=sources,excluded=excluded,rows=[rows[v] for v in sorted(rows)]),indent=2),encoding='utf8')
def run(db,script,*args):
    log=D/((args[0] if script=='batch' else script)+'.log'); cmd=' '.join([str((here/(script+'.py')).as_posix()),*(str(x).replace('\\','/') for x in args)])
    subprocess.run([str(IDA),'-A','-L'+log.as_posix(),'-S'+cmd,db.as_posix()],check=True)
def py(name,*args):subprocess.run([sys.executable,'-I','-c',f'import sys,runpy;sys.path.insert(0,{str(here)!r});runpy.run_path({str(here/(name+".py"))!r},run_name="__main__")',*args],check=True)
if __name__=='__main__':
    phase=sys.argv[1]
    if phase=='trial':
        manifest();writer_check('pre');assert sha(DB)==PIN
        if not BACKUP.exists():shutil.copyfile(DB,BACKUP)
        assert sha(BACKUP)==PIN
        trial=D/'trial.i64';assert not list(D.glob('trial.id?'))
        shutil.copyfile(BACKUP,trial);assert sha(trial)==PIN
        for m in ['trial','verify-trial']:run(trial,'batch',m)
        print('pseudo scope',len(json.loads((D/'trial-pseudoc.json').read_text())))
    if phase=='apply':py('publish_canonical')
    if phase=='export':
        copy=D/'export.i64';shutil.copyfile(DB,copy);assert sha(copy)==sha(DB)
        run(copy,'export_with_undefined',D/'export-staged',D/'apply-result.json');run(copy,'audit_prototypes',D/'prototype-audit.json');py('publish_export')
    if phase=='pool':py('refresh_pool')
    if phase=='pseudo':py('refresh_pseudoc','4')
