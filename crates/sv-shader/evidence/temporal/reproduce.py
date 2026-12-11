"""CPU-only selected-source lowering and static module receipts; never runs shader/tests.
Usage: py -3.12 .../reproduce.py --source-dir ABS --validator ABS --target-dir ABS --out ABS
All compiled artifacts, SGA inputs and SPIR-V remain local under --out/--target-dir.
Only copy the text/JSON/TSV receipts to the evidence directory.
"""
from __future__ import annotations
import argparse, collections, csv, hashlib, json, os, pathlib, struct, subprocess

ROOT = pathlib.Path(__file__).resolve().parents[4]
FINGERPRINTS = ROOT / 'crates/skylinevice-arena-host/src/post/native_post/temporal_access_evidence/gpu/fingerprints.json'

def sha(data): return hashlib.sha256(data).hexdigest()
def rows(path):
    with path.open(newline='',encoding='utf-8') as f: return list(csv.DictReader(f,delimiter='\t'))
def run(cmd, env, log):
    result = subprocess.run([str(x) for x in cmd],cwd=ROOT,env=env,text=True,capture_output=True)
    log.write_text(result.stdout+result.stderr,encoding='utf-8')
    if result.returncode: raise RuntimeError(f'{cmd} exit {result.returncode}: {result.stdout}{result.stderr}')
    return result

def inspect_spirv(path):
    data=path.read_bytes(); w=struct.unpack('<%dI'%(len(data)//4),data)
    assert w[0]==0x07230203
    ins=[]; at=5
    while at<len(w):
        n=w[at]>>16; assert n and at+n<=len(w)
        ins.append((at,w[at]&65535,w[at+1:at+n])); at+=n
    types={a[0]:(op,a) for _,op,a in ins if 21<=op<=32 and a}
    sets={a[0]:a[2] for _,op,a in ins if op==71 and len(a)>=3 and a[1]==34}
    bindings={a[0]:a[2] for _,op,a in ins if op==71 and len(a)>=3 and a[1]==33}
    root={i:(sets[i],b) for i,b in bindings.items()}
    variables={a[1]:a[0] for _,op,a in ins if op==59}
    pointer_types={a[1]:a[0] for _,op,a in ins if op in (55,59,65,66,83) and len(a)>=2}
    atomic_classes=[]
    for _,op,a in ins:
        assert op!=60, 'unexpected final image-texel pointer'
        if 227<=op<=242:
            pointer=a[0] if op==228 else a[2]
            ty=types[pointer_types[pointer]]
            assert ty[0]==32 and ty[1][1]==4, 'only internal Workgroup wave-helper atomics expected'
            atomic_classes.append(ty[1][1])
    image_types={}
    for i,b in root.items():
        op,a=types[variables[i]]; assert op==32
        ty=a[2]; op,a=types[ty]
        if op==27: op,a=types[a[1]]
        if op==25:
            num,nt=types[a[1]]
            comp='Float' if num==22 else ('Uint' if nt[2]==0 else 'Sint')
            image_types[b]={'comp':comp,'format':a[7],'sampled':a[6],'dim':a[2],'arrayed':a[4],'ms':a[5]}
    provenance=dict(root); counts=collections.defaultdict(collections.Counter); accesses=[]
    for offset,op,a in ins:
        use=a[2] if op==61 and len(a)>=3 else a[0] if op in (62,99) else a[2] if 87<=op<=107 and len(a)>=3 else None
        if 87<=op<=107: assert use in provenance, (path,offset,op)
        if use in provenance:
            b=provenance[use]
            counts[b][op]+=1; accesses.append((offset,op,*b))
        if op in (61,65,66,83,86,100) and len(a)>=3 and a[2] in provenance: provenance[a[1]]=provenance[a[2]]
    return {'sha256':sha(data),'bytes':len(data),'image_types':image_types,'declarations':set(root.values()),'counts':counts,'accesses':accesses,'op_counts':collections.Counter(op for _,op,_ in ins),'atomic_pointer_storage_classes':atomic_classes}

def main():
    p=argparse.ArgumentParser();p.add_argument('--source-dir',type=pathlib.Path,required=True);p.add_argument('--validator',type=pathlib.Path,required=True);p.add_argument('--target-dir',type=pathlib.Path,required=True);p.add_argument('--out',type=pathlib.Path,required=True)
    a=p.parse_args()
    assert all(x.is_absolute() for x in [a.source_dir,a.validator,a.target_dir,a.out]),'native Windows absolute paths required'
    a.out.mkdir(parents=True,exist_ok=True)
    source_receipts=[]
    for s in json.loads(FINGERPRINTS.read_text())['stages']:
        path=a.source_dir/pathlib.Path(s['wrapper']).name
        assert sha(path.read_bytes())==s['wrapper_sha256'],f'wrong original SGA {path}'
        source_receipts.append({k:s[k] for k in ['ordinal','key','wrapper_sha256','code_sha256','code_bytes','wave32','dispatch_modifier']})
    env=dict(os.environ,CARGO_TARGET_DIR=str(a.target_dir),CARGO_INCREMENTAL='0')
    for features,suffix in [([], 'default'),(['--features','fxdb'],'fxdb')]:
        run(['cargo','check','-p','sv-shader','--all-targets',*features],env,a.out/f'check-{suffix}.log')
    run(['cargo','build','-p','sv-shader','--features','fxdb','--example','temporal_probe'],env,a.out/'build.log')
    run([a.target_dir/'debug/examples/temporal_probe.exe',a.source_dir,a.out],env,a.out/'lower.log')
    variants=rows(a.out/'variants.tsv'); required=rows(a.out/'required.tsv'); relocations=rows(a.out/'relocation.tsv'); accesses=rows(a.out/'accesses.tsv'); remaps=rows(a.out/'remap.tsv')
    assert collections.Counter(r['ordinal'] for r in variants)=={'2640':20,'2646':20,'2641':1,'2642':1,'2644':1,'2645':1}
    assert len({(r['ordinal'],r['bits']) for r in variants})==44
    receipts=[]
    for r in variants:
        ordinal,bits=int(r['ordinal']),int(r['bits']); key=(r['ordinal'],r['bits'])
        group=[b for b in required if (b['ordinal'],b['bits'])==key]
        rg=[b for b in relocations if (b['ordinal'],b['bits'])==key]
        file=a.out/f'cs{ordinal}-{bits:02x}.spv'
        info=inspect_spirv(file)
        result=run([a.validator,'--target-env','vulkan1.3',file],env,a.out/f'{file.stem}-val.log')
        assert info['sha256']==r['module_sha']
        assert info['declarations']=={(int(b['set']),int(b['binding'])) for b in group}
        want=[(int(x['word']),int(x['opcode']),int(x['set']),int(x['binding'])) for x in accesses if (x['ordinal'],x['bits'])==key]
        assert info['accesses']==want, 'independent final instruction/access manifest mismatch'
        local_remap=[b for b in remaps if (b['ordinal'],b['bits'])==key]
        assert len(local_remap)==len(group)
        assert {(b['source'],b['native_set'],b['native_binding']) for b in local_remap}=={(b['source'],b['set'],b['binding']) for b in group}
        sources={b['source']:b for b in group}
        for b in group:
            pair=(int(b['set']),int(b['binding'])); counts=info['counts'][pair]
            if 'Image' in b['kind']:
                ty=info['image_types'][pair]
                assert f"comp: {ty['comp']}" in b['kind']
                assert ty['format']==int(b['emitted_image_format'])
                assert ty['dim']==1 and ty['arrayed']==0 and ty['ms']==0
                assert int(b['queries'])==sum(counts[x] for x in range(101,108))
                assert int(b['reads'])==sum(counts[x] for x in range(87,99))
                assert int(b['writes'])==counts[99]
                assert int(b['loads'])==counts[61]
                if 'StorageImage' in b['kind']: assert int(b['reads'])==0 and counts[99]==1
        original_pcs=[int(x['original_pc'],16) for x in rg]
        native_pcs=[int(x['native_pc'],16) for x in rg]
        assert original_pcs==sorted(set(original_pcs)) and native_pcs==sorted(set(native_pcs))
        for x in rg:
            if x['native_target']!='None': assert int(x['native_target'][5:-1],16) in native_pcs
            if not (x['mnemonic'].startswith('s_cbranch') or x['mnemonic']=='s_branch' or x['black_x']=='true'): assert x['unchanged_bytes']=='true'
        if ordinal in (2640,2646):
            integer,optional,entity,current,black=bool(bits&1),bool(bits&2),bool(bits&4),not bool(bits&8),bool(bits&16)
            present=lambda offset: f'USER[2]+{offset:#x}' in sources
            assert present(0x230)==optional and present(0x50)==optional
            assert present(0x250)==integer and present(0x210)!=integer
            assert present(0x10)==entity
            assert present(0x30)==(entity and not black) and present(0xf0)==(entity and not black)
            assert present(0x170)==(entity and current) and present(0xb0)==(entity and current)
            assert present(0x1d0) and present(0x1f0)
            assert int(r['storage'])==4+optional and r['wave32']=='true' and r['workgroup']=='Some([8, 8, 1])'
            assert 'comp: Uint' in sources['USER[0]+0xc0']['kind']
            assert 'comp: Float' in sources['USER[2]+0x1b0']['kind'] and 'comp: Float' in sources['USER[2]+0x150']['kind']
            if entity: assert 'comp: Uint' in sources['USER[2]+0x10']['kind']
            if entity and not black:
                for offset in (0x30,0xf0): assert 'comp: Uint' in sources[f'USER[2]+{offset:#x}']['kind']
            assert sum(x['black_x']=='true' for x in rg)==2*(entity and black)
        else:
            assert r['wave32']=='false'
            assert r['workgroup']==('Some([16, 16, 1])' if ordinal in (2641,2642) else 'Some([8, 8, 1])')
        receipts.append({'ordinal':ordinal,'bits':bits,'sha256':info['sha256'],'bytes':info['bytes'],'spirv_val_exit':result.returncode,'storage':int(r['storage']),'descriptors':len(group),'retained_instructions':len(rg),'retained_branches':sum(x['original_target']!='None' for x in rg),'black_x_substitutions':sum(x['black_x']=='true' for x in rg),'unselected_instructions_byte_identical':True,'image_types':{f'{k[0]}:{k[1]}':v for k,v in info['image_types'].items()},'op_counts':dict(sorted(info['op_counts'].items())),'atomic_pointer_storage_classes':info['atomic_pointer_storage_classes']})
    receipt={'scope':'CPU source-specialization/lowering/static module validation only; NO tests/interpreter/GPU/window/title execution','source_catalogue_not_live_1_002':True,'sources':source_receipts,'modules':receipts,'variant_count':44,'tests_executed':False,'check_default_all_targets':0,'check_fxdb_all_targets':0,'build':0,'private_absolute_cargo_target':str(a.target_dir),'validator':str(a.validator),'validator_sha256':sha(a.validator.read_bytes()),'required_rows':len(required),'access_rows':len(accesses),'relocation_rows':len(relocations),'remap_rows':len(remaps)}
    (a.out/'receipt.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({k:v for k,v in receipt.items() if k not in ('sources','modules')},indent=2))

if __name__=='__main__': main()
