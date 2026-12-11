"""Read-only original ELF receipts; never builds, installs, tests or executes title.

The manifest is sealed over canonical LF-normalized Git text, not checkout CRLF.
A complete FDE decode is evidence, not a compiled numerical translation.
"""
from pathlib import Path
import argparse
import bisect
import csv
import hashlib
import importlib.util
import json
import struct
from typing import Any

SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
REQUIRED = 'ad41f54bd6963b2787b418fe6395796be947c1e5'
# Additional callees/readers are retained because their receiver/width matters.
FUNCTIONS = '''011BAB50 0119FF40 03287620 004C2EB0 004C56A0
0895E0B0 0895E100 0895E360 0895FF50
05C63A80 0423A150 0899F500 08B48560 01353AE0 026044D0
0625AA20 00C87C80 011B89F0 011AB4F0 011B7C70 003A99A0 011BB690
011AC310 011BCBE0 011BC160 06274260 011ABCB0 011ABD60
0042DEB0 08B06B80 02C30930 00C37330 00585520 003DBED0
08B60FF0 0898F010 011B8850 011B5490 01253970 00CDEA30
01903810 063E1870 08B897F0 08B8E270 08B4AF50 0637ABC0
014C1510 08B87330 08980DB0'''.split()
# Requests need not themselves be function starts; resolve actual FDE explicitly.
# Only contract function columns must be exact FDE starts.
SITES = '''05C63AB4 05C63DFA 05C64D0E 05C64DD4 05C64E50 05C64F98 05C64F9C
011BAB90 011BADBB 011BADD7 011BAF85 011BAC17 011A0BBC 011A4569 011A46EB
011BB87C 03288A47 0328AA3C 032887FC 0328BEB8 0328BEC2
004C2F84 004C34EA 004C5756 004C57C1 08B473E6 08B4740F 0896001C
084817B8 084817FB
05C65184 05C6528E 05C652ED 05C657D9 05C65815 05C6598B 05C6606F
05C66299 05C662A6 05C663AB 05C66571 05C666B7 05C66AAA 05C66BC2
05C66C70 05C66D23 05C66F7C 05C670D3 05C670E5 05C67112 05C6716C
05C67266 05C6731A 05C6734C 05C673B8 05C6749D 05C674DB
05C67651 05C677CB 05C67829 05C67881 05C67A88 05C67AB1 05C67CFD
05C67D0F 05C67D35 05C67DE3 05C67E30 05C67EE4 05C681C8 05C6821B
0423A1AA 0423A27E 0423A370 0423A3C2 0423A42D 0423A6E5 0423A985
0423AA9B 0423AC85 0423ACB5 0423AEC5 0423B05A 0423B482 0423B513
0423B53D 0423B65A 0423B7BF 0423BCB8 0423BD4E 0423BDF1 0423BE27
0423BF9A 0423C023 08B48B09 08B48B70 08B48B85 08B48C39 08B48D0F
0899F53D 0899F5D9 0899F68F 0899F6B0 0899F8C0 0899FF2F 089A00DC
089A0303 089A0359 089A0FB0 089A14AE 089A17A2 089A1956 089A1D21
089A1FB2 089A2127 089A23C4 089A251B 089A267A 0625AA82 0625ABEF
0625AB05 0625AB39 05C67D01 0423A248 0423A27A 0423A973 011B8A15
011B8AF7 089A04BA 089A04C9 089A17C6 089A17DB 089A17F0 089A2536 089A254A 089A255E
011AC49C 003A9BF4 003A9C13 003A9C32 003A9C51 011BB810 011BBA8B
011BCEA7 011BC691 011BC6C8 06274271 062742A8 00C95612 00C95618
011B8A77 011B8AF9 011B8FF0 011B9014 011B95AB 011B96FF 011B998B
011B9ADF 011B9EC6 011BA465 011BA470 011BA47D 011BA48A 011AB688
011AB721 011AB5DC 011B858B 011B859F 019038F4 00C8843A 00C885B4
08B84FBD 08B8A3C7 08B8BC3B 08B8C65C 08B8CB93 08B8CDE4 08B8BE37
08B8C9A4 08B8C079 08B8C61A 08B8AF6C 08B8B015 08B8B240 08B8C75E
08981D1C 08981D23 08984EE1 08984EF1 08984EF7 08984F2F'''.split()
RELOCS = {
    0x0A2B54F8: 0x011BB690, 0x0A2B5500: 0x011BB5F0,
    0x0A38B3A0: 0x003A99A0, 0x0A38B3A8: 0x003A9970,
    0x0A34D268: 0x011ABCB0,
    0x0A2B8CD8: 0x000012D0, 0x0A2B8BA8: 0x000012D0,
    0x0A2B9A68: 0x000012D0, 0x0A2B8F28: 0x000012D0,
    0x0A3D90C8: 0x0078B340, 0x0A3D90F8: 0x044960C0,
    0x0A2B5518: 0x03287620,
}
NAMES = {
    '05C63A80': 'RebuildCompositeSourceSmhAndAttachments',
    '0423A150': 'AttachAssetSourceLaneOrSmhInstance',
    '0899F500': 'PackSourceMode7DualQuaternionAndByteStreams',
    '08B48560': 'RefreshSourceMode7RangesFromInstanceRows',
    '0625AA20': 'ReclaimAndPublishSourceFrameSnapshots',
    '011B89F0': 'QueueOrSynchronouslyDrainStreamReferenceDrop',
    '011AB4F0': 'ResolveAndRetainStreamRowWithStoreCallback',
    '0042DEB0': 'FindMetadataRecordByUnsignedKey',
    '08B06B80': 'FindFirstInheritedNonemptyPropertyValue',
    '02C30930': 'FindInheritedSubrecordPropertyValue',
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--source-root', type=Path, default=Path('D:/SkylineVice'))
    args = parser.parse_args()
    out = Path(__file__).resolve().parent
    repo = out.parents[2]
    spec = importlib.util.spec_from_file_location('smh_source_elf', repo/'tools/census/r52_u4/elf.py')
    assert spec is not None and spec.loader is not None
    elf = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(elf)
    assert digest(elf.m) == SHA, 'Original ELF digest mismatch'
    assert Path(elf.ELF).resolve() == (args.source_root/'_decomp/ps5-retail/eboot.elf').resolve()
    eh = next(h for h in elf.PH if h[0] == 0x6474E550)
    va, offset = eh[3], eh[2]
    assert elf.m[offset:offset+4] == b'\x01\x1b\x03\x3b'
    fdes = {}
    for i in range(struct.unpack_from('<I', elf.m, offset+8)[0]):
        pc, rel = struct.unpack_from('<ii', elf.m, offset+12+8*i)
        fde, start = va+rel, va+pc
        begin, size = struct.unpack('<iI', elf.read(fde+8, 8))
        assert fde+8+begin == start
        fdes[start] = start+size
    starts = sorted(fdes)
    cache = {}

    def containing(site):
        k = bisect.bisect_right(starts, site)-1
        assert k >= 0 and site < fdes[starts[k]], f'No FDE for {site:08X}'
        a, b = starts[k], fdes[starts[k]]
        if a not in cache:
            ins = list(elf.cs.disasm(elf.read(a,b-a), a))
            assert ins and ins[0].address == a
            assert ins[-1].address+ins[-1].size == b, f'Incomplete decode {a:08X}'
            assert sum(x.size for x in ins) == b-a, f'Decode gaps {a:08X}'
            cache[a] = ins
        return a, b, cache[a]

    rows = list(csv.DictReader((out/'contracts.tsv').open(encoding='utf-8'), delimiter='\t'))
    expected = 'id function start end inputs operation publication_or_consumer lifetime_abort status'.split()
    assert rows and list(rows[0]) == expected
    assert len({r['id'] for r in rows}) == len(rows)
    assert all(None not in r and all(r.values()) for r in rows)
    result: dict[str, Any] = dict(kind='original-ELF-world-SMH-source-recipe-checkpoint', required_evidence_revision=REQUIRED,
        runtime_revision='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542',
        baseline_revision='0eacbddec779c5933e3b7c9185d2f4f566b892d7',
        elf_sha256=SHA, runtime_observed=False, universal_stock_exclusion_proved=False,
        canonical_names_applied=False,
        gate=dict(installable_complete_writer_plan=False, all_numeric_recipes_translated=False,
            numerical_only_compilation_checked=False, source_plane_index_extent_proof=False,
            metadata_collection_bound_proved=False, null_comparison_stream_exclusion_proved=False,
            source_native_resource_joins_installed=False, cpu_wait_signaler_progress_proved=False,
            shared_stream_registry_domain_closed=False,
            type4_CPU_map_reset_and_conditional_drain_refresh_order_mapped=True,
            racing_notification_batch_admission_proved=False),
        canonical_text_scope='LF-normalized canonical Git blob bytes; raw ELF and pseudo-C hashes separate',
        contract_spans=[], sites=[], relocations=[], diagnostic_guards=[], constants=[], source_files=[],
        missing_sources=[], functions=[], dynamic_frontiers=[
            dict(site='011AB721', kind='store-vptr+60',
                 known_ret_cells=['0A2B8CD8','0A2B8BA8','0A2B9A68','0A2B8F28'],
                 limit='Generic registry publications exist; four constructor classes are not a closed registry'),
            dict(site='0423AC85', kind='title TLS allocator+0',
                 known_fallback='0A3D90C8 -> 0078B340', limit='Already-bound allocator class is dynamic'),
            dict(site='0423C023', kind='title TLS allocator+30',
                 known_fallback='0A3D90F8 -> 044960C0', limit='Already-bound allocator class is dynamic'),
            dict(site='00CDEB4C', kind='selected class virtual callback',
                 known_targets=['0849F8D0','018FE940'], limit='Generic class not fixed by catalogue lookup'),
            dict(site='01253970', kind='last control reference deleting dispatch',
                 limit='Publication-specific dynamic class; no universal no-op asserted')])
    for row in rows:
        entry, lo, hi = (int(row[k],16) for k in ('function','start','end'))
        a, b, ins = containing(entry)
        assert a == entry, f'Contract function is not FDE start: {entry:08X}'
        assert a <= lo < hi <= b, f'Interval outside FDE: {row["id"]}'
        selected = [x for x in ins if x.address < hi and x.address+x.size > lo]
        left, right = selected[0].address, selected[-1].address+selected[-1].size
        result['contract_spans'].append(dict(id=row['id'], function=f'{a:08X}',
            requested_start=row['start'], requested_end=row['end'],
            decoded_start=f'{left:08X}', decoded_end=f'{right:08X}',
            requested_boundaries_aligned=(left==lo and right==hi),
            original_bytes=elf.read(left,right-left).hex(), sha256=digest(elf.read(left,right-left)),
            first_instruction=elf.fmt(selected[0]), last_instruction=elf.fmt(selected[-1]),
            authorization='Static evidence only; not installer or mixed-body replay authorization'))
    for text in dict.fromkeys(SITES):
        site=int(text,16)
        a,b,ins=containing(site)
        n=max(k for k,x in enumerate(ins) if x.address<=site)
        part=ins[max(0,n-2):n+5]
        lo,hi=part[0].address,part[-1].address+part[-1].size
        result['sites'].append(dict(requested=text, aligned=f'{ins[n].address:08X}',
            request_aligned=site==ins[n].address, function=f'{a:08X}',
            start=f'{lo:08X}',end=f'{hi:08X}',bytes=elf.read(lo,hi-lo).hex(),
            instructions=[elf.fmt(x) for x in part]))
    for text in dict.fromkeys(FUNCTIONS):
        containing(int(text,16))
    for cell, target in RELOCS.items():
        actual=elf.q(cell)
        assert actual==target, f'Wrong relocation cell {cell:08X}: {actual!r}'
        result['relocations'].append(dict(cell=f'{cell:08X}',target=f'{actual:08X}'))
    # Inspect *both* RELA tables for diagnostic-guard cells. Never call CALL0 indirect.
    reloffsets=[]
    for addr_tag,size_tag in [(7,8),(23,2)]:
        if addr_tag in elf._tags and size_tag in elf._tags:
            addr,size=elf._tags[addr_tag],elf._tags[size_tag]
            for k in range(size//24):
                where,info,addend=struct.unpack('<QQq',elf.read(addr+24*k,24))
                reloffsets.append(where)
    for cell in (0x0A3E9C40,0x0A3E9C98):
        raw=elf.read(cell,8)
        assert raw==bytes(8) and cell not in reloffsets
        relro=[h for h in elf.PH if h[0]==0x6474E552 and h[3]<=cell<h[3]+h[6]]
        assert relro
        result['diagnostic_guards'].append(dict(cell=f'{cell:08X}',bytes=raw.hex(),
            in_gnu_relro=True, both_rela_tables_have_entry=False,
            target_zero_bytes=elf.read(0,16).hex(), limit='Original file facts, not observation of runtime writers'))
    for cell in (0x09C7A2DC,0x09C7A2F0,0x09C7B784,0x09C7B9A8,0x09C7CBC8,
                 0x09C7B52C,0x09C7B0B4,0x09C7A098,0x09C7AE70,0x09C7CE18,0x09C7E008,
                 0x09C7A2E8,0x09C7C044,0x09C7DDCC):
        raw=elf.read(cell,4)
        result['constants'].append(dict(va=f'{cell:08X}',bits=f'{struct.unpack("<I",raw)[0]:08X}',
            f32=struct.unpack('<f',raw)[0]))
    result['indexed_numeric_source'] = dict(va='09EA5F6C',
        raw_first_32_bytes=elf.read(0x09EA5F6C,32).hex(),
        first_eight_dword_bits=[f'{elf.d(0x09EA5F6C+4*i):08X}' for i in range(8)],
        index_source='u32 owner+D4 at0423A2FC/317',
        limit='Raw evidence prefix only; table extent and selector domain unproved, not an eight-element table claim')
    result['dispatch_tables']=[]
    for base,count in [(0x09D58EDC,31),(0x09D58BB4,31),(0x09D58F58,18),(0x09D58FA0,5)]:
        raw=elf.read(base,4*count)
        targets=[base+struct.unpack_from('<i',raw,4*i)[0] for i in range(count)]
        result['dispatch_tables'].append(dict(base=f'{base:08X}',count=count,bytes=raw.hex(),
            targets=[f'{t:08X}' for t in targets]))
    assert result['dispatch_tables'][0]['targets'][4]=='011BAF85'
    assert result['dispatch_tables'][1]['targets'][4]=='011A0BBC'
    assert elf.d(0x09EA5EF0+4*4)==4
    result['type4_size_table_cell']=dict(va='09EA5F00',value=4,
        limit='Four-byte header only; linked-list link occupies a separate dword before the packet')
    result['packer_callsites']=[dict(site=f'{a:08X}',kind='call' if call else 'tail')
                              for a,call in elf.calls_to(0x0899F500)]
    assert result['packer_callsites']==[dict(site='08B48B70',kind='call')]
    for a,ins in sorted(cache.items()):
        b=fdes[a]
        data=elf.read(a,b-a)
        edges=[]; indirect=[]
        for x in ins:
            if x.mnemonic not in ('call','jmp'): continue
            if x.operands[0].type==2:
                edges.append(dict(site=f'{x.address:08X}',kind=x.mnemonic,
                                  target=f'{x.operands[0].imm:08X}',bytes=x.bytes.hex()))
            else:
                indirect.append(dict(site=f'{x.address:08X}',kind=x.mnemonic,operand=x.op_str,
                                     bytes=x.bytes.hex(), limit='CFG/class proof required; not automatically resolved'))
        result['functions'].append(dict(start=f'{a:08X}',end=f'{b:08X}',
            bytes=data.hex(),sha256=digest(data),linear_decode_complete=True,
            instructions=[elf.fmt(x) for x in ins],direct_edges=edges,indirect_sites=indirect,
            limit='Static full-FDE linear decode, not observed CFG execution or complete numerical translation'))
        text=f'{a:08X}'
        path=args.source_root/f'target/pseudoc/{text[:2]}/{text}.c'
        if path.exists():
            data=path.read_bytes()
            result['source_files'].append(dict(path=str(path.relative_to(args.source_root)),
                                              sha256=digest(data),bytes=len(data)))
        else:
            result['missing_sources'].append(str(path.relative_to(args.source_root)))
    result['numerical_blocks_not_translated']=[
        '05C65184..65344 /6598B..65A06 quaternion average trig/product and seed-refinement block',
        '05C66D23..66F74 full weighted metadata mixing/reduction',
        '0423AEC5..B6D4 full branch-local SMH field initialization',
        '0899F6F0..089A00DC SIMD recompute/remap',
        '089A0FB0..14AE primary quaternion candidate/sign/half interpolation',
        '089A1A48..277B complete secondary SIMD and final interleaved packing']
    result['independent_review'] = dict(route='Reviewer-Claude, original ELF read-only, author Codex family',
        confirmed=['mode7 request ABI and unit widths','O4 before R initialization',
                   'distinct218 SMH vs1D0 packer rows','class2 FP operand order',
                   '110 store before retain/drop','queued vs synchronous stream pump and waits'],
        corrections_joined=['early distance abort versus late partial numeric abort',
            'zero packed-row success arm','equal handles skip retain/drop; invalid new stays stored',
            'per-row snapshot clear/test/publish/copy and overflow retry',
            'A150 unbounded catalogue selector vs six-bounded parent',
            'ring miss detach policy0','rejected ring pop discarded',
            'stream owner10 is u32; inherited lookup miss dereferences null',
            'LEA address D+2C8 comparison','FFF8 masks wrap at16bits',
            '1.0/FLT_MIN/indexed-source raw constant pins'],
        limit='Review confirms selected source facts, not complete numerical implementation or wait progress')
    result['counts']={k:len(result[k]) for k in ['contract_spans','sites','relocations','functions','source_files','missing_sources']}
    result['counts']['unaligned_requested_contract_boundaries']=sum(not x['requested_boundaries_aligned'] for x in result['contract_spans'])
    result['counts']['unaligned_requested_sites']=sum(not x['request_aligned'] for x in result['sites'])
    with (out/'names.tsv').open('w',encoding='utf-8',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n')
        w.writerow(['va','name','kind','comment'])
        for va,name in NAMES.items():
            w.writerow([va,name,'function','Proposed role alias; preserve meaningful existing name. Static t_fd631219. See exact product/consumer and false gates in native-world-smh-source-recipe.'])
    result['canonical_files_sha256']={p.name:digest(p.read_bytes().replace(b'\r\n',b'\n'))
        for p in (out/'README.md',out/'contracts.tsv',out/'names.tsv',out/'reproduce.py')}
    (out/'evidence.json').write_text(json.dumps(result,indent=2,allow_nan=False)+'\n',encoding='utf-8')
    print(json.dumps(dict(counts=result['counts'],gate=result['gate']),indent=2))


if __name__=='__main__':
    main()
