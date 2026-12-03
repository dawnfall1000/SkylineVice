#!/usr/bin/env python3
"""Join t8's inherited memory ledgers to r26's actual and caller-qualified hits.

Input is the recorded stock menu and r26 witness run, plus a freshly attached
PE. No debugger, guest execution, fixture, or write to an IDA database.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
from collections import Counter, defaultdict
from pathlib import Path
import runpy
import struct

HERE = Path(__file__).resolve().parent
SHARED = runpy.run_path(str(HERE / 'r26_s4_gate_audit.py'))
Elf, pe_reader, load_log, read_tsv = (SHARED[k] for k in ('Elf', 'pe_reader', 'load_log', 'read_tsv'))
PE_DELTA = 0x10000


def marker_fields(line):
    return dict(word.split('=', 1) for word in line.split()[1:] if '=' in word)


def direct_call(elf, site, target):
    data = elf.read(site, 5)
    assert data and data[0] == 0xE8 and site + 5 + struct.unpack_from('<i', data, 1)[0] == target, hex(site)
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('attached_pe', type=Path)
    args = parser.parse_args()
    target = args.root / 'target'
    census = target / 'census'
    elf = Elf(args.root / '_decomp/ps5-retail/eboot.elf')
    pe = pe_reader(args.attached_pe)
    for site in (0x014C9BB4, 0x01BC71C0, 0x01BC7E10, 0x01BCBCD8, 0x06480424):
        assert pe(site, 1) == b'\xe9' and elf.read(site, 1) != b'\xe9', f'missing cut {site:08X}'
    for site in (0x014CA5DB, 0x0135E49C):
        assert elf.read(site, 2) == pe(site, 2) == b'\xcd\x41'
    for site, callee in ((0x0386A7B4, 0x01BC71C0), (0x01BC70DF, 0x01BC71C0),
                         (0x0184DDFE, 0x01BCBCD0), (0x025D59FD, 0x01BCB3A0)):
        assert pe(site, 5) == direct_call(elf, site, callee)
    width_load = elf.read(0x064803B6, 8)
    assert width_load[:4] == b'\xc5\xfa\x7e\x05' and 0x064803BE + struct.unpack_from('<i', width_load, 4)[0] == 0x0BF02F94
    assert elf.read(0x0184DDB2, 4) == b'\x48\x89\x4d\xa8'

    report = target / 'rendermap/menu-x1/report'
    first_hit = {r['producer_va']: r for r in read_tsv(report / 'producer-first-hit.tsv')}
    worklist = {r['producer_va'] for r in read_tsv(report / 'worklist.tsv')}
    assert '0184DDFE' in first_hit and '0184DDFE' in worklist
    paths = read_tsv(census / 'menu-path-tree.tsv')
    factory_paths = [r for r in paths if r['producer_va'] == '014C9BB4']
    assert any('0532618E' in r['call_chain'] for r in factory_paths)
    color_paths = [r for r in paths if r['producer_va'] == '0386A7B4']
    assert {r['root'] for r in color_paths} == {'0449C360', '064B0F40'}
    boundary = read_tsv(report / 'boundary-hits.tsv')
    assert not any('0386A7B4' in r['call_chain'].upper() for r in boundary)  # leaf cut, not an import receipt

    stdout = load_log(target / 'ps5-menu-r26-witness.log')
    stderr = load_log(target / 'ps5-menu-r26-witness.log.err')
    witness_table = read_tsv(census / 'r25-witness-values-r26-witness.tsv')
    assert any(r['site_elf'] == '0184DDFE' and r['status'] == 'armed-silent' for r in witness_table)
    hits = defaultdict(list)
    for src, lines in (('.log', stdout), ('.log.err', stderr)):
        for lineno, line in lines:
            if not line.startswith('R25W '):
                continue
            fields = marker_fields(line)
            if 'site' in fields and 'tag' in fields and 'unreadable' not in fields:
                hits[fields['site'], fields['tag']].append((f'{src}:{lineno}', fields))

    def hit(va, tag):
        rows = hits[va, tag]
        assert len(rows) == 1, (va, tag, len(rows))
        return rows[0]

    assert not hits['0184DDFE', 'borrowed_owner_frame_texture']
    assert not hits['0184DE42', 'aux_color_view_0184DE42']
    color_site, color = hit('0386A7B4', 'aux_color_view_0386A7B4')
    color_ret, color_out = hit('0386A7B4', 'aux_color_view_0386A7B4_ret')
    assert color['tid'] == color_out['tid'] and int(color_out['rax'], 16) != 0
    assert not hits['0386A7B9', 'texfamily_stock_return']
    assert not any('texfamily(4):' in line for _, line in stderr)
    defer_at, deferred = hit('01BC70E4', 'texfamily_view_stock_reason')
    defer_stock_at, defer_stock = hit('01BC70E4', 'texfamily_stock_return')
    alias_at, alias = hit('01BC8981', 'resource_primitive_caller')
    assert deferred['reason'] == 'deferred-backing' and defer_stock['caller_admitted'] == '1'
    assert int(deferred['backing'], 16) == int(alias['rdi'], 16) != int(color['rdi'], 16)
    state_at, state = hit('025D5A02', 'texfamily_state_block_gate')
    aux_state_at, aux_state = hit('014C9CA6', 'texfamily_state_block_gate')
    assert aux_state['freelist_0E3B51E0'] == state['freelist_0E3B51E0'] and int(aux_state['receiver'], 16) != 0
    struct_guard_at, struct_guard = hit('014CA5DB', 'pool_empty_or_pop_guard')
    raw_at, raw = hit('025D3512', 'resource_primitive_caller')
    raw_guard_at, raw_guard = hit('0135E49C', 'pool_empty_or_pop_guard')
    assert int(state['freelist_0E3B51E0'], 16) != 0 and int(state['receiver'], 16) != 0
    assert int(state['receiver'], 16) == int(struct_guard['rsi'], 16) == int(raw['rdi'], 16) == int(raw_guard['rsi'], 16)
    survey = read_tsv(target / 'ps5-survey-r26-witness.tsv')
    guards = {int(r['elf VA'], 16): r for r in survey if r['kind'] == 'int41'}
    assert (guards[0x014CA5DB]['count'], guards[0x0135E49C]['count']) == ('3', '1')
    assert int(guards[0x014CA5DB]['first caller'], 16) - 0x400000 == 0x000F1E63
    assert int(guards[0x0135E49C]['first caller'], 16) - 0x400000 == 0x0135DC7E

    staging = hits['014C9BB4', 'resource_primitive_caller']
    rejoin_at, rejoin = hit('014C9BB4', 'resource_primitive_caller_ret')
    accepted = int(rejoin['factory_return'], 16) - PE_DELTA
    assert accepted == 0x0424AA4A and int(rejoin['rax'], 16) & 0xFF == 1 and int(rejoin['aux_slot'], 16) == 0
    shapes = {0x0424AA4A: (1, 0x38), 0x0401538F: (0x20000, 4), 0x0532618E: (0x800, 0x5C)}
    assert Counter(int(fields['factory_return'], 16) - PE_DELTA for _, fields in staging) == Counter(
        {0x0424AA4A: 1, 0x0401538F: 1, 0x0532618E: 2})

    rows = []
    recorded = {site for site, _ in hits}
    by_site = defaultdict(list)
    for site, tag in hits:
        by_site[site].extend(line for line, _ in hits[site, tag])
    for pkg in ('s4', 's11'):
        for row in read_tsv(census / f'r26-gates-{pkg}.tsv'):
            site = row['site_elf']
            row['pkg'] = 't8'
            row['note'] += f' Inherited from {pkg}.'
            if row['fix_status'] == 'open' and site in recorded:
                row['note'] += ' A shared-site r26 marker is not a caller-qualified receipt: ' + ', '.join(by_site[site][:6]) + '.'
            if site in ('0386A7B4', '025D59FD', '014CA5DB', '0135E49C'):
                # Superseded below with caller-qualified conclusions.
                continue
            if site == '014C9CA1':
                row['stock_evidence'] += f'; direct r26-witness{aux_state_at}'
                row['note'] += ' New witness confirms nonnull receiver and initialized CPU freelist at this exact return.'
            if site in ('0184DDFE', '0184DE42'):
                row['condition'] = 'Fresh tag-zero texture with zero seed pair and live nonzero placement span; view needs same native backing and compatible format.'
                row['note'] += (' No r26 hit. Dynamic cfg+18 is a dword size at [RBP-84] zero-extended into the qword at 0184DDB2; '
                                'fixed reads [0BF189F0]. Need fixed bit, handle/cfg and selected view format, lease generation and actual consumer/retire receipt.')
            if site in ('014CC721', '03C58288', '0394FC19', '0394FC6F'):
                row['kind'] = 'native'
                row['condition'] = 'Shared factory owner installed; logical range must fit the actual device max_storage_buffer_range.'
                row['note'] = ('Armed-silent at this caller; no confirmed owner refusal. Need exact EDI count, '
                               'root stride, planner outcome and device max_storage_buffer_range (owner checks <=, not a hardcoded 2^27). '
                               f'Inherited from {pkg}.')
            if site in ('041FDD03', '041FDD58', '041FDD95'):
                row['stock_evidence'] += '; r26-witness.log.err:1598,1600,1602,1604'
                row['note'] += ' Depth/storage reader contract coordinated by t9.'
            if site in ('01BC668C', '01BC975D', '029A22F8', '029A23FB', '029A24B8', '029A250F', '029A256A', '029A25EE', '029A2642'):
                row['note'] += ' TAA/keyed branches also covered by t10/t9 where applicable; CPU pointer/AL does not prove a native binding.'
            rows.append(row)

    def add(root, site, function, kind, owner, condition, evidence, status, note, observed='observed'):
        rows.append(dict(pkg='t8', root=root, site_elf=f'{site:08X}', function=function, kind=kind,
                         owner=owner, condition=condition, stock_evidence=evidence,
                         observed_or_static=observed, fix_status=status, note=note))

    misc = 'prim/startup_prim_misc.rs:655,710,720 / attach_ps5_prim_misc.py:48'
    for ret, (count, stride) in shapes.items():
        call = ret - 5
        direct_call(elf, call, 0x014C9990)
        seen = [(line, f) for line, f in staging if int(f['factory_return'], 16) - PE_DELTA == ret]
        assert all(int(f['count'], 16) == count for _, f in seen)
        matched = ret == accepted
        caller = f'{call:08X}'
        add(caller, 0x014C9BB4, f'Structured factory child from {caller}', 'native', misc,
            f'{count:#x} × {stride:#x} = {count * stride:#x} bytes; full view range starts at zero',
            'r26-witness' + ','.join(line for line, _ in seen) + (',' + rejoin_at if matched else '')
            + ('; menu-x1 producer-first-hit:014C9BB4 sample 305' if ret == 0x0532618E else ''),
            'closed' if matched else 'open',
            'AL=1 and zero aux+18 prove native continuation; 0424AA4E writes root to 0B3F2A40.' if matched else
            'Existing shared native path; no refusal seen, but the return breakpoint cleared on the first instance. '
            'Capture matched parent + AL + aux+18 on rejoin, following root/view publication and backing generation.'
            + (' C08 publishes 0B3F3DC0 then invokes the owned 014CCAA0 view.' if ret == 0x0401538F else
               ' Two unseeded child calls; keep the initialized prefix empty and preserve rotating CPU owner.'))
    add('0386A690 key-zero colour arm', 0x0386A7B4, 'BuildAuxiliaryColorTargetView', 'native',
        'prim/startup_prim_texfamily.rs:1458,1953,2036 / attach_ps5_prim_texfamily.py',
        '01BC7E10 returned a nonnull backing; 01BC71C0 and caller return are admitted',
        f'r26-witness{color_site},{color_ret}; witness active in .log.err:{defer_at.split(":")[-1]}; menu-x1 census-observed:0386A7B4',
        'closed', 'Observed call returned nonnull, with no 0386A7B9 STOCK/reason or which=4 error in the enabled witness log. '
        'Native route inferred from installed entry and available outcomes, not an explicit token or driver receipt. '
        '0386A89A saves returned view and 0386A9AE drops the temporary backing ref. Do not equate 01BC70E4 with this return.')
    add('064801E0 C24 replay', 0x064803B6, 'LoadExtentForFirstScaledTarget', 'stock-safe',
        'original ELF / attach_ps5_row180_ph_g5.py:79',
        'VMOVQ reads two dwords from 0BF02F94 and VPSHUFLW packs the low halves',
        'ELF 064803B6–064803DE; stock census-observed:06480424; fresh checked PE C24 call detour',
        'closed', 'CPU extent materialization is stock-safe. Raw dwords and outer caller at 0386A7B4 were not captured; '
        'thus no C24-specific admission proof. C24 bridge requires outer return 064D829E; capture outer_rva=06490429 '
        'on a replay, or the C24 bridge receipt with descriptor widths.', 'static')
    add('0184DAF0 dynamic frame texture', 0x0184DDB2, 'SetResolvedPlacementSpan', 'stock-safe',
        'original ELF 0184DC18–2E and 0184DD98–DDB9',
        'When resolved address is nonzero, cfg+18 receives the checked allocation size; 0184DD9D skips constructor for null address',
        'ELF dataflow; menu-x1 producer-first-hit:0184DDFE sample 7956', 'closed',
        'The dynamic size at [RBP-84] is clamped to at least 0x10000 before request and loaded into ECX at 0184DD9F. '
        'This disproves a static zero-span assumption but does not prove a live placement lease or the fixed-arm global span.', 'static')
    add('01BC6FD0 multi-view', 0x01BC70DF, 'BuildDeferredAuxiliaryColorTargetView', 'owner-refusal',
        'prim/startup_prim_texfamily.rs:1011,1458,1963 / deferred placement owner',
        'Tag-2 deferred backing has live deferred slot and no native backing; replays tail 01BC7213 -> 08516FE0',
        f'r26-witness{defer_at},{defer_stock_at},{alias_at}; stock census-observed:01BC70DF', 'open',
        'Same backing then reaches 01BC8981; 01BC7104 publishes the indexed CPU view. Do not force immediate image over the '
        'deferred owner: need tag2 slot/placement generation, first attachment use and drain/retirement. Coordinate t9/t6.')
    add('row180 via 03A6DBD9 typed-grid', 0x025D59FD, 'InitializeGridBackingStateBlock', 'stock-safe',
        'prim/startup_prim_texfamily.rs:1994 / original ELF 01BCB3A0',
        'Nonzero CPU state freelist, one mip and slice; replay is distinct from the descriptor pool',
        f'r26-witness{state_at},{struct_guard_at}', 'closed',
        'Same receiver reaches 014CA5DB later; state-block allocation itself succeeded. Do not touch the state ID freelist to address descriptor exhaustion.')
    add('row180 via 03A6DBD9 typed-grid', 0x014CA5DB, 'StructuredViewDescriptorPoolEmpty', 'guarded',
        'prim/startup_prim_grid_roots.rs / t1', '025D5AF2 parent, 000F1E63 inner return',
        f'r26 survey x3 and witness{struct_guard_at}', 'open',
        't1 owns the shared primitive admission for this chain. Require native structured/grid allocation plus real alias publication on all three lanes, no skipped INT41 or follow-on stores through zero slot.')
    add('row180 via 03A6DBD9 keyed view', 0x0135E49C, 'RawViewDescriptorPoolEmpty', 'guarded',
        'prim/startup_prim_rawview.rs / t1', '025D3517 parent, 0135DC7E inner return',
        f'r26 survey x1 and witness{raw_at},{raw_guard_at}', 'open',
        't1 owns the shared keyed/raw admission for this chain. Require backing generation, exact range/role and downstream registry resolution; no post-skip AV counts as success.')

    keys = [(r['root'], r['site_elf'], r['function']) for r in rows]
    assert len(set(keys)) == len(keys)
    assert all(r['fix_status'] in ('closed', 'open') for r in rows)
    out = census / 'r27-gates-t8.tsv'
    with out.open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=rows[0].keys(), delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(sorted(rows, key=lambda r: (r['site_elf'], r['root'], r['function'])))
    assert len(read_tsv(out)) == len(rows)

    proposals = [
        (0x064803B6, 'LoadRetailScaledTargetExtent', 8,
         'Reads source dwords 0BF02F94/98, packs low 16-bit halves at 064803D9–DE; values are dynamic and not witnessed in r26.'),
        (0x0424AA45, 'CreateRetailSingleStructured56ByteRoot', 5,
         'Calls 014C9990(count=1,stride=0x38); r26 witness native AL=1, legacy aux+18 null. Result is stored to 0B3F2A40 at 0424AA4E.'),
        (0x0184DDB2, 'SetRetailFrameTextureResolvedPlacementSpan', 4,
         'Dynamic branch at 0184DD98 bypasses creation when resolved address is zero; stores the zero-extended size from [RBP-84] into cfg+18 before 0184DDFE; not observed in r26.'),
    ]
    (target / 'ida-queue-r27-t8.json').write_text(json.dumps({
        'package': 'r27-t8', 'elf_sha256': hashlib.sha256(elf.b).hexdigest(),
        'items': [{'elf_va': f'0x{site:08X}', 'name': name, 'expected_elf_head_hex': elf.read(site, size).hex(),
                   'comment': note} for site, name, size, note in proposals],
    }, indent=2) + '\n', encoding='utf-8')
    print(f'{len(rows)} rows; {len({r["site_elf"] for r in rows})} sites; {len(factory_paths)} structured factory stock paths')
    print(dict(sorted(Counter((r['kind'], r['fix_status']) for r in rows).items())))


if __name__ == '__main__':
    main()
