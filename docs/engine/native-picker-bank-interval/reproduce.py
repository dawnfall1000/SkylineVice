"""Static original-ELF checkpoint; no execution, patching or IDA writes.
Use canonical Git blobs for document seals, raw bytes for ELF/source seals.
"""
from pathlib import Path
import argparse
import csv
import hashlib
import importlib.util
import json
import struct
import subprocess

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BASE = '01a11606c1bb402a50b86535ca4a7aa935dbae15'
PRIOR = 'docs/engine/native-picker-visibility-membership/'
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
FILES = ['README.md', 'contracts.tsv', 'names.tsv', 'evidence.json', 'reproduce.py']
FALSE_GATES = '''picker_fill_to_snapshot_bank_interval_closed picker_list_slot_bank_join_closed
all_selected_receivers_closed completed_ingress_reentrancy_closed picker_camera_epoch_closed
phase_lifecycle_quiescence_closed selected_mask_pass_nonnull_active_invariant_closed
visibility_producer_set_closed deadlock_safe_capture_schedule_closed whole_world_source_lifetime_closed
production_borrow_issuer_exists'''.split()
FUNCTIONS = '''03FB9710 03FBA350 061C0650 061C2490 061C24B0 061C24C0
064C2BF0 064CF3D0 004B6BA0 0036E3F0 0645C4D0 0627ABD0 0627DFA0
042FC0D0 042FD320 042CE490 064FE420 08BCFDC0 08BD3A50 08BD4040
0197D3B0 0197DD10 0071D770 000E7FE0 00796190 0283DB90 0282BE50'''.split()
SITES = '''03FB99C2 03FB99D5 03FBA39E 03FBA3C7
061C06EC 061C072D 061C0749 061C0866 061C2494 061C249A
061C24B0 061C24C4 061C24CA 061C24D8 061C24FC
064C2BFD 064C2C22 064C2C30 064C2C38 064C2CF6 064C2CFB
064CF438 064CF45B 064CF4F5 064CF500 0036E4DF 0036E4E6 0036E4F8
042FC0EB 042FD34E 04319EA5 04319EEF 04319EFE 04324DC2 04324DD0
04324DFA 04324E09 04324E0E 043252DC 043252FD 04325304 04325309
04325310 0432533D 043253C3 043253E6 043253FC 0432540A 04325443
04325448 04325955 04325976 04325983 043259B0 04325A36 04325A59
0627ABDB 0645C6DC 0627E25E 0627E267 0627E276 0627E283
064FE58D 064FE5AC 064FE615 064FE63D 064FE661 064FE66A
064FE67E 064FE6A0 064FE7CD 064FE7E5 064FE80D 08BCFDFD
08BD3A63 08BD3B05 08BD3B19 08BD4191 08BD438F 08BD4583 08BD476A 08BD495C
0197D716 0197D739 01981422 01981441 019815AF 019815D5
01981611 01981623 0198173D 01981763 0198179F 019817B1'''.split()
# Whole instruction ranges, selected from true FDE decodes, not arbitrary-byte starts.
RANGES = [
 (0x4319EA5,0x4319F12),(0x4324DC2,0x4324E2D),
 (0x432528A,0x432545A),(0x4325901,0x4325ACC),
 (0x645C6B2,0x645C73B),(0x64FE58D,0x64FE6AF),
 (0x64FE7A1,0x64FE81E),(0x8BD3A50,0x8BD3B2F),
 (0x42E7B8D,0x42E7BEF),(0x42EE041,0x42EE07D),
 (0x71D794,0x71D7EC),
]

def gitblob(path):
    return subprocess.check_output(['git','show',BASE+':'+path],cwd=REPO)

def sha(raw):
    return hashlib.sha256(raw).hexdigest()

def load_analysis():
    helper = 'tools/census/r52_u4/elf.py'
    assert (REPO/helper).read_bytes().replace(b'\r\n',b'\n') == gitblob(helper)
    path = REPO/(PRIOR+'reproduce.py')
    assert path.read_bytes().replace(b'\r\n',b'\n') == gitblob(PRIOR+'reproduce.py')
    spec=importlib.util.spec_from_file_location('bank_prior',path)
    assert spec is not None and spec.loader is not None
    module=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    a=module.Analysis()
    assert sha(a.el.m)==ELF_SHA
    return a

def collect(a):
    from capstone.x86_const import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP
    e=a.el
    prior_bytes={name:gitblob(PRIOR+name) for name in FILES}
    prior=json.loads(prior_bytes['evidence.json'])
    for doc in prior['documents']:
        raw=prior_bytes[Path(doc['path']).name]
        assert sha(raw)==doc['canonical_git_blob_sha256']
        assert hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest()==doc['canonical_git_blob']
    assert prior['picker_slot_publication_structural_join_closed'] is True
    assert prior['picker_list_slot_bank_join_closed'] is False
    assert len(prior['bank_rip_references'])==237
    # Replay the inherited targeted census, without rerunning the whole executable scan.
    for r in prior['bank_rip_references']:
        x=a.exact(int(r['site'],16))
        assert bytes(x.bytes).hex()==r['bytes']
        assert any(o.type==X86_OP_MEM and o.mem.base==X86_REG_RIP and
                   x.address+x.size+o.mem.disp==int(r['target'],16) for o in x.operands)
    expected={
      0x61C2494:('mov','edi, dword ptr [rip + 0x67442ae]'),
      0x64C2C30:('lea','rdi, [rdi + rdx*8 + 0x208]'),
      0x4319EFE:('mov','qword ptr [rbp - 0x740], rdx'),
      0x4324DD0:('mov','esi, 0x21760a05'),
      0x4324DFA:('mov','r15, qword ptr [rax - 0x1088]'),
      0x4324E0E:('mov','r13, rax'),
      0x43252FD:('mov','qword ptr [r15 + 0xe8], rax'),
      0x4325309:('mov','qword ptr [rbp - 0x728], r13'),
      0x43253C3:('mov','rcx, qword ptr [rbp - 0x740]'),
      0x43253E6:('mov','qword ptr [rbx + rax*8], rcx'),
      0x432540A:('mov','esi, 0xa6f16fe4'),
      0x4325448:('mov','r15, rax'),
      0x4325976:('mov','qword ptr [r12 + 0xe8], rax'),
      0x4325A36:('mov','rcx, qword ptr [rbp - 0x728]'),
      0x4325A59:('mov','qword ptr [rbx + rax*8], rcx'),
      0x645C6DC:('call','qword ptr [rax + 0x90]'),
      0x627E283:('call','qword ptr [rax + 0x70]'),
      0x36E4E6:('mov','eax, dword ptr [r14 + 0xc]'),
    }
    for site,(mnemonic,op) in expected.items():
        x=a.exact(site)
        assert (x.mnemonic,x.op_str)==(mnemonic,op),(hex(site),x.mnemonic,x.op_str)
    for site,target in {0x61C249A:0x64C2BF0,0x64C2CFB:0x64CF3D0,
                        0x61C24FC:0x4B6BA0,0x627ABDB:0x645C4D0,
                        0x4324E09:0x283DB90,0x4325443:0x283DB90}.items():
        x=a.exact(site)
        assert x.mnemonic=='call' and x.operands[0].imm==target
    # This is the actual sample. 064C2C30 is only address formation.
    x=a.exact(0x64C2BFD)
    assert x.mnemonic=='movsxd' and x.address+x.size+x.operands[1].mem.disp==0xE6B6FE8
    enum_table=0x9D2ED9C
    fill_table=0x9D2FB1C
    tables=[]
    for table,target in [(enum_table,0x61C0866),(fill_table,0x64C2CF6)]:
        cell=table+4*(0x2D-0x12)
        raw=e.read(cell,4)
        assert table+struct.unpack('<i',raw)[0]==target
        tables.append(dict(selector='2D',cell=f'{cell:08X}',raw=raw.hex(),base=f'{table:08X}',target=f'{target:08X}'))
    assert a.exact(0x61C0866).address+a.exact(0x61C0866).size+a.exact(0x61C0866).operands[0].mem.disp==0xC906748
    # Pin spill identity until its one selected use; do not treat reused slots as permanent names.
    for lo,hi,disp in [(0x4319EFE,0x43253C3,0x740),(0x4325309,0x4325A36,0x728)]:
        writes=[x.address for x in a.decoded(0x42FD320) if lo<=x.address<hi and x.operands
                and x.operands[0].type==X86_OP_MEM and x.operands[0].mem.disp==-disp
                and x.mnemonic=='mov']
        assert writes==[lo],writes
    writes=prior['bank_direct_writes']
    assert len(writes)==8
    for r in writes:
        site=int(r['site'],16)
        if site==0x8BCFDFD:
            continue
        ins=a.decoded(a.containing(site)); i=next(i for i,x in enumerate(ins) if x.address==site)
        assert ins[i-1].mnemonic=='sub'
        assert any(x.mnemonic=='mov' and x.op_str.endswith(', 1') for x in ins[max(0,i-20):i])
    # Raw loader records for the exact installed picker slots and callback object.
    cells=[0xA1BAE70,0xA1BAE90,0xA1BAEA8,0xA3B7FD0]
    rela=[]
    for kind,tag,size_tag in [('dynamic',7,8),('plt',23,2)]:
        va,size=e._tags.get(tag,0),e._tags.get(size_tag,0)
        if not va or not size: continue
        for i in range(size//24):
            raw=e.read(va+24*i,24)
            cell,info,addend=struct.unpack('<QQq',raw)
            if cell in cells:
                rela.append(dict(table=kind,index=i,record_va=f'{va+24*i:08X}',raw=raw.hex(),
                    cell=f'{cell:08X}',info=f'{info:016X}',addend=f'{addend:08X}'))
    resolved=[dict(cell=f'{cell:08X}',raw=e.read(cell,8).hex(),resolved=f'{e.q(cell):08X}') for cell in cells]
    assert [e.q(c) for c in cells]==[0x19168A0,0x36E3F0,0x64579E0,0x64FE420]
    assert len(rela)==len(cells)
    sites={int(s,16) for s in SITES}
    for lo,hi in RANGES:
        ins=a.decoded(a.containing(lo))
        assert any(x.address==lo for x in ins), f'Range start is not an instruction boundary: {lo:08X}'
        sites.add(lo)
    functions={int(s,16) for s in FUNCTIONS}
    functions.update(a.containing(s) for s in sites)
    records=[]; sources=[]; missing=[]
    for va in sorted(functions):
        assert a.containing(va)==va
        ins=a.decoded(va); raw=e.read(va,a.ends[va]-va)
        rec=dict(start=f'{va:08X}',end=f'{a.ends[va]:08X}',size=len(raw),bytes=raw.hex(),sha256=sha(raw),full_decode=True,
            control_transfers=[dict(site=f'{x.address:08X}',mnemonic=x.mnemonic,operand=x.op_str,
                bytes=bytes(x.bytes).hex(),direct_target=f'{x.operands[0].imm:08X}' if x.operands and x.operands[0].type==X86_OP_IMM else None)
                for x in ins if x.mnemonic=='call' or x.group(1)])
        if len(raw)<20000: rec['instructions']=[e.fmt(x) for x in ins]
        else: rec['limit']='Complete original bytes and control transfers; printed assembly limited to selected spans.'
        records.append(rec)
        name=f'{va:08X}'; path=Path('D:/SkylineVice/target/pseudoc')/name[:2]/(name+'.c')
        if path.exists(): sources.append(dict(path='target/pseudoc/'+name[:2]+'/'+name+'.c',sha256=sha(path.read_bytes())))
        else: missing.append('target/pseudoc/'+name[:2]+'/'+name+'.c')
    ranges=[]
    for lo,hi in RANGES:
        ins=[x for x in a.decoded(a.containing(lo)) if lo<=x.address<hi]
        end=ins[-1].address+ins[-1].size
        ranges.append(dict(start=f'{lo:08X}',end=f'{end:08X}',fde_start=f'{a.containing(lo):08X}',
            fde_end=f'{a.ends[a.containing(lo)]:08X}',bytes=e.read(lo,end-lo).hex(),instructions=[e.fmt(x) for x in ins]))
    documents=[]
    for name in [n for n in FILES if n!='evidence.json']:
        path=HERE/name; raw=path.read_bytes(); clean=raw.replace(b'\r\n',b'\n')
        relative=path.relative_to(REPO).as_posix()
        oid=subprocess.check_output(['git','hash-object','--path='+relative,'--stdin'],input=raw,cwd=REPO).decode().strip()
        assert oid==hashlib.sha1(b'blob '+str(len(clean)).encode()+b'\0'+clean).hexdigest()
        documents.append(dict(path=relative,canonical_git_blob=oid,canonical_git_blob_sha256=sha(clean)))
    counts={}
    for name,width in [('contracts.tsv',10),('names.tsv',4)]:
        with (HERE/name).open(encoding='utf-8',newline='') as f: rows=list(csv.reader(f,delimiter='\t'))
        assert all(len(r)==width for r in rows)
        assert len({r[0] for r in rows[1:]})==len(rows)-1
        counts[name]=len(rows)-1
    result=dict(kind='static-picker-configured-workitem-and-two-owner-bank-frontier',baseline=BASE,
        original_elf_sha256=ELF_SHA,runtime_observed=False,installed=False,canonical_names_applied=False,
        acceptance='Strictly narrower exact configured graph edge; not complete bank interval proof',
        picker_slot_publication_structural_join_closed=True,configured_picker_enumerate_fill_sort_edges_closed=True,
        dispatcher_bank_sample_site='064C2BFD',snapshot_bank_sample_site='0036E4DF',
        fill_owner='qword[0D81E1F0]',snapshot_owner='qword[0C354748]',
        **{gate:False for gate in FALSE_GATES},
        unresolved_edge='C-owned enumerate0835A7AF/fill21760A05/sortA6F16FE4 through actual group release and counted retirement to A-owned phase-processing3D3FA992; exclude seven concrete flips over that actual interval, not registration order',
        original_fde_range_count=len(a.ends),functions=records,spans=[a.span(s) for s in sorted(sites)],ranges=ranges,
        selector_tables=tables,rela=rela,cells=resolved,
        inherited_bank_rip_references=prior['bank_rip_references'],bank_direct_writes=writes,
        bank_census_scope='Inherited237 exact original instructions replayed; no claim to exclude arbitrary indirect aliases/writers',
        sources=sources,missing_sources=missing,
        baseline_documents=[dict(revision=BASE,path=PRIOR+n,canonical_git_blob_sha256=sha(prior_bytes[n])) for n in FILES],
        helper_source=dict(path='tools/census/r52_u4/elf.py',canonical_git_blob_sha256=sha(gitblob('tools/census/r52_u4/elf.py'))),
        documents=documents)
    result['counts']=dict(functions=len(records),spans=len(sites),ranges=len(ranges),raw_rela=len(rela),
        bank_rip_references=len(prior['bank_rip_references']),bank_direct_writes=len(writes),
        sources=len(sources),missing_sources=len(missing),contracts=counts['contracts.tsv'],aliases=counts['names.tsv'])
    (HERE/'evidence.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(result['counts'],indent=2))
    print('Original extraction passed. Complete bank interval and all production gates remain false.')

def main():
    p=argparse.ArgumentParser();p.add_argument('--inspect',nargs='+');args=p.parse_args()
    a=load_analysis()
    if args.inspect:
        for site in args.inspect: print(json.dumps(a.span(int(site,16),8,16),indent=2))
    else: collect(a)

if __name__=='__main__': main()
