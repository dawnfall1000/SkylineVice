#!/usr/bin/env python3
"""Reconcile memory/keyed gate rows with caller-qualified r27 witnesses (offline)."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
from collections import Counter
from pathlib import Path
import runpy
import struct

HERE = Path(__file__).resolve().parent
SHARED = runpy.run_path(str(HERE / 'r27_t8_backings.py'))
Elf, pe_reader, load_log, read_tsv, direct_call, marker_fields = (
    SHARED[k] for k in ('Elf', 'pe_reader', 'load_log', 'read_tsv', 'direct_call', 'marker_fields'))
COLS = ('pkg root site_elf function kind owner condition stock_evidence '
        'observed_or_static fix_status note').split()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    p.add_argument('attached_pe', type=Path)
    args = p.parse_args()
    root = args.root / 'target'
    census = root / 'census'
    report = root / 'rendermap/menu-x1/report'
    elf = Elf(args.root / '_decomp/ps5-retail/eboot.elf')
    pe = pe_reader(args.attached_pe)
    for va in (0x014C9BB4, 0x01BC71C0, 0x01BCBCD8, 0x0386A690, 0x03868860):
        assert pe(va, 1) == b'\xe9' and elf.read(va, 1) != b'\xe9', f'missing cut {va:08X}'
    for va in (0x014CA5DB, 0x0135E49C):
        assert pe(va, 2) == elf.read(va, 2) == b'\xcd\x41'
    for va, callee in ((0x0184DDFE, 0x01BCBCD0), (0x0184DE42, 0x01BC71C0),
                       (0x041FDD03, 0x0386A690), (0x03005990, 0x01BCBCD0),
                       (0x01BC70DF, 0x01BC71C0), (0x0386A7B4, 0x01BC71C0)):
        assert pe(va, 5) == direct_call(elf, va, callee)
    for va in (0x009231B9, 0x06333AF6):
        ins = elf.read(va, 7)
        assert ins[:3] == b'\x48\x8b\x0d' and va + 7 + struct.unpack_from('<i', ins, 3)[0] == 0x0B9AABA8
        assert pe(va, 7) == ins

    leaves = {r['producer_va'] for r in read_tsv(report / 'producer-first-hit.tsv')}
    worklist = {r['producer_va'] for r in read_tsv(report / 'worklist.tsv')}
    assert {'0184DDFE', '014CC721', '03C58288', '0394FC19', '0394FC6F'} <= leaves & worklist
    paths = read_tsv(census / 'menu-path-tree.tsv')
    assert any('0532618E' in r['call_chain'] for r in paths if r['producer_va'] == '014C9BB4')

    names = ('ps5-menu-r27-witness.log', 'ps5-menu-r27-witness.log.err')
    logs = dict(zip(names, ([line for _, line in load_log(root / name)] for name in names)))

    def hits(name, site, tag):
        return [(i, f) for i, line in enumerate(logs[name], 1) if line.startswith('R25W ')
                and (f := marker_fields(line)).get('site') == site and f.get('tag') == tag]

    def ev(name, items):
        return f'{name}:' + ','.join(str(i) for i, _ in items)

    shapes = {'0424AA45': (1, 0x38, 1), '0401538A': (0x20000, 4, 1), '05326189': (0x800, 0x5C, 2)}
    incoming, outgoing = (hits(names[0], '014C9BB4', 'resource_primitive_caller' + suffix)
                          for suffix in ('', '_ret'))
    assert len(incoming) == len(outgoing) == 4
    receipts = {r: [] for r in shapes}
    for call, ret in zip(incoming, outgoing):
        c, r = call[1], ret[1]
        ident = (c['tid'], c['hit'], c['factory_return'])
        assert ident == (r['tid'], r['hit'], r['factory_return'])
        site = f'{int(c["factory_return"], 16) - 0x10000 - 5:08X}'
        count, stride, _ = shapes[site]
        assert (int(c['root_count'], 16), int(c['stride_word'], 16) & 0xFFF) == (count, stride)
        assert int(c['first'], 16) == int(c['kind'], 16) == int(r['aux_slot'], 16) == 0
        assert int(r['rax'], 16) & 255 == 1 and int(c['count'], 16) == count
        receipts[site].extend((call, ret))
    assert {site: len(rs) for site, rs in receipts.items()} == {site: n * 2 for site, (_, _, n) in shapes.items()}

    depth_calls = hits(names[0], '041FDD03', 'keyedtarget_storage_depth_caller')
    depth_ret = hits(names[0], '041FDD03', 'keyedtarget_storage_depth_caller_ret')
    assert len(depth_calls) == len(depth_ret) == 1
    assert int(depth_calls[0][1]['rdi'], 16) == 0x550046 and int(depth_calls[0][1]['s0'], 16) == 0xc8
    assert int(depth_ret[0][1]['rax'], 16)
    assert not any('keyedtarget texture for caller 0x041fdd08 left stock' in line.lower() for line in logs[names[1]])
    deferred = hits(names[1], '01BC70E4', 'texfamily_view_stock_reason')
    multi = hits(names[0], '01BC8981', 'resource_primitive_caller')
    assert len(deferred) == len(multi) == 1
    assert deferred[0][1]['reason'] == 'deferred-backing'
    assert int(deferred[0][1]['backing'], 16) == int(multi[0][1]['rdi'], 16)
    color = hits(names[0], '0386A7B4', 'aux_color_view_0386A7B4')
    assert len(color) == 1 and int(color[0][1]['outer_rva'], 16) - 0x10000 == 0x02751B59

    observed = read_tsv(census / 'r25-witness-values-r27-witness.tsv')
    def silent(site, tag):
        for row in observed:
            if row['site_elf'] == site and row['tag'] == tag:
                assert 'armed-silent' in row.values(), row
                return 'r25-witness-values-r27-witness.tsv: armed-silent '
        raise ValueError(f'No witness row {site} {tag}')

    rows = read_tsv(census / 'r27-gates-t8.tsv') + read_tsv(census / 'r27-gates-t9.tsv')
    for r in rows:
        site, role = r['site_elf'], r['root']
        r['pkg'] = 'u10'
        if site == '014C9BB4' and role in receipts:
            count, stride, _ = shapes[role]
            r.update(kind='native', fix_status='closed', observed_or_static='observed',
                     condition=f'{count:#x} × {stride:#x}, full zero-based structured range',
                     stock_evidence=ev(names[0], receipts[role]),
                     note=f'Caller-qualified AL=1, legacy aux+0x18=0. Existing shared owner served {role}; CPU root/view registration only, not a GPU consumption receipt.')
        elif site in {'014CC721', '03C58288', '0394FC19', '0394FC6F'}:
            r['note'] += ' R27: ' + silent(site, 'prim_misc_aux_caller') + 'at the exact producer; these are not the four 014C9BB4 hits.'
        elif site in {'0184DDFE', '0184DE42'}:
            tag = 'borrowed_owner_frame_texture' if site == '0184DDFE' else 'aux_color_view_0184DE42'
            r['note'] += ' R27: ' + silent(site, tag) + 'on this branch. Exclusive lease now follows the native image through its last Arc; require publish/drop generation, fixed vs handle-backed cfg, and first consuming view/submit before closing the live gate.'
        elif site in {'03005990', '03005995'}:
            r['note'] += ' R27: ' + silent('03005990', 'borrowed_page_texture') + 'at the exact caller. The cached mode/format layout and upload receipt remain missing.'
        elif site in {'041FDD03', '041FDD08'}:
            r.update(kind='native', fix_status='closed', observed_or_static='observed',
                     stock_evidence=ev(names[0], depth_calls + depth_ret),
                     note='R27-t9 recipe served the witnessed key/flags without a logged owner refusal (inferred from allowed outputs, not the wrapper return alone). New keyed_depth_publish records successful registration. GPU access via B3F46E8 is a separate open row.')
        elif site in {'041FDD58', '041FDD95', '041FDD5D', '041FDD9A'}:
            r.update(kind='stock-safe', fix_status='closed', observed_or_static='observed',
                     note='Stock CPU planner enqueue only (R27 trace at returns 041FDD5D/9A); 041FDD9A reason=deferred-backing. Classifies enqueue, not drain nor a shader read receipt. B3F46E8 remains open.')
        elif site in {'01BC70DF', '01BC70E4', '01BC86A9', '01BC8981'}:
            r.update(fix_status='open', stock_evidence=ev(names[1], deferred) + '; ' + ev(names[0], multi),
                     note='R27 matches deferred backing 0x1016336880 between 01BC70DF and 01BC8981; the 3 keyedextra_publish receipts are other callers/backings. Need exact parent return, tag-2 slot, placement generation and native drain/view receipt, first use and last use. No immediate allocation over queued state.')
        elif site == '0386A7B4':
            r['note'] += ' R27 outer PE RVA 02761B59 = ELF 02751B59, not C24 outer 06490429. No positive C24 admission inference.'
        elif site in {'014CA5DB', '0135E49C'} and role.startswith('row180 via 03A6DBD9'):
            r['note'] += ' R27 these traps were armed-silent and the three G5 record makers ran; do not infer general fallback closure or GPU use without corresponding raw/structured generation receipts.'
        elif site == '009231B9/06333AF6':
            r['note'] += ' R27 had no direct probe at either site. New guarded probes capture packed semantic, receiver, alias and backing; join those to the pass/technique, stage opcode, subresource and depth writer/last use.'

    for site, expected in {'02750F30': 0x000F000E, '02751001': 0x00110010, '038648A5': 0x006E0025}.items():
        entries = hits(names[1], site, 'keyedextra_publish')
        assert len(entries) == 1 and int(entries[0][1]['key'], 16) == expected and entries[0][1]['backing'] != '0x0'
        assert logs[names[1]][entries[0][0] - 1].endswith(' published')
        rows.append(dict(zip(COLS, ('u10', '03868860 keyedextra', f'{int(site, 16)-5:08X}',
            'PublishKeyedSampledTextureBacking', 'native', 'prim/startup_prim_keyedextra.rs',
            f'caller return {site}, key {expected:#x}', ev(names[1], entries), 'observed', 'closed',
            'Native backing registration confirmed, not a deferred-view drain nor GPU last use.'))))

    # Keep one row per distinct scope/function; r27 t8/t9 intentionally overlap.
    unique = list({tuple(row[k] for k in COLS): row for row in rows}.values())
    with (census / 'r28-gates-u10.tsv').open('w', encoding='utf-8', newline='') as fh:
        wr = csv.DictWriter(fh, COLS, delimiter='\t', lineterminator='\n')
        wr.writeheader()
        wr.writerows(unique)
    queue = (
        (0x009231B9, 'BindKeyedDepthSampledAliasInRendererSlots', 7, 'CPU load of 0B9AABA8; packed semantic from 0B3F46E8; receiver R14. No GPU access inferred.'),
        (0x06333AF6, 'BindKeyedDepthSampledAliasInPassSlots', 7, 'Same sampled alias and semantic slot as 009231B9; receiver RBX. No GPU access inferred.'),
        (0x041FDD03, 'CreateKeyedReadableDepthTargetForRendererSlots', 5, 'R27 key 00550046 and flags C8; call returns wrapper; first 01BCA490 alias publishes to 0B9AABA8. Stage access remains unobserved.'),
        (0x0184DDFE, 'CreateBorrowedOwnerFrameTextureBacking', 5, 'Fixed and resolved-owner placement paths share 01BCBCD0; cfg+18 is span, not upload bytes. R27 probe armed-silent.'),
    )
    (root / 'ida-queue-r28-u10.json').write_text(json.dumps({
        'package': 'r28-u10', 'elf_sha256': hashlib.sha256(elf.b).hexdigest(),
        'items': [{'elf_va': f'0x{va:08X}', 'name': name, 'expected_elf_head_hex': elf.read(va, size).hex(),
                   'comment': note} for va, name, size, note in queue],
    }, indent=2) + '\n', encoding='utf-8')
    print(f'{len(unique)} rows; {dict(sorted(Counter((r["kind"], r["fix_status"]) for r in unique).items()))}')


if __name__ == '__main__':
    main()
