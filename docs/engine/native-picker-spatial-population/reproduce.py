"""Original-ELF static evidence only; never executes the title or mutates IDA.
Uses the pinned predecessor's full-FDE decoder. Document seals use Git blob bytes.
"""
from pathlib import Path
import argparse
import csv
import hashlib
import importlib.util
import json
import struct
import subprocess
from capstone.x86_const import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BASE = '01a11606c1bb402a50b86535ca4a7aa935dbae15'
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
PRIOR = 'docs/engine/native-picker-visibility-membership/'


def git_blob(revision, path):
    return subprocess.check_output(['git', 'show', revision+':'+path], cwd=REPO)


def analysis():
    path = REPO/PRIOR/'reproduce.py'
    assert path.read_bytes().replace(b'\r\n', b'\n') == git_blob(BASE, PRIOR+'reproduce.py')
    spec = importlib.util.spec_from_file_location('pinned_visibility_decoder', path)
    assert spec and spec.loader
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod.Analysis()


FUNCTIONS = '''06221690 06239980 08BEFEE0 08BF03B0 08BEE460 08BEC770
08BEDFC0 08BEC130 01FC9840 01FC9C90 01FCA9E0 01FCA020 012E17E0
08BD8550 067460E0 011D1020 00396F20 0039C170 0039C1A0 00333B10
02DA2A50 040F0FF0 00334610 00365AD0 061A5140 064CF3D0 064AA440'''.split()
SITES = '''06221711 0622172D 0623BF8C 0623BFDE 0623BFEC 08BEFEF5
08BF0181 08BF03FA 08BF041D 08BF0984 08BF09A4 08BF0D71 08BF0D84
08BEE59E 08BEE67E 08BEE705 08BEE78C 08BEE816 08BEE8F9 08BEE9CA 08BEE9DF
08BEC7D7 08BEC7DB 08BEC874 08BECE8D 08BEE07D 08BEE081 08BEE0E5
08BEE103 08BEE11A 08BEE131 08BEE144 08BEE157 08BEE16B
08BEC148 08BEC18F 08BEC1B7 08BEC240 08BEC24C 08BEC3C2
01FC99C0 01FC9DA0 01FCAB3B 01FCA460 01FCA493 01FCA5CE 01FCA69B 01FCA713
012E1831 012E1879 012E189F 012E18C1 012E18D4 08BD85B4 08BD8636 08BD8647
0674635E 06746380 06746398 067463B5 06746441 06746477 06746491 06746581
040F160F 040F1619 040F1632 040F1640 0039C192 0039C20D
02DA3C27 02DA3C59 02DA3C66 02DA3C6C 02DA3C7F 02DA3CB0 02DA3CC5 02DA3CC9 02DA4B2C
00333BB2 00333C56 00333B30 00333B45
00396F31 00396F43 00396F5E 00396F71 00396F77
0036956B 061A51A5 061A51AB 061A51CC 061A51D2 061A51ED 061A5291 061A5315 061A5318
064CF435 064CF438 064CF45B'''.split()
FALSE_GATES = '''all_selected_receivers_closed actual_spatial_population_set_closed
fresh_handle_population_final_vptr_closed related_pointer_final_vptr_closed
all_selected_getters_terminal_closed completed_ingress_reentrancy_closed
visibility_producer_set_closed selected_mask_pass_nonnull_active_invariant_closed
spatial_population_callback_completion_closed compaction_to_filler_exclusion_closed
picker_list_slot_bank_join_closed picker_camera_epoch_closed phase_lifecycle_quiescence_closed
deadlock_safe_capture_schedule_closed whole_world_source_lifetime_closed production_borrow_issuer_exists'''.split()


def collect(a):
    e = a.el
    assert hashlib.sha256(e.m).hexdigest() == SHA
    prior_blobs = {n: git_blob(BASE, PRIOR+n) for n in ['README.md', 'contracts.tsv', 'names.tsv', 'evidence.json', 'reproduce.py']}
    prior = json.loads(prior_blobs['evidence.json'])
    assert prior['escaped_batch_append_path_closed'] and prior['picker_slot_publication_structural_join_closed']
    assert not prior['all_selected_receivers_closed']
    for d in prior['documents']:
        raw = prior_blobs[Path(d['path']).name]
        assert hashlib.sha256(raw).hexdigest() == d['canonical_git_blob_sha256']
    expected = {
        0x622172D: 'qword ptr [rip + 0x852f7dc], rax',
        0x8BEE59E: 'byte ptr [r12 - 0x10], dl',
        0x8BEE9DF: 'qword ptr [rip + 0x5ac8bea], rbx',
        0x8BEE0E5: 'qword ptr [r9 + r10*8], rdi',
        0x8BEC1B7: 'word ptr [rdi + 0x4c], ax',
        0x1FCA69B: 'qword ptr [rax], rbx',
        0x1FCA713: 'qword ptr [rcx + rax*8], rbx',
        0x12E1831: 'word ptr [rdi + 0x4c], ax',
        0x12E18C1: 'qword ptr [rax + 0x10]',
        0x6746491: 'qword ptr [rdx + rax*8], r13',
        0x2DA3C7F: 'qword ptr [rax + 0x18], r15',
        0x2DA3CC5: 'qword ptr [rax + 0x20], r15',
        0x333BB2: 'qword ptr [rax + 0x18], rdx',
        0x333C56: 'qword ptr [rax + 0x20], rdx',
        0x36956B: 'byte ptr [rax + 0xc], 0xfe',
        0x61A51A5: 'byte ptr [rdx + 0xc], 1',
        0x61A51AB: 'qword ptr [rdx], 0',
        0x61A51CC: 'byte ptr [rdi + 0xc], 1',
        0x61A51D2: 'qword ptr [rdi], 0',
        0x64CF438: 'rdi, qword ptr [r13 + 0x28]',
    }
    for site, op in expected.items():
        assert a.exact(site).op_str == op, (hex(site), a.exact(site).op_str)
    assert a.exact(0x36956B).mnemonic == 'and'
    leaf_callers = a.callers(0x1FCA020)
    assert {r['site'] for r in leaf_callers} == {'00362DE4','01FC99C0','01FC9DA0','01FCAB3B','0226962C','06F36391','08BD8647','08BEC24C'}
    calls = {hex(t): a.callers(t) for t in [0x8BEDFC0,0x8BEC130,0x1FC9840,0x12E17E0,0x1FCA020,0x333B10]}
    refs = {f'{v:08X}': a.refs(v, v+8) for v in [0xE750F10,0xE6B75D0,0xABC5680,0xABC5688]}
    root_writes = [r for r in refs['0E6B75D0'] if (x:=a.exact(int(r['site'],16))).mnemonic == 'mov' and x.operands[0].type == X86_OP_MEM]
    assert {r['site'] for r in root_writes} == {'0677D654','08BCF8C1','08BEE521','08BEE9DF'}
    records, sources, missing = [], [], []
    functions = {int(s,16) for s in FUNCTIONS}
    sites = {int(s,16) for s in SITES}
    sites.update(int(r['site'],16) for r in root_writes)
    functions.update(a.containing(s) for s in sites)
    for va in sorted(functions):
        ins = a.decoded(va)
        raw = e.read(va,a.ends[va]-va)
        records.append(dict(va=f'{va:08X}',end=f'{a.ends[va]:08X}',bytes=raw.hex(),sha256=hashlib.sha256(raw).hexdigest(),
            full_decode=True,instructions=[e.fmt(x) for x in ins] if len(raw)<40000 else None,
            control_transfers=[dict(site=f'{x.address:08X}',bytes=bytes(x.bytes).hex(),mnemonic=x.mnemonic,operand=x.op_str,
                direct_target=f'{x.operands[0].imm:08X}' if x.operands and x.operands[0].type==X86_OP_IMM else None)
                for x in ins if x.mnemonic in ['call','jmp']]))
        name=f'{va:08X}'
        p=Path('D:/SkylineVice/target/pseudoc')/name[:2]/(name+'.c')
        if p.exists():
            b=p.read_bytes();sources.append(dict(path='target/pseudoc/'+name[:2]+'/'+name+'.c',sha256=hashlib.sha256(b).hexdigest()))
        else: missing.append('target/pseudoc/'+name[:2]+'/'+name+'.c')
    # Full raw RELA entries for actual selected cells, including negative absence.
    cells = [0xABC5680,0xABC5688,0xA3E9C40,0xA1C3030+0x238,0xA1C3030+0x240]
    relas={v:[] for v in cells};tables=[]
    for kind, at, sz in [('dynamic',7,8),('plt',23,2)]:
        va,size=e._tags.get(at,0),e._tags.get(sz,0)
        if not va or not size:continue
        tables.append(dict(kind=kind,va=f'{va:08X}',size=size,sha256=hashlib.sha256(e.read(va,size)).hexdigest()))
        for i in range(size//24):
            b=e.read(va+24*i,24);cell,info,addend=struct.unpack('<QQq',b)
            if cell in relas:relas[cell].append(dict(table=kind,index=i,bytes=b.hex(),offset=f'{cell:08X}',info=f'{info:016X}',addend=f'{addend & ((1<<64)-1):016X}'))
    documents=[]
    for n in ['README.md','contracts.tsv','names.tsv','reproduce.py']:
        p=HERE/n;raw=p.read_bytes();canonical=raw.replace(b'\r\n',b'\n');relative=p.relative_to(REPO).as_posix()
        oid=subprocess.check_output(['git','hash-object','--path='+relative,'--stdin'],input=raw,cwd=REPO).decode().strip()
        assert oid==hashlib.sha1(b'blob '+str(len(canonical)).encode()+b'\0'+canonical).hexdigest()
        documents.append(dict(path=relative,canonical_git_blob=oid,canonical_git_blob_sha256=hashlib.sha256(canonical).hexdigest()))
    counts={}
    for name,width in [('contracts.tsv',10),('names.tsv',4)]:
        rows=list(csv.reader((HERE/name).open(encoding='utf-8',newline=''),delimiter='\t'))
        assert all(len(r)==width for r in rows)
        assert len({r[0] for r in rows[1:]})==len(rows)-1
        counts[name]=len(rows)-1
    result=dict(kind='static-spatial-pointer-publication-and-related-link-writer-checkpoint',baseline=BASE,original_elf_sha256=SHA,
        runtime_observed=False,installed=False,canonical_names_applied=False,
        actual_entity_pointer_store_primitive_identified=True,related_attach_unlink_writer_paths_identified=True,
        conditional_quiescent_compaction_prefix_nonnull_active=True,
        qualification='Known concrete writer paths and conditional local-prefix proof only; not exhaustive population, completed publication, canonical final-vptr or live source ownership',
        **{g:False for g in FALSE_GATES},functions=records,spans=[a.span(s) for s in sorted(sites)],sources=sources,missing_sources=missing,
        direct_edges=calls,references=refs,root_direct_writes=root_writes,
        reference_scope='Exact RIP targets decoded from real original FDEs; computed aliases and all source-node writers not exhausted',
        rela_tables=tables,cells=[dict(cell=f'{v:08X}',raw=e.read(v,8).hex(),resolved=f'{e.q(v):08X}',rela=relas[v]) for v in cells],
        inherited_documents=[dict(revision=BASE,path=PRIOR+n,canonical_git_blob_sha256=hashlib.sha256(b).hexdigest()) for n,b in prior_blobs.items()],
        helper_documents=[dict(path=p,revision=BASE,canonical_git_blob_sha256=hashlib.sha256(git_blob(BASE,p)).hexdigest()) for p in ['tools/census/r52_u4/elf.py']],documents=documents,
        remaining_edges=[
            dict(id='M2',closed=False,edge='Concrete spatial writer inputs and independent fresh canonical handles -> completed final receiver vptr and every selected getter',
                 anchors='01FCA020 entity parameter;06746380 provider+28 ->067463B5 entity+38 ->06746491 pointervector;011D1020 input+8 vector;02DA3C6C sidecar+8&~F;01EB3210 second E799500 validation'),
            dict(id='M3',closed=False,edge='All payload callbacks and visibility append/postprocess completion ->061A5140 -> no intervening publisher/invalidation ->064CF3D0',
                 anchors='012E1831 count before012E18C1 invoke;08BD8647 actual leaf write;0036956B clearsactive;061A5318 cursortruncate;064CF438 dereference')])
    result['counts']=dict(functions=len(records),spans=len(sites),available_pseudoc=len(sources),missing_pseudoc=len(missing),
        leaf_direct_callers=len(leaf_callers),root_rip_references=len(refs['0E6B75D0']),root_direct_writes=len(root_writes),
        raw_rela_records=sum(map(len,relas.values())),contracts=counts['contracts.tsv'],aliases=counts['names.tsv'])
    (HERE/'evidence.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(result['counts'],indent=2))
    print('Original extraction passed. Actual membership, source completion/order and production gates remain false.')


def main():
    p=argparse.ArgumentParser();p.add_argument('--inspect',nargs='+');args=p.parse_args();a=analysis()
    if args.inspect:
        for s in args.inspect:print(json.dumps(a.span(int(s,16)),indent=2))
    else:collect(a)


if __name__=='__main__':main()
