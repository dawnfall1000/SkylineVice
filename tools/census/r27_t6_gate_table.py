"""Join deferred renderer evidence and verify the r27 shared cut without running the PE."""

import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import re
import struct

import pefile

from r25_c7_gate_table import FIELDS, ROOT, RECORDER, OWNER, read_tsv
from r26_s6_gate_table import MARKER, PMT, log_lines

SOURCE = ('Pair g5 deferred_normalized_native and deferred_raw_native by group in raw .log.err; '
          'need TID, ELF return, DCB-12610h, TLS[-28h], active epoch/bank/generation, '
          'and all ordered header/+8/+10 triples in both spans (captured=count, no unreadable). '
          'Identify the raw list writer and native root through the same address range.')
STOCK_SITES = {
    0x236BE: (0x2DDBC,), 0x23B96: (0x3E5DB,), 0x2374A: (0x381BB, 0x38443),
    0x22F2F: (0x22F2F,), 0x31959: (0x31959,), 0x23727: (0x23739, 0x23FDF),
    0x4155D: (0x3E5DB,), 0x11F7771: (0x11F7771,), 0x11F7998: (0xAF115,),
}


def elf_bytes(path, windows):
    with path.open('rb') as f:
        h = f.read(64)
        assert h[:6] == b'\x7fELF\x02\x01'
        phoff = struct.unpack_from('<Q', h, 32)[0]
        entsize, count = struct.unpack_from('<HH', h, 54)
        f.seek(phoff)
        segs = [struct.unpack_from('<IIQQQQQQ', f.read(entsize)) for _ in range(count)]
        output = {}
        for site, size in windows.items():
            offset = next(off + site - va for typ, _, off, va, _, disk, _, _ in segs
                          if typ == 1 and va <= site and site + size <= va + disk)
            f.seek(offset)
            output[site] = f.read(size)
    return output


def main(repo, staged_pe):
    target = repo / 'target'
    census = target / 'census'
    report = target / 'rendermap/menu-x1/report'
    log = target / 'ps5-menu-r26-witness.log'
    hits = []
    for path in (log, log.with_suffix('.log.err')):
        for n, line in log_lines(path):
            m = MARKER.match(line)
            if m and '%' not in m[3]:
                hits.append((path.name, n, *m.groups()))
    counts = Counter(tag for _, _, _, tag, _ in hits)
    print(f'Executed r26 g5 markers: {dict(counts)}')
    actual = {tag: f'{path}:{n} {body.strip()}' for path, n, _, tag, body in hits}
    print(*actual.values(), sep='\n')

    report_rows = {int(r['producer_va'], 16): r for r in read_tsv(report / 'producer-first-hit.tsv')}
    tree = read_tsv(census / 'menu-path-tree.tsv')
    pairs = read_tsv(census / 'menu-x1-indirect.tsv')
    assert len(pairs) == 131
    decoder_pairs = [r for r in pairs if r['caller'] == '000227E0' or r['target'] == '000227E0']
    print(f'Decoder caller/target pairs in p16 ledger: {len(decoder_pairs)}')
    boundary = read_tsv(report / 'boundary-hits.tsv')
    side = [r for r in boundary if '02CF6030@' in r['call_chain'] and '000227E0' in r['call_chain']]
    assert len(side) == 1, side
    assert any(r['producer_va'] == '011F7771' and '03CF16F0@' in r['call_chain'] for r in tree)
    worklist = {int(r['producer_va'], 16) for r in read_tsv(report / 'worklist.tsv')}
    assert {0x381BB, 0x38443, 0x3E5DB} <= worklist

    def stock(site):
        return '; '.join(f"menu-x1 producer-first-hit.tsv rank {report_rows[a]['rank']} {a:08X}"
                         for a in STOCK_SITES[site])

    def own(root, site, function, kind, owner, condition, evidence, status, note, observed=False):
        return dict(zip(FIELDS, ('t6', root, f'{site:08X}', function, kind, owner, condition,
                                 evidence, 'observed' if observed else 'static', status, note), strict=True))

    rows = []
    for row in read_tsv(census / 'r26-gates-s6.tsv'):
        if row['root'] not in (ROOT, PMT):
            continue  # t6 is not the r26 shader-constant/visibility audit.
        row['pkg'] = 't6'
        site = int(row['site_elf'], 16)
        if site in STOCK_SITES:
            evidence = stock(site)
            if row['function'].startswith('Typed deferred op') or site == 0x23727:
                evidence += ' (handler selection inferred from the stock sampled endpoint; no live operands)'
            row['stock_evidence'] = evidence
            row['observed_or_static'] = 'observed'
        if row['function'] == 'Regular renderer input gate':
            row['stock_evidence'] = actual['deferred_frame_input']
            row['note'] = actual['deferred_frame_binding'] + '; RCX gate is not ctx; null ctx is not ownership.'
        elif row['stock_evidence'].startswith('Original r25'):
            row['stock_evidence'] = 'Static ELF path and r26 g5 witness: no executed marker for this path'
        if row['fix_status'] == 'open':
            for previous in ('Native deferred_normalized_native: TID, DCB-12610h, TLS and TLS ctx, '
                             'ELF caller, ordered 24-byte R15 records (header, +8 selector, +10 backing). '
                             'Join first raw writer and resource lifetime; do not infer operands from an endpoint.',
                             'Witness DEFERRED_NORMALIZED at 00022DF0: TID, [RBX+78]-12610h, '
                             'return [RBP+8], R11D count, ordered 24-byte records at R15 '
                             '(header,+8 qword selector/length,+10 qword backing/address); '
                             'join to first raw record writer, not to an AGC PLT site.'):
                row['note'] = row['note'].replace(previous, SOURCE)
        rows.append(row)

    rows.extend([
        own(ROOT, 0x22DF0, 'Null captured frame context', 'owner-refusal', RECORDER,
            'FrameIdentity captured ctx=0; any nonzero deferred ctx fails this generation',
            actual['deferred_frame_binding'], 'open',
            'At first nonempty ingress capture successful frame b/e, pre/post TLS ctx publication, '
            'same-thread ctx and DCB, exact owning epoch/bank/generation and submit/retire. Do not bind a late live value to epoch 0 by inference.', True),
        own(ROOT, 0x8521F70, 'Stock finalize entry', 'guarded', 'current attach PE preflight',
            'Stock finalize entry is UD2 on this profile; regular frame end takes separate native path',
            'Original 554889e5; default attached 0f0b9090', 'open',
            'For a reached bypass obtain caller PC/TID, title ctx, ctx+1E690 and pending submit ownership before changing the guard.'),
        own(ROOT, 0x11F7255, 'Rollover grouped drain', 'guarded', OWNER,
            'Sorted adjacent record header>>30 changes; call shared normalizer for prior group',
            'ELF 011F721E..011F7260 compare and loop', 'open', SOURCE + ' Return 011F725A.'),
        own(ROOT, 0x11F7282, 'Rollover final group drain', 'guarded', OWNER,
            'Nonempty final group (including single record); caller owns pending count clear',
            'ELF 011F72xx final call returns to count store at 011F7287', 'open', SOURCE + ' Return 011F7287.'),
        own(ROOT, 0x11F7771, 'Rollover command-span submit', 'uncovered', 'stock 000B44E0',
            'Nonempty command span reaches its legacy queue submit after the drain; independent of typed op',
            stock(0x11F7771) + '; boundary sample 1197093 exact outer scheduler chain', 'open',
            'Capture rollover return PC, ctx and selected span, native command owner, deferred label/sequence and actual queue/fence retirement before replacing the submit.', True),
        own(ROOT, 0x11F7998, 'Rollover allocate/link next command block', 'uncovered', 'stock 03DA6050 / 000AF000',
            'Rollover links another legacy command span and publishes cursor at ctx+12650h',
            stock(0x11F7998) + '; boundary sample 1197094 contains saved return 011F799D', 'open',
            'Capture previous and next spans, allocator owner, publish/retire ordering and any actual post-rollover consumers; CPU rejoin not sufficient.', True),
        own(ROOT, 0x4155D, 'Typed op 1 follow-on pattern fill', 'guarded', OWNER,
            'Nested 02CF6030 -> 031DD2E0 remains behind the typed dispatch gate',
            f"menu-x1 boundary-hits.tsv {side[0]['chain_id']} {side[0]['call_chain']}; ELF actual call 0004155D", 'open',
            SOURCE + ' At this arm capture dword pattern, component count/mask, exact destination range and whether bytes are only console metadata.', True),
    ])

    proposals = {
        0x22861: ('DeferredDecoderSaveRawRecordCount', 'Saves incoming EDX count at [RBX+40h]. Witness source on nonempty group only.'),
        0x22886: ('DeferredDecoderSaveRawRecordSpan', 'Saves incoming RSI list at [RBX+410h]. Pre-normalization list is not proof of the producer that wrote it.'),
        0x11F7282: ('DrainLastRolloverDeferredGroup', 'Calls 000227E0 for the final sorted group; 011F7287 clears the owning context pending count.'),
        0x4155D: ('EmitDeferredOp1PatternFill', 'Calls 02CF6030, with stock dispatch via 031DD2E0 in menu-x1 sample 1200307; 00041561 is the final byte of the call, not an instruction head.'),
    }
    cuts = {0x22DF0: 'c4e279230d0727c709', 0x22861: '48895340', 0x22886: '4889b310040000',
            0x8521F70: '554889e5', 0x11F7282: 'e859b5e2fe', 0x4155D: 'e8ce4acb02',
            0x11F7771: 'e86acdebfe', 0x11F7998: 'e8b3e6ba02'}
    table = 0x9D4F178
    windows = {site: len(raw) // 2 for site, raw in cuts.items()}
    windows[table] = 28
    code = elf_bytes(repo / '_decomp/ps5-retail/eboot.elf', windows)
    assert all(code[site].hex() == raw for site, raw in cuts.items())
    assert [table + d for d in struct.unpack('<7i', code[table])] == [
        0x236BE, 0x23B96, 0x23A54, 0x23AE4, 0x2374A, 0x23C01, 0x23F08]
    with pefile.PE(str(staged_pe), fast_load=True) as pe:
        base = 0x10000
        for site in (0x22861, 0x22886, 0x11F7282, 0x4155D, 0x11F7771, 0x11F7998):
            assert pe.get_data(site + base, windows[site]) == code[site]
        assert pe.get_data(0x8521F70 + base, 4) == bytes.fromhex('0f0b9090')
        rva = 0x22DF0 + base
        jmp = pe.get_data(rva, 5)
        assert jmp[0] == 0xE9
        thunk = rva + 5 + struct.unpack_from('<i', jmp, 1)[0]
        args = bytes.fromhex('488b73784c89fa4c8b9c2400020000418b0b4c8b45084989d9')
        assert pe.get_data(thunk, 384).count(args) == 1
    print(f'ELF offsets, all seven typed handlers and PE witness ABI (thunk RVA {thunk:08X}) verified')

    with (census / 'r27-gates-t6.tsv').open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=FIELDS, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)
    queue = {'package': 'r27-t6', 'items': [
        dict(elf_va=f'{site:08X}', name=name, comment=note, expected_elf_head_hex=code[site].hex())
        for site, (name, note) in proposals.items()
    ]}
    (target / 'ida-queue-r27-t6.json').write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8')
    print(f'{len(rows)} rows; {dict(sorted(Counter((r["kind"], r["fix_status"]) for r in rows).items()))}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('main_repo', type=Path)
    parser.add_argument('staged_pe', type=Path)
    opts = parser.parse_args()
    main(opts.main_repo, opts.staged_pe)
