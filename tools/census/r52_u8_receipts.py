#!/usr/bin/env python3
"""Join r52-u8 stock registration, IDA walk and stage-byte evidence (offline)."""

import argparse
import csv
import hashlib
import json
from collections import Counter, defaultdict
from pathlib import Path
import struct
import subprocess
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
import pefile

FIELDS = ('pkg root site_elf function kind owner condition stock_evidence '
          'observed_or_static fix_status note').split()


def load_json(directory, stem):
    return json.loads((directory / f'{stem}.json').read_text(encoding='utf-8'))


def read_tsv(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        return list(csv.DictReader(stream, delimiter='\t'))


def dump_tsv(path, fields, rows):
    with path.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)


def main():
    cmd = argparse.ArgumentParser(description=__doc__)
    cmd.add_argument('repo', type=Path, help='evidence repo root (with ignored target and stock ELF)')
    cmd.add_argument('walk', type=Path, help='private IDA census output directory')
    cmd.add_argument('out', type=Path, help='output directory, containing census/ or writable')
    args = cmd.parse_args()
    root = args.repo
    elf = root / '_decomp/ps5-retail/eboot.elf'
    stock = root / 'target/ps5-boot-current/retail.exe'
    stage = root / 'target/ps5-boot-native-menu-r49-witness/retail.exe'
    assert hashlib.file_digest(stock.open('rb'), 'sha256').hexdigest() == 'f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4'
    assert hashlib.file_digest(stage.open('rb'), 'sha256').hexdigest() == '19c1374f4e1e56dc94cd19552916b9b59d4f99bbe1480f2ee87584e9ba664dc2'
    output = subprocess.check_output([sys.executable, '-B', str(Path(__file__).with_name('r52_u8_sched_rows.py')),
                                      str(elf), '--stock-pe', str(stock), '--pe', str(stage)], text=True)
    lines = output.splitlines()
    regs = list(csv.DictReader(lines[:33], delimiter='\t'))
    assert [int(r['row']) for r in regs] == list(range(221, 253))
    assert len({r['hash'] for r in regs}) == len(regs)
    print('\n'.join(lines[33:]))
    boundary = load_json(args.walk, 'static_boundary')
    producers = load_json(args.walk, 'static_producers')
    indirect = load_json(args.walk, 'static_indirect')
    assert not boundary['direct_target_gaps'] and not any(r['depth_cut'] for r in boundary['root_stats'].values())
    assert boundary['elf_sha'] == '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
    assert len(boundary['root_stats']) == 33
    assert {r['callback_elf'] for r in regs} == {k.split(':')[1] for k in boundary['root_stats']} - {'0472CCC0'}
    official = read_tsv(root / 'target/census/r24-gates-master.tsv')
    z2 = [r for r in official if r['pkg'] == 'z2']
    assert len(z2) == 117
    r49 = read_tsv(root / 'target/census/r25-witness-values-r49-witness.tsv')
    seen_252 = {r['site_elf']: r for r in r49 if r['pkg'] == 'y4' and r['site_elf'] in {'0852FE10', '0852FEF2', '08530BEA'}}
    assert len(seen_252) == 3 and all('armed-silent' in r.values() for r in seen_252.values())
    stock_pe = pefile.PE(str(stock), fast_load=True)
    staged_pe = pefile.PE(str(stage), fast_load=True)
    staged_pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY['IMAGE_DIRECTORY_ENTRY_IMPORT']])
    [arena] = [dll for dll in staged_pe.DIRECTORY_ENTRY_IMPORT if dll.dll.lower() == b'skylinevice_arena.dll']
    iats = {imp.address - staged_pe.OPTIONAL_HEADER.ImageBase: imp.name for imp in arena.imports}
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    entry_calls = {
        0x0852FE10: b'skylinevice_begin_viewlists',
        0x0852FEF2: b'skylinevice_place_transient_slot',
        0x08530BEA: b'skylinevice_finish_viewlists',
        0x0852FABE: b'skylinevice_invalidate_viewlists',
        0x0852FAC6: b'skylinevice_reset_transient_placement',
        0x014C9BB4: b'skylinevice_prim_misc_bind_structured_factory',
        0x014C9F40: b'skylinevice_prim_misc_bind_view',
        0x002F272C: b'skylinevice_prim_misc_retire',
        0x011F7180: b'skylinevice_command_span',
        0x00022DF0: b'skylinevice_reader_deferred_ranges',
        0x0158DA20: b'skylinevice_cmd_recorder_guard',
    }
    for va, name in entry_calls.items():
        rva = va + 0x10000
        head = staged_pe.get_data(rva, 5)
        assert head[0] == 0xE9
        dest = rva + 5 + struct.unpack_from('<i', head, 1)[0]
        code = staged_pe.get_data(dest, 0x200)
        call = next(ins for ins in decoder.disasm(code, dest) if ins.bytes[:2] == b'\xff\x15')
        iat = call.address + call.size + struct.unpack_from('<i', call.bytes, 2)[0]
        assert iats[iat] == name, (hex(va), iats[iat], name)
    print(f'{len(entry_calls)} staged detours verified to exact arena IAT symbols')
    path_by_root = defaultdict(list)
    for p in producers:
        for k, path in p['paths'].items():
            path_by_root[k].append((p, path))

    def pe_head(pe, site, n=5):
        return pe.get_data(int(site, 16) + 0x10000, n).hex()

    def evidence(site):
        return f'baseline PE {pe_head(stock_pe, site)}; r49 PE {pe_head(staged_pe, site)}'

    # These are entry/producer gates, not a relabeling of each downstream console sink
    # as a unique new port. The raw graph keeps all other sinks/paths for attribution.
    specific = {
        '014C97A0': ('Buffer root / paired metadata record', 'native candidate', 'prim_misc at 014C9BB4', 'count/stride/kind and source[2] retained; zero source means no seed', 'Proof of r49 creation requires this return word at 014C9BB9, actual admission and published record +0/+8/+10, not the unrelated postfx LUT volume.'),
        '014C98E0': ('Half-float LUT copy on matched key', 'native candidate', 'prim_misc at 014C9BB4', '256 x 8, mode 0, flags 8; next branch tests null at 014C98ED', 'Capture returned root, status and record+8/+10; observe first bind and retirement for the same aux.'),
        '014C9F40': ('Half-float LUT sibling descriptor', 'native candidate', 'prim_misc at 014C9F40', 'stock 014CA270 encoded descriptor, replaced only on owner status 1', 'Identify the exact owner claim, format/range and next consumer. Status 0 replays stock; the detour alone does not close it.'),
        '014CA090': ('LUT backing construction / optional transient registration', 'native candidate', 'prim_misc at 014C9BB4; stock CPU object', 'if factory flags bit 3, embeds view; optional 014C9CA1 CPU registration remains', 'Record factory R8D, source triple, backing generation and whether registration/deferred teardown is selected.'),
        '014CA2C8': ('LUT legacy descriptor pool', 'guarded', 'prim_misc at 014C9F40/014C9BB4', 'only after a stock replay arm', 'At factory and sibling capture status before cmp; stock replay is not a native closure.'),
        '014C9CA1': ('Structured transient tag registration', 'stock CPU candidate', '01BCB3A0 registry and row252 owner', 'optional transient registration outside the embedded-view cut', 'Record object tag/id and registration args when this edge runs; join physical slot and drain generation.'),
        '002F272C': ('Retire native LUT aux', 'native candidate', 'prim_misc retirement at 002F272C', 'true owned aux released before stock +18 clear; prior shell may still exist', 'Capture aux identity, caller and last lease; prove the earlier stock release branches did not select a legacy descriptor.'),
        '08516B6A': ('LUT release/walk of deferred lists', 'conditional stock', 'WalkDeferredTransientQueue', 'rebuild path 014C9D19 -> 08516B20', 'Capture slot and actual membership plus prior owner generation; no first drain inferred.'),
        '01965527': ('Copied camera-state admission', 'conditional camera producer', 'stock 019654B0 -> 01963F50', 'non-null [0DCCA190] path then camera +714 == 1 at 01963F7B', 'Witness state pointer at call, +714 and active TLS camera identity in 01963F50; this shared route is not unique to row 238.'),
        '01964ED6': ('Camera rollover command capacity route', 'owner-refusal', '011F7180 native command span', '01964EAD live ring occupancy > half capacity; 01964EC3 class == 02000000', 'Capture ctx, gather/retire/producer cursors +12138/+1213C/+12140, command class, native span status and matching continuation 01964EDB.'),
        '0196D7D6': ('Camera constant retirement rollover', 'owner-refusal', '011F7180 native command span', 'active-camera default semantic rebound with prior allocation and rollover threshold', 'Record ctx, semantic, old record, rollover owner status and its last-use fence; do not zero a live old reference.'),
        '0196DAF4': ('Dynamic camera constant producer', 'uncovered conditional', '00090520 stock transient constant publication', 'active camera and ((~oldMask | changedMask) & newMask) nonzero; 16 * reflected count', 'Capture RDI ctx, ESI semantic, RDX packed vec4 pointer, ECX bytes at the call; confirm real shader binding and retirement before lowering this producer.'),
        '00022DF0': ('Nonempty deferred command decoder', 'owner-refusal', 'prim reader_deferred (or earlier native span)', 'R11D normalized count != 0; acquired decoder/context identity', 'Capture original return + DCB RX, normalized count, first operation/range and native claim; leave console tokenizer fenced.'),
        '0158DA20': ('Aggregate compute ticket production', 'guarded', 'cmd_recorder_guard kind 1', 'outstanding aggregate work; needs actual typed job, not console packet args', 'Capture originating engine meaning and current ctx/ring ticket; keep the guard and assign command-span owner only if this branch hits.'),
    }
    rows = []

    def add(root_key, site, name, kind, owner, condition, proof, status, note):
        rows.append(dict(zip(FIELDS, ('u8', root_key, site, name, kind, owner, condition,
                                     proof, 'static', status, note), strict=True)))

    for r in regs:
        n, cb, h = r['row'], r['callback_elf'], r['hash']
        label = f'row {n} {cb}'
        k = f'252:{cb}' if n == '252' else f'0x{cb}:{cb}'
        stat = boundary['root_stats'][k]
        if n == '250':
            assert pe_head(stock_pe, cb, 3) == pe_head(staged_pe, cb, 3) == 'b001c3'
            add(label, cb, f'Callback {h}', 'stock-safe', 'stock', 'AL=1; RET, no resource operation',
                evidence(cb), 'closed', 'The registration exists; its wrapper has no console body.')
        elif n == '252':
            add(label, cb, f'Callback {h}', 'stock-safe', 'stock async queue', 'mode 0 enqueues 0472CCC0; mode 1 returns true',
                evidence(cb), 'closed', 'The callback can retire before placement; do not use AL=1 as a ready receipt.')
        else:
            add(label, cb, f'Callback {h}', 'callback admission', 'stock scheduler',
                f'row enrollment at {r["append_elf"]}; dependency lookup {r["dependency_hash_sites"] or "none in registrar"}; '
                f'{r["registration_settings"] or "no explicit category helper"}',
                f'{r["caller_elf"]}->{r["registrar_elf"]}; {evidence(cb)}', 'witness',
                f'Need same-row +F0/+E0/+70/+F7 and published +D0/context at dispatch; entry/return is not a GPU receipt. '
                f'Static graph: {stat["functions"]} functions, {stat["unresolved"]} indirect-site counts, {len(path_by_root[k])} candidate producer rows. '
                'Use resolved target operands from indirect sidecar only after observing this row; do not arm thousands of candidates in one boot.')

    roots_by_cb = {r['callback_elf']: r['row'] for r in regs}
    lut_sites = {'014C97A0', '014C98E0', '014C9F40', '014CA090', '014CA2C8', '014C9CA1', '002F272C', '08516B6A'}
    lut_roots = sorted({roots_by_cb[k.split(':')[-1]] for p in producers if p['site'] in lut_sites
                        for k in p['paths'] if k.startswith('0x')})
    lut_label = 'rows ' + ','.join(lut_roots) + ' LUT cohort'
    for site, (name, kind, owner, condition, note) in specific.items():
        add(lut_label if site in lut_sites else 'row 238 05449920', site, name, kind, owner, condition,
            evidence(site), 'witness', note)

    for r in z2:
        row = {k: r[k] for k in FIELDS}
        row['pkg'] = 'u8'
        if row['fix_status'] == 'witness':
            row['note'] += ' r49 y4: begin/input/finish armed-silent, not a closure.'
        rows.append(row)

    out = args.out
    census = out / 'census'
    census.mkdir(parents=True, exist_ok=True)
    reg_fields = list(regs[0]) + ['stock_pe_head', 'r49_pe_head', 'functions', 'candidate_producer_rows', 'unresolved_indirect']
    for r in regs:
        cb = r['callback_elf']
        k = ('252:' if r['row'] == '252' else '0x' + cb + ':') + cb
        r.update(stock_pe_head=pe_head(stock_pe, cb), r49_pe_head=pe_head(staged_pe, cb),
                 functions=boundary['root_stats'][k]['functions'], candidate_producer_rows=len(path_by_root[k]),
                 unresolved_indirect=boundary['root_stats'][k]['unresolved'])
    dump_tsv(census / 'r52-scheduler-rows-u8.tsv', reg_fields, regs)
    dump_tsv(census / 'r52-gates-u8.tsv', FIELDS, rows)
    # Queue verified registration entries, not speculative functional names for their bodies.
    proposals = []
    with elf.open('rb') as image:
        for r in regs:
            for field, role in (('registrar_elf', 'Register'), ('callback_elf', 'Run')):
                va = int(r[field], 16)
                if va in {0x01914620, 0x0449D8C0}:
                    continue  # existing role and address are already documented
                image.seek(va + 0x4000)
                proposals.append(dict(va=f'0x{va:08X}', kind='function', expected_bytes=image.read(6).hex(),
                                      name=f'{role}RetailStartupRow{r["row"]}_{r["hash"]}',
                                      comment=f'Stock regular scheduler registration call {r["caller_elf"]} -> {r["registrar_elf"]}; '
                                              f'append at {r["append_elf"]} registers the callable {r["callback_elf"]} for hash {r["hash"]}. '
                                              'Ordinal from the contiguous registration tail ending at known row 252; no claim of native reachability. Preserve analyst names.'))
    assert len({p['va'] for p in proposals}) == len(proposals)
    (out / 'ida-queue-r52-u8.json').write_text(json.dumps(proposals, indent=2) + '\n', encoding='utf-8')
    claimed = [r['callback_elf'] for r in regs if r['stock_pe_head'] != r['r49_pe_head']]
    print(f'{len(regs)} rows; {len(producers)} static candidates; {len(indirect)} unresolved sites; '
          f'{len(rows)} gate rows {dict(Counter(r["fix_status"] for r in rows))}; {len(proposals)} IDA entries')
    print(f'Callback-head stage changes: {claimed}; LUT may-reach cohorts: {lut_roots}')


if __name__ == '__main__':
    main()
