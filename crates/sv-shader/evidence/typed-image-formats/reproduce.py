"""CPU-only typed-image receipt; no tests, interpreter, device, window or title execution.
Baseline must be produced from checkpoint 1add05e6 with default lower_all options.
Raw local SGAs and SPIR-V are never committed. Output JSON/TSV are safe metadata.
"""
import argparse, collections, csv, hashlib, json, os, struct, subprocess
from pathlib import Path
from typing import Any
ROOT = Path(__file__).resolve().parents[4]
p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--manifest', required=True, type=Path)
p.add_argument('--before-report', required=True, type=Path)
p.add_argument('--before-spv', required=True, type=Path)
p.add_argument('--build-dir', required=True, type=Path)
p.add_argument('--out', required=True, type=Path)
p.add_argument('--spirv-val', required=True, type=Path)
a = p.parse_args()
for name in vars(a): setattr(a, name, getattr(a, name).resolve())
for d in [a.build_dir, a.out]:
    if not d.is_relative_to(ROOT / 'target'): p.error('private worktree target paths required')
a.out.mkdir(parents=True, exist_ok=True)
env = {k:v for k,v in os.environ.items() if not k.startswith(('SV_', 'WAVE_', 'EXEC_'))}
env.update(CARGO_TARGET_DIR=str(a.build_dir), CARGO_INCREMENTAL='0')
commands = []
def run(cmd, label):
    r = subprocess.run([str(x) for x in cmd], cwd=ROOT, env=env, capture_output=True, text=True)
    (a.out / (label+'.log')).write_text(r.stdout+r.stderr, encoding='utf-8')
    commands.append(dict(label=label, command=[str(x) for x in cmd], exit=r.returncode))
    if r.returncode: raise RuntimeError(f'{label} failed; see private log')
    return r.stdout

def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def table(p): return list(csv.DictReader(p.open(encoding='utf-8'), delimiter='\t'))
def emit(p, rows):
    with p.open('w',newline='',encoding='utf-8') as f:
        w=csv.DictWriter(f, fieldnames=list(rows[0]), delimiter='\t', lineterminator='\n'); w.writeheader(); w.writerows(rows)
def instructions(path):
    d=path.read_bytes(); w=struct.unpack('<'+'I'*(len(d)//4),d); i=5; out=[]
    while i<len(w):
        n=w[i]>>16; assert n>0 and i+n<=len(w)
        out.append((w[i]&65535, list(w[i+1:i+n]))); i+=n
    return out

def module(path) -> dict[str, Any]:
    ins=instructions(path); counts=collections.Counter(op for op,v in ins)
    return dict(sha256=sha(path), bytes=path.stat().st_size,
        op_counts={str(op):counts[op] for op in [25,95,96,98,99,104,167,176,247,250,12]},
        image_types=[v for op,v in ins if op==25])

run(['cargo','check','-p','sv-shader','--all-targets'], 'check-default-test-compilation')
run(['cargo','check','-p','sv-shader','--features','fxdb','--all-targets'], 'check-fxdb-test-compilation')
run(['cargo','build','-p','sv-shader','--features','fxdb','--bin','lower_all','--example','typed_image_probe'], 'build-transformers')
exe=a.build_dir/'debug'; report=a.out/'default-after.tsv'; spv=a.out/'default-after'
assert not spv.exists(), 'fresh output required'
run([exe/'lower_all.exe','--manifest',a.manifest,'--out',spv,'--report',report,
    '--jobs','3','--spirv-val',a.spirv_val,'--target-env','vulkan1.3'], 'default-lower')
before=table(a.before_report); after=table(report)
key=lambda r:(r['archive_offset'],r['key'],r['stage'],r['ordinal'])
b={key(r):r for r in before}; c={key(r):r for r in after}
assert len(b)==len(before) and len(c)==len(after) and b.keys()==c.keys()
statuses=[]
for k in sorted(b):
    x,y=b[k],c[k]
    for col in ['lower','spv_check','spirv_val']: assert x[col]==y[col], (k,col,x[col],y[col])
    statuses.append(dict(archive_offset=k[0],key=k[1],stage=k[2],ordinal=k[3],
        before_lower=x['lower'],after_lower=y['lower'],before_spirv_val=x['spirv_val'],after_spirv_val=y['spirv_val']))
emit(a.out/'default-per-key.tsv',statuses)
bf={x.name:sha(x) for x in a.before_spv.glob('*.spv')}
af={x.name:sha(x) for x in (spv/'spv').glob('*.spv')}
assert bf==af, 'default module bytes changed'

contracts=[('cs935-r32f','db0928cbb39a1194',['USER[2]+0x20','R32Float','float']),
    ('cs2641-typed','45ddedddccb53749',['USER[2]+0x40','R16Uint','uint','USER[2]+0x60','R8Uint','uint']),
    ('cs2642-typed','89ea2e65da829983',['USER[2]+0x0','sampled','uint','USER[2]+0x20','sampled','uint'])]
optin: dict[str, Any] = {}
for label,k,opts in contracts:
    dest=a.out/(label+'.spv')
    log=run([exe/'examples/typed_image_probe.exe',a.manifest,k,dest,*opts],label)
    run([a.spirv_val,'--target-env','vulkan1.3',dest],label+'-spirv-val')
    optin[label]=dict(key=k,contracts=opts,module=module(dest),spirv_val='pass',
        descriptors=[l for l in log.splitlines() if l.startswith('descriptor\t')],
        original_image_instructions=[l for l in log.splitlines() if l.startswith('original\t')])
base=a.before_spv/'40000-CS-935-db0928cbb39a1194.spv'
base_mod=module(base); new=optin['cs935-r32f']['module']
assert base_mod['sha256']=='b5b47994eb1a47132d16cc39911f20fa38f44752fd413acac51c24a8c4207026'
assert base_mod['op_counts']['98']==1 and new['op_counts']['98']==0
assert new['op_counts']['99']==1 and new['op_counts']['96']==1
for op in [104,167,176,247,250,12]: assert base_mod['op_counts'][str(op)]==new['op_counts'][str(op)]
assert any(v[-1]==3 and v[2:7]==[1,0,0,0,2] for v in new['image_types'])
assert optin['cs2641-typed']['module']['op_counts']['98']==0
assert optin['cs2641-typed']['module']['op_counts']['99']==2
# Exact source identities, not ordinal-only evidence.
manifest=table(a.manifest); identities=[]
for label,k,opts in contracts:
    row=next(x for x in manifest if x['key']==k); blob=(a.manifest.parent/row['blob']).read_bytes()
    hl,cl=struct.unpack_from('<II',blob,8)
    identities.append(dict(key=k,ordinal=row['ordinal'],archive_offset=row['archive_offset'],
        sga_sha256=hashlib.sha256(blob).hexdigest(),header_sha256=hashlib.sha256(blob[16:16+hl]).hexdigest(),
        code_sha256=hashlib.sha256(blob[16+hl:16+hl+cl]).hexdigest(),code_bytes=cl))
receipt=dict(baseline_checkpoint='1add05e67745fab3d7fce232fd291bfa557e05bb',
    scope='CPU-only production transformer + external static SPIR-V validation; no execution equivalence or resource initialization witness',
    default=dict(keys=len(b),passes=sum(r['lower']=='pass' and r['spirv_val']=='pass' for r in after),
        pass_to_fail=0,status_changes=0,byte_identical_modules=len(bf),all_emitted_modules_byte_identical=True),
    opt_in=optin,cs935_baseline=base_mod,source_identities=identities,
    tests_authored_not_executed=True,interpreter_gpu_window_title_executed=False,
    validator_sha256=sha(a.spirv_val),manifest_sha256=sha(a.manifest),commands=commands)
(a.out/'receipt.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8')
print(json.dumps(dict(default=receipt['default'],opt_in={k:v['module'] for k,v in optin.items()}),indent=2))
