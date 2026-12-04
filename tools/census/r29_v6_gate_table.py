"""Reconcile the deferred/rollover walk with menu-x1 GPRs and r28 native witnesses.

Use a freshly attached PE as data. Does not launch the title, debugger or GPU.
"""

import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import sqlite3
import struct

import pefile
from r28_u2_gate_table import (
    ANCHORS, FIELDS, R, RO, SYNC, WINDOWS, disassembly, elf_bytes, read_tsv,
)

OWNER = 'crates/skylinevice-arena-host/src/prim/startup_reader_deferred.rs'
STOCK = 'menu-x1 rendermap.sqlite chains.args_json'
WITNESS = 'r25-witness-values-r28-witness.tsv'


def main(repo, staged):
    target = repo / 'target'
    census = target / 'census'
    report = target / 'rendermap/menu-x1'
    elf = repo / '_decomp/ps5-retail/eboot.elf'
    rows = read_tsv(census / 'r28-gates-u2.tsv')
    assert len({(r['root'], r['site_elf'], r['function']) for r in rows}) == len(rows)
    active = {r['tag']: r for r in read_tsv(census / WITNESS) if r['pkg'] == 'g5'}
    # Compare parsed observations, not the CDB declarations in the raw log.
    assert 'ctx=0 epoch=0 bank=0 generation=1' in active['deferred_frame_binding']['first']
    assert all(int(active.get(tag, {}).get('lines', '0')) == 0
               for tag in ('deferred_raw_native', 'deferred_normalized_native'))
    assert active['deferred_rollover_entry']['status'] == 'armed-silent'

    with sqlite3.connect((report / 'rendermap.sqlite').resolve().as_uri() + '?mode=ro', uri=True) as db:
        def gpr(sample):
            args, = db.execute('SELECT args_json FROM chains WHERE id=?', (f'svtr:sample:{sample}:chain:0',)).fetchone()
            return json.loads(args)['observed_gprs']
        local, safe, clear, htile, fill, eop, submit, alloc = map(gpr, (354, 604, 7471, 1043648, 1200306, 1197091, 1197093, 1197094))
    assert (local['rsi'], local['rdx'], local['rcx']) == (1, 0, 0x9000)
    with (report / 'memory-consumers.tsv').open(encoding='utf-8-sig', newline='') as f:
        resource = next(r for r in csv.reader(f, delimiter='\t') if r[0] == 'R0002')
    assert resource[1] == 'image'
    assert (int(resource[2], 16), int(resource[3], 16)) == (local['r8'], local['r8'] + local['r9'])
    assert '0x01BC7E10' in resource and (safe['rsi'], safe['rdx']) == (1, 0)

    check = dict(ANCHORS + WINDOWS)
    check.update({0x11F7771: 'e86acdebfe', 0x11F7998: 'e8b3e6ba02', 0xB46E5: '4c898578ffffff'})
    code = elf_bytes(elf, {site: len(val)//2 for site, val in check.items()})
    assert {site: raw.hex() for site, raw in code.items()} == check
    with pefile.PE(str(staged), fast_load=True) as pe:
        patched = set(dict(WINDOWS)) | SYNC | {0xB46E5}
        for site, raw in code.items():
            rva = site + 0x10000
            current = pe.get_data(rva, len(raw))
            if site not in patched:
                assert current == raw, hex(site)
                continue
            assert current[0] == 0xE9, hex(site)
            thunk = rva + 5 + struct.unpack_from('<i', current, 1)[0]
            assert pe.get_section_by_rva(thunk).Name.rstrip(b'\0') == b'.svtext'
            if site == 0x22DF0:
                abi = bytes.fromhex('488b73784c89fa4c8b9c2400020000418b0b4c8b45084989d9')
                assert pe.get_data(thunk, 384).count(abi) == 1
    walk = disassembly(elf)
    assert {0x22F2F, 0x31959} <= walk(0x227e0, (0x227e0, 0x43110)).keys()
    assert {0x11F7771, 0x11F7998} <= walk(0x11f7180, (0x11f7180, 0x11f7c24)).keys()

    local_receipt = (f'{STOCK} sample 354: base={local["r8"]:#x} size={local["r9"]:#x}; '
                     'exact full tiled image R0002 in memory-consumers.tsv (01BC7E10 under 0851DEB0).')
    safe_receipt = f'{STOCK} sample 604: stock port={safe["rsi"]:#x}, slot={safe["rdx"]:#x}.'
    local_need = ('Join first native raw bit-3 record to its engine writer and target/backing generation. '
                  'For a range not exactly full R0002-equivalent, need subresource/byte geometry and next use. '
                  'Guest tiled bytes are not a VkBuffer range; do not substitute a global barrier.')
    safe_need = ('For residual wait, capture port, title slot/count/epoch, native lease and acquired image index '
                 'before the same-context 22DF0 group; confirm the first-use wait in its eventual submission.')
    roll_need = ('Need r29 native entry and downstream receipt: ctx, node+B0, DCB extents/overflow callback, '
                 'lane/sequence and node dependency resources; match the successor block, begin/size and node '
                 'publication to first reader and previous native fence retirement.')
    for r in rows:
        r['pkg'] = 'v6'
        site, name = int(r['site_elf'], 16), r['function']
        if r['root'] == RO and (site in (0x113c928, 0x19886af) or 'Null captured frame context' == name):
            r['note'] += ' r28 g5 binding TID 36b4: ctx=0, epoch/bank=0, generation=1; later cohorts unknown.'
        if site == 0x22F2F:
            r.update(kind='native', owner=OWNER, fix_status='closed',
                     condition='range bit 0x800 and exact ordinary acquired native primary on owning TLS context; no stock VideoOut port',
                     stock_evidence=safe_receipt, observed_or_static='observed',
                     note='Ordinary closed arm only. Actual selected image waits on its acquire semaphore at the first access stage. No additional GPU or CPU wait.')
        elif site in (0x31938, 0x31959):
            r.update(stock_evidence=local_receipt, observed_or_static='observed', note=local_need)
        elif site == 0x236BE and name == 'Typed deferred op 0':
            r['stock_evidence'] += f' {STOCK} sample 7471: temporary record={clear["rsi"]:#x}, ctx DCB={clear["rdi"]:#x}.'
            r['note'] += ' The existing 001945B0 hook still guards a native attachment body; reuse lower_materialize only after validating the logical pending clear and retained binding.'
        elif site == 0x2374A and name == 'Typed deferred op 4':
            r['stock_evidence'] += f' {STOCK} sample 1043648: dispatch=({htile["rsi"]:#x}, {htile["rdx"]:#x}, {htile["rcx"]:#x}).'
        elif site == 0x23B96 and name == 'Typed deferred op 1':
            r['stock_evidence'] += f' {STOCK} sample 1200306: downstream dispatch=({fill["rsi"]:#x}, {fill["rdx"]:#x}, {fill["rcx"]:#x}).'
        elif r['root'] == R and site in (0xB46E5, 0xB4759, 0xB4911, 0x11F7771, 0x11F7998, 0xAF115, 0x3DA6156):
            if site in (0x11F7998, 0xAF115, 0x3DA6156):
                receipt = f'1197094 pool size register EBX={alloc["rbx"]:#x}; no returned block or lifetime.'
            else:
                receipt = f'1197091 EOP old/next sequence candidates R12/R13={eop["r12"]:#x}/{eop["r13"]:#x}; 1197093 submit RDX={submit["rdx"]:#x}.'
            r['stock_evidence'] += f' {STOCK} samples {receipt}'
            r['note'] += ' ' + roll_need
        if site == 0x11F7180:
            r['note'] += ' r28 rollover probe armed-silent; no native reach or nonreach proved beyond r28 stop.'

    def new(site, name, kind, condition, evidence, status, note):
        return dict(zip(FIELDS, ('v6', RO, f'{site:08X}', name, kind, OWNER, condition,
                                 evidence, 'static', status, note), strict=True))
    # Keep one ordinary wait row, separate from the residual owner-refusal row.
    rows = [r for r in rows if not (r['site_elf'] == '00022F2F' and r['function'] == '000227E0 ProcessDeferredRendererOperations')]
    rows += [
        new(0x22F2F, 'Presentation-safe wait residual admission', 'owner-refusal',
            'no valid primary lease, wrong TLS context or title slot/epoch, legacy or alternate backing/port',
            'Retail 00022F1F..2F and 22DF0 owner predicates', 'open', safe_need),
        new(0x315E4, 'Retile cached target and deferred count invalidation', 'native',
            'admitted native-primary op 2', 'Retail 000315E4..000315F9', 'closed',
            'The same tail that ORs ctx+123B8 clears qword ctx+18 and dword DCB+C118; now both writes are preserved.'),
        new(0x31938, 'Read trailing acquire engine byte span', 'stock-safe',
            'non-typed normalized bit 3', local_receipt, 'closed',
            'CPU input read only. The resource-local acquire itself at 00031959 remains open.'),
    ]
    rows[-1]['observed_or_static'] = 'observed'
    assert len({(r['root'], r['site_elf'], r['function']) for r in rows}) == len(rows)
    with (census / 'r29-gates-v6.tsv').open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=FIELDS, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(sorted(rows, key=lambda r: (r['root'], r['site_elf'], r['function'])))
    items = [
        (0x22F1F, 'LoadDeferredPresentPortAndSlot', 'Bit 0x800 selects the prepass presentation-safe wait, not a local memory acquire. ' + safe_receipt),
        (0x315E4, 'InvalidateDeferredRetileCachedTargetAndCount', 'Op 2 shared tail clears ctx+18 and DCB+C118 after the dirty OR.'),
        (0x31938, 'LoadDeferredTrailingAcquireAddressAndSize', 'Non-typed normalized header bit 3: +10 is address, low dword +8 is size. ' + local_receipt),
    ]
    queue = {'package': 'r29-v6', 'items': [dict(elf_va=f'{va:08X}', name=name,
              expected_elf_head_hex=code[va].hex(), comment=note) for va, name, note in items]}
    (target / 'ida-queue-r29-v6.json').write_text(json.dumps(queue, indent=2)+'\n', encoding='utf-8')
    print(len(rows), dict(sorted(Counter((r['kind'], r['fix_status']) for r in rows).items())))
    print('ELF and staged-PE windows, current ABI, root CFG and stock GPR/image join verified.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('main_repo', type=Path)
    parser.add_argument('staged_pe', type=Path)
    args = parser.parse_args()
    main(args.main_repo, args.staged_pe)
