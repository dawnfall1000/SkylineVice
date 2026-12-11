"""Read-only original ELF receipts; no title execution or capability issuer.
Run from the task worktree with py -3.12. Writes only evidence.json here.
Static extraction validation is not a renderer test or runtime equivalence proof.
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

OUT = Path(__file__).resolve().parent
REPO = OUT.parents[2]
SOURCE = Path('D:/SkylineVice')
PIN = 'bb9d7abb3da0e0c36dca7379442c62ce38d06f5b'
SCHEDULE_PIN = '7da50b491355d5df55e7be35f9060fd1367c8005'
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
EXTRA = '''000AF2A0 00328B00 00309B60 00316860 0031E420 003292E0
00312650 003E77F0 003E7C50 003E81B0 003E85D0 01317B80 013191B0
019174A0 01917610 019168A0 06454820 064C2BF0 064FE420
011F9F10 011FD3C0 01200FF0 011FC350 011FE0F0 011FEB10
0134EF90 06454CF0 07D0EF30 07D0F0E0 07D0F150 07D14890 06390950
028AC9A0 0634FAB0 063424C0 06344070 06345080 06345A20 01F1E950
06347DB0 06348110 0637DAC0 06555940 06555F40 013518C0 065525D0
03950510 0032AF00 06339E90 0633A020 06455DA0 06455FF0 02605850
002D7A50 002E88C0 00322D80 003235F0 08502F30 07D12840 07D11C10 06F705E0'''.split()
# Whole functions are decoded from FDE starts, never from selected arbitrary bytes.
FOCUS = [(0x00328B00,0x00329171),(0x07D0EF30,0x07D0F2EC),
         (0x06390950,0x06390C00),(0x00309CE0,0x00309FB0),
         (0x0030ACD0,0x0030B000),(0x003176E0,0x00317900),
         (0x00321980,0x00321B40),(0x003E87C0,0x003E8B50),
         (0x003EBD10,0x003EBFD0),(0x064FE600,0x064FE6C0),
         (0x06454820,0x06454CF0),(0x019174A0,0x01917610),
         (0x000AF2FC,0x000AF930),(0x000B18BD,0x000B2450),
         (0x07D0F150,0x07D0F2EC),(0x07D14890,0x07D14F7C),
         (0x0032AF90,0x0032B060),(0x02605C40,0x02605CB0),
         (0x00329520,0x00329580),(0x0030B06C,0x0030B290),
         (0x0030B49C,0x0030B6D0),(0x01917610,0x01918E87),
         (0x064FE6AF,0x064FE7E8),(0x064FE80D,0x064FE840)]


def main():
    spec = importlib.util.spec_from_file_location('partition_elf', REPO/'tools/census/r52_u4/elf.py')
    assert spec is not None and spec.loader is not None
    elf = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(elf)
    assert hashlib.sha256(elf.m).hexdigest() == SHA
    eh = next(p for p in elf.PH if p[0] == 0x6474E550)
    va, off = eh[3], eh[2]
    assert elf.m[off:off+4] == b'\x01\x1b\x03\x3b'
    ends = {}
    for i in range(struct.unpack_from('<I',elf.m,off+8)[0]):
        pc, rel = struct.unpack_from('<ii',elf.m,off+12+8*i)
        fde, start = va+rel, va+pc
        begin, size = struct.unpack('<iI',elf.read(fde+8,8))
        assert fde+8+begin == start
        ends[start] = start+size
    starts = sorted(ends)
    prior = REPO/'docs/engine/native-world-list-contract'
    proxies = list(csv.DictReader((prior/'proxies.tsv').open(encoding='utf-8'),delimiter='\t'))
    assert len(proxies)==26
    vptrs = {}
    for r in proxies:
        text = r['engine_producer'].split('address points ')[1]
        for p in text.split(','):
            p = p.strip()
            assert elf.q(int(p,16)+0x30)==int(r['func'],16)
            vptrs[p] = r['func']
    assert len(vptrs)==33
    receipt: dict[str, Any] = dict(kind='static-source-partition-with-explicit-frontiers',baseline=PIN,
        runtime='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542',elf_sha256=SHA,
        runtime_observed=False,installed=False,canonical_names_applied=False,
        all_proxy_candidates_triaged=True,full_transitive_readwrite_partition_closed=False,
        pre_kick_capture_equivalence_closed=False,source_lifetime_interval_closed=False,
        deadlock_safe_capture_schedule_closed=False,production_borrow_issuer_exists=False,
        owned_source_facts_constructor_authorized=False,
        source_hash_scope='raw original ELF and raw shared pseudoc separately; documentation Git blob bytes',
        functions=[],sources=[],missing_sources=[],selected_spans=[],vptr_slot6=vptrs)
    funcs = set(EXTRA)|{r['func'] for r in proxies}
    seal = json.loads((REPO/'docs/engine/native-world-capture-seal/evidence.json').read_text())
    filler = [r for r in seal['world_filler_table'] if r['filler']]
    funcs.update(f'{int(r["filler"],16):08X}' for r in filler)
    funcs.add('064CE340')
    callbacks = seal['alternate_queue_table']
    schedule_raw = subprocess.check_output(['git','show',SCHEDULE_PIN+':docs/engine/native-world-capture-seal/evidence.json'],cwd=REPO)
    schedule = json.loads(schedule_raw)
    receipt['supplemental_schedule'] = dict(revision=SCHEDULE_PIN,path='docs/engine/native-world-capture-seal/evidence.json',
        canonical_git_blob_sha256=hashlib.sha256(schedule_raw).hexdigest())
    receipt['normal_queue_publications'] = schedule['normal_queue_publications']
    assert len(receipt['normal_queue_publications']) == 19
    funcs.update(r['callback'] for r in receipt['normal_queue_publications'])
    for r in callbacks:
        funcs.update((r['callback_a'],r['callback_b']))
    cache = {}
    for text in sorted(funcs):
        a = int(text,16)
        if a not in ends:
            receipt['functions'].append(dict(va=text,status='no FDE at requested entry; not assigned guessed end',bytes=elf.read(a,16).hex()))
            continue
        b=ends[a]
        ins=list(elf.cs.disasm(elf.read(a,b-a),a))
        cache[a]=ins
        receipt['functions'].append(dict(va=text,end=f'{b:08X}',sha256=hashlib.sha256(elf.read(a,b-a)).hexdigest(),
            decoded_end=f'{ins[-1].address+ins[-1].size:08X}' if ins else None,
            entry_fingerprint_only=elf.read(a,16).hex(),
            limit='fingerprint is not an installer/replay window; no complete CFG or transitive alias proof',
            instructions=[elf.fmt(x) for x in ins] if b-a<=0x800 else []))
        p=SOURCE/f'target/pseudoc/{text[:2]}/{text}.c'
        if p.exists():
            raw=p.read_bytes()
            receipt['sources'].append(dict(path=str(p.relative_to(SOURCE)),sha256=hashlib.sha256(raw).hexdigest(),lines=len(raw.splitlines())))
        else:
            receipt['missing_sources'].append(str(p.relative_to(SOURCE)))
    for lo,hi in FOCUS:
        a=starts[bisect.bisect_right(starts,lo)-1]
        assert lo<ends[a]
        ins=cache.get(a)
        if ins is None:
            ins=list(elf.cs.disasm(elf.read(a,ends[a]-a),a))
            cache[a]=ins
        selected=[x for x in ins if lo<=x.address<min(hi,ends[a])]
        assert selected
        s,e=selected[0].address,selected[-1].address+selected[-1].size
        receipt['selected_spans'].append(dict(requested_start=f'{lo:08X}',fde_start=f'{a:08X}',fde_end=f'{ends[a]:08X}',
            start=f'{s:08X}',end=f'{e:08X}',bytes=elf.read(s,e-s).hex(),instructions=[elf.fmt(x) for x in selected]))
    publication_body = cache[0x01917610]
    for row in receipt['normal_queue_publications']:
        for field in ('accepted_site','serial_site'):
            site = int(row[field],16)
            original = next(x for x in publication_body if x.address == site)
            row[field+'_original'] = dict(bytes=bytes(original.bytes).hex(),instruction=elf.fmt(original))
        target = int(row['callback'],16)
        refs = [x for x in publication_body for op in x.operands
            if op.type==3 and op.mem.base==41 and x.address+x.size+op.mem.disp==target]
        assert refs, row['callback']
        row['original_callback_address_loads'] = [elf.fmt(x) for x in refs]
    receipt['optional_table']=[]
    for row in callbacks:
        c=int(row['cell'],16)
        assert elf.read(c,32).hex()==row['bytes']
        receipt['optional_table'].append(dict(cell=row['cell'],header_index=elf.d(c),job_type_decimal=elf.d(c+4),
             opaque_qword8_not_read_by_06454820=elf.q(c+8),callback_a=f'{elf.q(c+16):08X}',callback_b=f'{elf.q(c+24):08X}',bytes=elf.read(c,32).hex()))
    receipt['filler_table']=seal['world_filler_table']
    receipt['proved_local_facts'] = dict(exact_lod_dword_writer=True,
        scoped_mask_pointer_publishers=True,mask_value_producer_lifetime_closed=False,
        optional_queue_two_sweeps=True,optional_count_gate='zero-only, not signed nonpositive',
        selector_and_drawable_mode_same_guest_cell='guestfs:-0x12D0 = decimal -4816')
    receipt['original_trap']={'va':'044960C0','bytes':elf.read(0x044960C0,3).hex(),'not_success':True}
    assert receipt['original_trap']['bytes']=='cd41c3'
    receipt['documentation_blobs']=[]
    for path in ['docs/engine/native-world-capture-seal/README.md','docs/engine/native-world-capture-seal/evidence.json',
                 'docs/engine/native-world-list-contract/proxies.tsv','docs/engine/native-world-list-contract/indirects.tsv']:
        raw=subprocess.check_output(['git','show',PIN+':'+path],cwd=REPO)
        receipt['documentation_blobs'].append(dict(revision=PIN,path=path,sha256=hashlib.sha256(raw).hexdigest()))
    if (OUT/'contracts.tsv').exists():
        rows=list(csv.DictReader((OUT/'contracts.tsv').open(encoding='utf-8'),delimiter='\t'))
        assert len(rows) == 82
        assert {r['func'] for r in rows if r['source']=='proxy'}=={r['func'] for r in proxies}
        assert {r['func'] for r in rows if r['source']=='filler'}==({f'{int(r["filler"],16):08X}' for r in filler}|{'064CE340'})
        assert {r['func'] for r in rows if r['source']=='optional'}=={r[k] for r in callbacks for k in ('callback_a','callback_b')}
        assert {r['func'] for r in rows if r['source'] in ('job','normal-fifo')} >= {r['callback'] for r in receipt['normal_queue_publications']}
        assert all(r['frontier'] and r['confidence'] for r in rows)
        receipt['contracts_count']=len(rows)
        receipt['contract_source_counts']={k:sum(r['source']==k for r in rows) for k in sorted({r['source'] for r in rows})}
    receipt['counts']=dict(proxy_targets=len(proxies),vptrs=len(vptrs),functions=len(receipt['functions']),
          sources=len(receipt['sources']),missing_sources=len(receipt['missing_sources']),spans=len(receipt['selected_spans']),
          optional_callbacks=2*len(callbacks),table_nondefault_fillers=len(filler),separate_raw3c_fillers=1,
          normal_publication_arms=len(receipt['normal_queue_publications']))
    receipt['extractor_sha256_normalized_lf']=hashlib.sha256(Path(__file__).read_bytes().replace(b'\r\n',b'\n')).hexdigest()
    (OUT/'evidence.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(receipt['counts'],indent=2))
    print('closure=false; production constructor NOT authorized')


if __name__=='__main__':
    main()
