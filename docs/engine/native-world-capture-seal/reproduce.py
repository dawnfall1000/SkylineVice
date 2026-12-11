"""Read-only ELF/source extraction for capture-seal scheduling. Not a runtime test.

Run: py -3.12 docs/engine/native-world-capture-seal/reproduce.py
Writes only evidence.json next to this script. Does not install any hook.
"""
from pathlib import Path
import bisect
import csv
import hashlib
import importlib.util
import json
import struct
import subprocess
from typing import Any

BASELINE = '0eacbddec779c5933e3b7c9185d2f4f566b892d7'
RUNTIME = '7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542'
DEPENDENCIES = ['t_554cc21e', 't_a47fb777']
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
SOURCE = Path('D:/SkylineVice')
OUT = Path(__file__).resolve().parent
REPO = OUT.parents[2]

# Full decoded FDEs when small. Larger bodies use the explicitly selected spans.
FUNCTIONS = '''01EB3210 01EB2ED0 0036E3F0 064C2BF0 064C2D20
06210F50 061C14E0 061C2510 06210FA0 06265E50 06267E80
019174A0 01917610 019168A0 06454820 0645C4D0 0627DFA0
011FD3C0 011FC350 01200FF0 011FE0F0 011FEB10 07D0EF30
06454E00 06454F20 06455070 06455190 064552E0 06455400
06455550 06455680 064557D0 064558F0 06455A40 06455BE0
064FE420 08BD10E0 08BD3A50 08BD4040 0134EF90 01317B80 06454CF0
011F9F10 000AF2A0 011F1370 021E5670 0646D340 06550BE0 06554D20
06457910'''.split()
SITES = '''01EB3235 01EB3337 01EB3355 01EB33F8 01EB352A 01EB35ED
01EB3589 01EB35A4 01EB35C9 01EB3890 01EB38A7 01EB38BF 01EB38DA
01EB370C 01EB34D8 01EB34DD 01EB34EE 01EB3502
01EB33A3 01EB384D 01EB386D 06457944 064579BF
0036E422 0036E4AA 0036E4BA 0036E4CA
064C2BFD 064C2C38 064C2C42 064C2C55 064C2CA7
01917559 01917589 0191759A 019175F2 019175A7
01917705 01917733 01917C11 01917C3F 01917D13 01917D41 01917F17 01917F45
01916959 01916987 06454917 06454A5F 06454BEF
06454928 06454940 06454948 06454974 06454980 06454A13 06454A23
06454A70 06454A7B 06454B05 06454B10 06454B20 06454C00 06454C0B
0645C6DC 0627E283 064FE615 064FE63D 064FE661 064FE66A 064FE67E 064FE6A0
064FE6AF 064FE6B8 064FE75B 064FE779 064FE7A1 064FE82E
064FE7CD 064FE7E5 08BD3B05 08BD3B19 08BD278D 08BD175B
08BD1BC0 08BBD149 08BD1CEB 08BD2510 08BD23B0 08BBEF4B
011FA271 011FA433 011FA576 064D3CCE 000AF2FC 000AF313
'''.split()


def main():
    spec = importlib.util.spec_from_file_location('capture_elf', REPO/'tools/census/r52_u4/elf.py')
    assert spec is not None and spec.loader is not None
    elf = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(elf)
    assert hashlib.sha256(elf.m).hexdigest() == SHA, 'Wrong original ELF'
    eh = next(p for p in elf.PH if p[0] == 0x6474E550)
    va, off = eh[3], eh[2]
    assert elf.m[off:off+4] == b'\x01\x1b\x03\x3b'
    ends = {}
    for i in range(struct.unpack_from('<I', elf.m, off+8)[0]):
        pc, rel = struct.unpack_from('<ii', elf.m, off+12+8*i)
        fde, start = va+rel, va+pc
        begin, size = struct.unpack('<iI', elf.read(fde+8, 8))
        assert fde+8+begin == start
        ends[start] = start+size
    starts = sorted(ends)
    cache = {}

    def containing(site):
        a = starts[bisect.bisect_right(starts, site)-1]
        assert a <= site < ends[a], f'No FDE for {site:08X}'
        return a, ends[a]

    def decoded(site):
        a, b = containing(site)
        if a not in cache:
            cache[a] = list(elf.cs.disasm(elf.read(a, b-a), a))
        return a, b, cache[a]

    def span(site):
        a, b, ins = decoded(site)
        idx = next((i for i,x in enumerate(ins) if x.address == site), None)
        assert idx is not None, f'Not an original instruction boundary: {site:08X}'
        sel = ins[max(0,idx-2):idx+5]
        lo, hi = sel[0].address, sel[-1].address+sel[-1].size
        return dict(site=f'{site:08X}', fde_start=f'{a:08X}', fde_end=f'{b:08X}',
                    start=f'{lo:08X}', end=f'{hi:08X}', bytes=elf.read(lo,hi-lo).hex(),
                    instructions=[elf.fmt(x) for x in sel])

    def census(target):
        rows: list[dict[str, Any]] = []
        for site, is_call in elf.calls_to(target):
            a,b,ins = decoded(site)
            exact = next((x for x in ins if x.address == site), None)
            if exact is None:
                raise ValueError(f'Raw scan candidate is not an instruction: {site:08X}')
            assert exact.size == 5
            assert exact.mnemonic == ('call' if is_call else 'jmp')
            rows.append(dict(site=f'{site:08X}',owner=f'{a:08X}',owner_end=f'{b:08X}',
                             kind='call' if is_call else 'tail',bytes=bytes(exact.bytes).hex(),
                             continuation=f'{site+5:08X}' if is_call else None))
        return sorted(rows,key=lambda x:x['site'])

    result: dict[str, Any] = dict(kind='static-capture-seal-checkpoint',baseline=BASELINE,runtime=RUNTIME,
        elf_sha256=SHA,runtime_observed=False,installed=False,
        request_queue_linearization_specified=True,
        completed_ingress_linearization_specified=False,
        picker_camera_epoch_closed=False,
        completed_ingress_reentrancy_closed=False,pre_kick_capture_equivalence_closed=False,
        production_borrow_issuer_exists=False,full_admitted_ingress_closed=False,
        deadlock_safe_capture_schedule_closed=False,
        canonical_names_applied=False,
        source_hash_scope='raw export bytes; original ELF spans; normalized LF extractor bytes',
        extractor_sha256=hashlib.sha256(Path(__file__).read_bytes().replace(b'\r\n',b'\n')).hexdigest(),
        direct_census={},spans=[],functions=[],entries=[],sources=[],missing_sources=[])
    for name,target in [('picker',0x01EB3210),('world_dispatch',0x064C2BF0)]:
        rows=census(target)
        result['direct_census'][name]=dict(target=f'{target:08X}',rows=rows,
            sites=len(rows),owners=len({r['owner'] for r in rows}),
            calls=sum(r['kind']=='call' for r in rows),tails=sum(r['kind']=='tail' for r in rows),
            scope='all executable segments E8/E9 candidates, validated from original containing FDE; arbitrary indirect entries unknown')
    assert result['direct_census']['picker']['sites']==22
    assert result['direct_census']['picker']['owners']==17
    assert result['direct_census']['world_dispatch']['owners']==13
    assert result['direct_census']['world_dispatch']['calls']==12
    assert result['direct_census']['world_dispatch']['tails']==1
    needed=set(FUNCTIONS)
    for c in result['direct_census'].values():
        needed.update(r['owner'] for r in c['rows'])
    for text in sorted(needed):
        a,b,ins=decoded(int(text,16))
        assert a==int(text,16),text
        raw=elf.read(a,b-a)
        row=dict(va=text,end=f'{b:08X}',size=b-a,sha256=hashlib.sha256(raw).hexdigest(),
                 decoded_end=f'{ins[-1].address+ins[-1].size:08X}')
        if len(raw)<=8192:
            row.update(bytes=raw.hex(),instructions=[elf.fmt(x) for x in ins])
        else:
            row['limit']='hash only; use source or explicitly selected spans; no claim complete CFG decoded'
        result['functions'].append(row)
        win=[];length=0
        for x in ins:
            win.append(elf.fmt(x));length+=x.size
            if length>=5:break
        result['entries'].append(dict(va=text,length=length,bytes=elf.read(a,length).hex(),
            instructions=win,status='fingerprint only; NOT an installed hook or safe mixed-body gateway'))
        p=SOURCE/f'target/pseudoc/{text[:2]}/{text}.c'
        if p.exists():
            data=p.read_bytes()
            result['sources'].append(dict(path=str(p.relative_to(SOURCE)),sha256=hashlib.sha256(data).hexdigest(),lines=len(data.splitlines())))
        else:
            result['missing_sources'].append(str(p.relative_to(SOURCE)))
    result['spans']=[span(int(x,16)) for x in SITES]
    for c in result['direct_census'].values():
        result['spans'].extend(span(int(row['site'],16)) for row in c['rows'])
    result['world_filler_table']=[]
    # Derive bases/range from the original indexed instructions, then assert the pin.
    from capstone.x86_const import X86_OP_MEM, X86_OP_IMM, X86_OP_REG, X86_REG_RIP
    _,_,dispatch_ins=decoded(0x064C2BF0)
    lea=next(x for x in dispatch_ins if x.address==0x064C2C47)
    table=lea.address+lea.size+lea.operands[1].mem.disp
    cmp=next(x for x in dispatch_ins if x.address==0x064C2C42)
    count=cmp.operands[1].imm+1
    assert table==0x09D2FB1C and count==30
    for i in range(count):
        cell=table+4*i
        arm=table+struct.unpack('<i',elf.read(cell,4))[0]
        # Every arm ends in a direct filler call or the common no-fill exit.
        _,_,ins=decoded(arm)
        seq=[x for x in ins if x.address>=arm][:4]
        call=next((x for x in seq if x.mnemonic=='call'),None)
        result['world_filler_table'].append(dict(type_decimal=0x12+i,type_hex=f'{0x12+i:X}',
            cell=f'{cell:08X}',bytes=elf.read(cell,4).hex(),arm=f'{arm:08X}',
            filler=call.op_str if call else None,instructions=[elf.fmt(x) for x in seq]))
    result['alternate_queue_table']=[]
    _,_,alt_ins=decoded(0x06454820)
    lea=next(x for x in alt_ins if x.address==0x06454948)
    alternate_table=lea.address+lea.size+lea.operands[1].mem.disp
    assert alternate_table==0x09ED2950
    for i in range(6):
        cell=alternate_table+0x20*i
        result['alternate_queue_table'].append(dict(cell=f'{cell:08X}',bytes=elf.read(cell,0x20).hex(),
            header_index=elf.d(cell),job_type_decimal=elf.d(cell+4),opaque_qword8=elf.q(cell+8),
            callback_a=f'{elf.q(cell+0x10):08X}',callback_b=f'{elf.q(cell+0x18):08X}'))
    result['alternate_queue_protocol']=dict(
        order='callback06454CF0, then six-row A loop, then six-row B loop; both loops test fresh nonempty header counts',
        first_a_flags='BL starts1; first constructed A record consumes1; later A and all B flags0',
        qword8='stored table data; no read by06454820; no mode semantics asserted',
        source_count_tests=['06454980','06454B10'])
    _,_,queue_ins=decoded(0x01917610)

    def reg_constant(index, reg):
        # Only resolve a local immediate/RIP-LEA definition. This is not a CFG evaluator.
        canonical=lambda r: r.replace('e','r',1) if r.startswith('e') else r.rstrip('d')
        wanted=canonical(queue_ins[index].reg_name(reg))
        for ins in reversed(queue_ins[:index]):
            if not ins.operands or ins.operands[0].type!=X86_OP_REG or not (ins.operands[0].access & 2):
                continue
            if canonical(ins.reg_name(ins.operands[0].reg))!=wanted:
                continue
            if ins.mnemonic in ('mov','movabs') and ins.operands[1].type==X86_OP_IMM:
                return ins.operands[1].imm
            if ins.mnemonic=='lea' and ins.operands[1].type==X86_OP_MEM and ins.operands[1].mem.base==X86_REG_RIP:
                return ins.address+ins.size+ins.operands[1].mem.disp
            return None
        return None

    result['normal_queue_publications']=[]
    for idx,ins in enumerate(queue_ins):
        if ins.mnemonic!='mov' or ins.operands[0].type!=X86_OP_MEM:
            continue
        mem=ins.operands[0].mem
        if not (mem.disp==0x50 and mem.scale==8 and mem.index and ins.operands[1].type==X86_OP_REG):
            continue
        record=ins.operands[1].reg
        init=[]
        callback=packed=None
        serial=None
        for j in range(max(0,idx-50),idx):
            s=queue_ins[j]
            if s.mnemonic!='mov' or s.operands[0].type!=X86_OP_MEM:
                continue
            m=s.operands[0].mem
            if m.base!=record or m.index:
                continue
            if m.disp not in (8,0x18,0x20):
                continue
            val=s.operands[1].imm if s.operands[1].type==X86_OP_IMM else reg_constant(j,s.operands[1].reg)
            init.append(elf.fmt(s))
            if m.disp==8:callback=val
            if m.disp==0x18:packed=val
            if m.disp==0x20:serial=s.address
        assert callback is not None and packed is not None and serial is not None, f'Unresolved local init {ins.address:08X}'
        result['normal_queue_publications'].append(dict(
            accepted_site=f'{ins.address:08X}',serial_site=f'{serial:08X}',callback=f'{callback:08X}',
            type_decimal=packed>>32,flags=packed&0xFFFFFFFF,initialization=init,
            scope='conditional static append arm, not proof enqueue succeeds or executes'))
        result['spans'].append(span(ins.address))
    assert len(result['normal_queue_publications'])==19
    assert elf.q(0x0A1BAEB8)==0x06457910
    result['picker_camera_epoch']=dict(vtable_cell='0A1BAEB8',callback='06457910',
        ingress_read='01EB33A3',ingress_cas='01EB384D',read='06457944',reset='064579BF',
        reset_bits='41F00000',snapshot_resets_this=False,ordering_closed=False)
    result['dependencies']=DEPENDENCIES
    resource_ref='ecda5f54487479ff33ba51c188281cc2fa7e8438:docs/engine/native-world-resource-contract/README.md'
    result['referenced_resource_contract']=dict(git_object=resource_ref,
        canonical_git_blob_sha256=hashlib.sha256(subprocess.check_output(['git','show',resource_ref],cwd=REPO)).hexdigest(),
        scope='source coordination/lock-order lines122-131, separately pinned; no runtime import or recipe reanalysis')
    result['review']=dict(independent='Reviewer-Claude, original ELF and static extractor',
        reviewed_commit='bb9d7abb3da0e0c36dca7379442c62ce38d06f5b',
        corrections_joined=['optional A loop followed by B loop, not either/or',
            '19 normal append arms and complete overlapping type inventory',
            'independent picker camera-max epoch and truthful queue-only gate',
            'job-time B3F4EB0 condition, real virtual48 indirect site, pre-kick CPU tail work',
            'bit-index ABI, callback receivers/qword argument, TLS clear not retirement'],
        limit='corrections locally re-extracted; no second full review')
    result['limits']=[
        'Queue-only ingress linearization is not a complete camera epoch or callback lock-order closure.',
        'Neither count CAS nor wrapper return owns the referent through later snapshot/worker reads.',
        'Early evaluation of render-time state is not authorized by completed raw list fill.',
        'Typed source fact capture and two-stage read/write equivalence need the routed partition proof.',
        'No production capability constructor is supplied or authorized by this checkpoint.'
    ]
    result['counts']=dict(spans=len(result['spans']),functions=len(result['functions']),
        entry_fingerprints=len(result['entries']),sources=len(result['sources']),
        missing_sources=len(result['missing_sources']),filler_rows=len(result['world_filler_table']),
        alternate_rows=len(result['alternate_queue_table']),normal_append_arms=len(result['normal_queue_publications']))
    for filename,columns in [('contracts.tsv',10),('names.tsv',4)]:
        with (OUT/filename).open(encoding='utf-8',newline='') as f:
            rows=[row for row in csv.reader(f,delimiter='\t') if row]
        assert all(len(row)==columns for row in rows),filename
        result['counts'][filename+'_rows']=len(rows)-1
    result['output_manifest_scope']='canonical Git text bytes (CRLF normalized to LF); original ELF/source-export hashes stay raw'
    result['output_manifest']={name:hashlib.sha256((OUT/name).read_bytes().replace(b'\r\n',b'\n')).hexdigest()
        for name in ['README.md','contracts.tsv','names.tsv','reproduce.py']}
    (OUT/'evidence.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({k:{a:v for a,v in c.items() if a!='rows'} for k,c in result['direct_census'].items()},indent=2))
    print(json.dumps(result['counts'],indent=2))
    print('type35_decimal:',[r for r in result['world_filler_table'] if r['type_decimal']==35])

if __name__=='__main__':
    main()
