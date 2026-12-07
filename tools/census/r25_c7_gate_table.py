"""Scope r24-g5 to the deferred decoder and join observed menu-x1 endpoints."""

import argparse
import collections
import csv
from pathlib import Path


FIELDS = ('pkg root site_elf function kind owner condition stock_evidence '
          'observed_or_static fix_status note').split()
ROOT = 'deferred:000227E0'
OWNER = 'prim/startup_reader_deferred.rs::skylinevice_reader_deferred_ranges'
RECORDER = 'startup_output.rs::deferred_recorder / prim/startup_reader_deferred.rs::record_on_frame'
NORMALIZED = ('Witness DEFERRED_NORMALIZED at 00022DF0: TID, [RBX+78]-12610h, '
              'return [RBP+8], R11D count, ordered 24-byte records at R15 '
              '(header,+8 qword selector/length,+10 qword backing/address); '
              'join to first raw record writer, not to an AGC PLT site.')
LOCAL = {0x22F50, 0x22F93, 0x22FD5, 0x22FFD}


def read_tsv(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        return list(csv.DictReader(stream, delimiter='\t'))


def main(repo):
    target = repo / 'target'
    census = target / 'census'
    prior = read_tsv(census / 'r24-gates-g5.tsv')
    observed = {int(row['producer_va'], 16): row for row in read_tsv(census / 'menu-path-tree.tsv')}
    rows = []

    def add(site, name, kind, condition, note, *, owner=OWNER, closed=False):
        hit = observed.get(site)
        evidence = (f"menu-x1 menu-path-tree.tsv: {hit['chain_id']} {hit['call_chain']}"
                    if hit else 'retail ELF static walk / r24-g5 gate join')
        rows.append(dict(zip(FIELDS, ('c7', ROOT, f'{site:08X}', name, kind, owner, condition,
                                     evidence, 'observed' if hit else 'static',
                                     'closed' if closed else 'open', note), strict=True)))

    for old in prior:
        if old['function'] != '000227E0 ProcessDeferredRendererOperations':
            continue
        site = int(old['site_elf'], 16)
        native = site in LOCAL or site == 0x23127
        add(site, old['function'], 'native' if native else 'guarded',
            'pure admitted synchronization group on owned recording' if native else old['condition'],
            'Endpoint replaced by one native same-queue dependency for admitted groups only.' if native
            else f'Excluded by current 22DF0 owner. {NORMALIZED}', closed=native)

    add(0x22DE7, 'Empty normalized group', 'stock-safe', 'R11D == 0',
        'Original JZ to 00031964. No native recorder or GPU work.', closed=True)
    add(0x22DF0, 'Normalized synchronization group', 'native',
        'range headers are subsets of 0x560; real typed ops absent; owned recording',
        'Zero mask does not record; other admitted masks coalesce to one Vulkan memory dependency.', closed=True)
    add(0x236A4, 'Out-of-range typed opcode', 'stock-safe', 'typed low byte > 6',
        'Preserve the stock no-op: prepass skips typed records and handler skips operands.', closed=True)
    add(0x22DF0, 'Other range flags or mixed work', 'owner-refusal',
        'range header includes any other low-29-bit flag or a real typed record', NORMALIZED)
    add(0x22F2F, 'Presentation-safe wait', 'guarded', 'range flag bit 0x800',
        'Do not fold display-image safety into a memory barrier. Capture selected output slot/index '
        'and native image acquire receipt for this DCB plus the group headers.')
    add(0x31959, 'Trailing range acquire', 'guarded', 'range flag bit 3',
        'Capture ordered header/+8 length/+10 address and matching engine resource/consumer. '
        'This tail is separate from the local event pair.')
    add(0x23727, 'Last parser/acquire-engine adjustment', 'guarded', 'last range record with 0x10 set',
        '00023739/00023FDF are range/parser paths, not evidence of typed op selection. ' + NORMALIZED)

    for op, entry, requirement in (
        (0, 0x236BE, 'At 0002DDBC capture temporary target, inclusive mip and slice ends, producer clear value/pending state and dirty/cache writes 0002DDCF..0002DDE8.'),
        (1, 0x23B96, 'At 0003E5DB/00041395 and 000415BC/00041626/0004165F capture logical source, destination, direction, subresources and resolve-versus-copy selector.'),
        (2, 0x23A54, 'Capture current output index [0E7BB968], selected engine root/companion and actual consumer of the selected image through 0004098A; distinguish image transition from useful writes.'),
        (3, 0x23AE4, 'Capture backing identity, format, clear value, range, sample count and mode selecting the three-vertex branch at 0002C387.'),
        (4, 0x2374A, 'Capture depth backing/root at dispatch 00038443, branch selecting 00036EAD/00038166, mip/slice range and depth/stencil consumer; distinguish metadata-only work from content writes.'),
        (5, 0x23C01, 'Capture backing, logical aspect, clear value and rectangle/range plus branch controlling 00028D28.'),
        (6, 0x23F08, 'Capture backing, logical value/range and whether 0002F954/0002F9AC move useful data, with source, destination, direction and byte count.'),
    ):
        add(entry, f'Typed deferred op {op}', 'guarded', f'bit 29 and low byte {op}', f'{NORMALIZED} {requirement}')

    for site, name, condition, note in (
        (0x22DF0, 'Off-worker deferred recorder', 'thread-local worker binding absent',
         'Compare OS TID and ctx at frame bind and first nonempty 22DF0. An absent binding is not evidence of stock ownership.'),
        (0x22DF0, 'Inactive deferred recorder', 'no active frame or captured FrameIdentity',
         'Capture native serial/slot and owning TID/ctx at successful frame begin, between-frame nonempty decoder entry, and submit/retire. Neither defer across frames nor return success without an owner.'),
        (0x01A21439, 'Scaleform deferred recorder', 'HAL+9BA0 context may differ from worker TLS[-28h]',
         'Match DEFERRED_MENU_ROLLOVER tid/HAL/ctx/count to first successful native frame binding tid/TLS/ctx/epoch/bank and DEFERRED_NORMALIZED DCB/return. Alias admission needs a native owner publication and ordering proof, not a null TLS wildcard.'),
    ):
        add(site, name, 'owner-refusal', condition, note, owner=RECORDER)

    seen = set()
    unique = []
    for row in rows:
        key = (row['site_elf'], row['function'], row['condition'])
        if key not in seen:
            seen.add(key)
            unique.append(row)
    # Some prior rows are conservative raw CFG sites; preserve them rather than
    # treating the stock endpoint sample as a native branch/operand observation.
    output = census / 'r25-gates-c7.tsv'
    with output.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, FIELDS, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(unique)
    print(len(unique), sorted(collections.Counter((r['kind'], r['fix_status']) for r in unique).items()))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('main_repo', type=Path)
    main(parser.parse_args().main_repo)
