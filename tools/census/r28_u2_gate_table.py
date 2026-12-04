"""Join r28-u2 deferred/rollover reachability and verify the installer, offline."""

import argparse
from collections import Counter, defaultdict
import csv
import json
from pathlib import Path
import struct
import sys

import pefile
from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_GRP_CALL, CS_GRP_JUMP, CS_GRP_RET, CS_OP_IMM

from r25_c7_gate_table import FIELDS, ROOT, RECORDER, OWNER, read_tsv
from r26_s6_gate_table import MARKER, log_lines
from r27_t6_gate_table import SOURCE, elf_bytes

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'title-startup'))
from installers.prim.attach_ps5_reader_deferred import ANCHORS, WINDOWS
from installers.frame.attach_ps5_sync_primitives import SITES as SYNC_SITES

SYNC = {site for site, _, _, _ in SYNC_SITES}

HANDLERS = (0x236BE, 0x23B96, 0x23A54, 0x23AE4, 0x2374A, 0x23C01, 0x23F08)
# Relative jump tables identified by RIP-relative LEA, the index test at each
# jump or the immediately adjacent ELF table boundary for unbounded selectors.
TABLES = {
    0x236BC: (0x09D4F178, 7), 0x24B6C: (0x09D4F350, 48),
    0x2A6F4: (0x2A6ED + 0x9D24C73, 44), 0x2AAE1: (0x2AACE + 0x9D249BE, 9),
    0x2CE1E: (0x2CE17 + 0x9D22609, 27), 0x2D9E3: (0x2D9DC + 0x9D21B50, 44),
    0x2DF7B: (0x2DF74 + 0x9D21220, 44), 0x3017A: (0x30173 + 0x9D1F0E1, 27),
    0x3035D: (0x3034A + 0x9D1EF76, 9), 0x35622: (0x35610 + 0x9D19EFC, 4),
    0x36850: (0x3683E + 0x9D18B02, 4), 0x37FD6: (0x37FCF + 0x9D1761D, 27),
    0x3B9B3: (0x3B9AC + 0x9D13A64, 4), 0x3C20F: (0x3C192 + 0x9D1338A, 13),
    0x3C9FF: (0x3C9EB + 0x9D12C6D, 9), 0x3D184: (0x3D17D + 0x9D120C7, 4),
    0x3D6C1: (0x3D690 + 0x9D11E8C, 13), 0x3D6F0: (0x3D6D1 + 0x9D11E4B, 13),
}
DEFERRED_BYTES = (0x227E0, 0x43110)
ROLLOVER_BYTES = (0x11F7180, 0x11F7C24)
# Function ranges below are bounded by the next prologue / alignment, not by
# a linear disassembly that would continue into an adjacent function.
ROLLOVER_WALKS = {
    ROLLOVER_BYTES: 'Rollover',
    (0xB44E0, 0xB4DB4): 'Command-span submit',
    (0x3DA6050, 0x3DA6266): 'Next-block acquisition',
    (0xAF000, 0xAF150): 'Command-block pool',
    (0x1316EF0, 0x13175D3): 'Child compute context transfer',
}
R = 'rollover:011F7180'
RO = 'deferred:000227E0'
OP2_LEAVES = {0x23A75, 0x3D2BA, 0x3D2D5, 0x3D346, 0x40857, 0x408F8, 0x40911, 0x40933, 0x4098A}
CPU_CALLEES = {0x8F67830: 'libc memset on decoder-stack scratch', 0x8F68A00: 'stock canary failure'}
EXTRA_WITNESS = {
    0: 'Need logical clear value/class, ownership of a pending clear and exact mip/layers; do not re-clear modified pixels. Observe 0002DDBC stack args and backing selected by the raw writer.',
    1: 'At 0003E5DB/00041395 and 0004155D get native destination, byte extent, pattern, mask/ncomp and whether it is solely metadata; 000415BC/626/65F need texture side effects and subresource selection.',
    2: 'Ordinary acquired-primary case lowered. For any residual shape capture normalized header, selected title slot/epoch/count, E7BBB58/E7BBB68, E3BEE28[32*slot], alternative mode and ownership receipt.',
    3: 'At 0002C387 get native backing, range/rect, aspect write mode, depth/stencil or RGBA value, and consumer; compare pending 3-vertex clear variant or skipped arm.',
    4: 'Join 000381BB/00038443 to native depth lease and raw producer; need format/mip/layers/aspects, HTILE or HIS mode, and whether 00024B6C follow-on writes logical pixels. Metadata endpoints alone do not prove whole opcode.',
    5: 'At 00028D28 get clear backing, depth/stencil write masks, logical clear/rect and first sampled/readback consumer; verify skipped versus 3-vertex branch.',
    6: 'At 0002F420/0002F954/0002F9AC get exact clear/transfer selection, source and destination owners/ranges and their producer/consumer order, plus logical clear payload on draw arm.',
}

FIXED_SITES = {
    0x23A54: ('ResolveSelectedOutputForDccRetile', 17, 'Deferred op 2 selects [E7BBB58][E7BB968] and sibling [E3BEE20+32*slot+8]. Ignores record operands.'),
    0x315D6: ('InvalidateDeferredContextStateAfterRetile', 7, 'Op 2 dispatch/no-dispatch converge here and OR 0x700002F0FF into ctx+123B8; this is CPU state, not completion.'),
    0x23B1C3: ('AttachDeferredTypedRecordOrdinal', 2, 'Typed append stores index<<8 beside opcode/group before publishing count; queue cap 0x800.'),
    0x23B1C8: ('PublishDeferredEmbeddedListCount', 7, '0023B010 increments DCB+C080 after committing ctx+12690 record; capacity callers share 000227E0.'),
    0x246891: ('AttachInlineDeferredTypedRecordOrdinal', 2, '00240EF0 inline append stores index<<8 for bit29 typed records; raw producer can be matched by record address.'),
    0x2468A7: ('PublishInlineDeferredContextCount', 7, 'Publish ctx+1E690 after the 24-byte record. Stock drains and clears count/companion before capacity reuse.'),
    0x11F72AA: ('SelectRolloverCommandSpanModeAfterDrain', 7, 'Starts command span half of rollover; node+B0 selects in-place vs ordinary path. Empty deferred count still reaches this cut.'),
    0x11F7694: ('AttachRolloverStorageToClosingNode', 4, 'Node+0 takes the address of CPU span state ctx+12130. Span terminator, offset/sequence and dependency publications precede 011F7771 submit.'),
    0x11F79D5: ('PublishRolloverNextCommandCursor', 7, 'Publishes next span begin into cursor after 03DA6050 returns block, begin and size; ctx+12650 owns the selected block.'),
    0x11F7A20: ('ResetRolloverRendererCpuCaches', 5, 'CPU cache invalidation follows new DCB span publication, then optional child ACB transfer and stock R12 result. Not a complete native rollover rejoin.'),
}


def disassembly(elf):
    windows = {s: e-s for s,e in (DEFERRED_BYTES, *ROLLOVER_WALKS)}
    code = elf_bytes(elf, windows | {base: count*4 for base, count in TABLES.values()})
    tables = {
        site: tuple(base+d for d in struct.unpack(f'<{count}i', code[base]))
        for site,(base,count) in TABLES.items()
    }
    assert tables[0x236BC] == HANDLERS
    assert all(DEFERRED_BYTES[0] <= t < DEFERRED_BYTES[1] for ts in tables.values() for t in ts), tables
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True

    def walk(start, bounds, joins=()):
        lo, hi = bounds
        todo = [start]
        seen = set()
        edges = {}
        while todo:
            site = todo.pop()
            while lo <= site < hi and site not in seen and site not in joins:
                seen.add(site)
                op = next(md.disasm(code[lo][site-lo:site-lo+15], site, count=1), None)
                assert op, f'bad decode at {site:#x}'
                if op.group(CS_GRP_CALL):
                    edges[site] = (op.operands[0].imm, 'call') if op.operands[0].type == CS_OP_IMM else (op.op_str, 'indirect call')
                    if edges[site][0] == 0x8F68A00:  # no continuation after __stack_chk_fail
                        break
                if op.group(CS_GRP_JUMP):
                    if op.operands[0].type == CS_OP_IMM:
                        target = op.operands[0].imm
                        if lo <= target < hi:
                            todo.append(target)
                        else:
                            edges[site] = (target, 'tail jump' if op.mnemonic == 'jmp' else 'external branch')
                    elif site in tables:
                        todo.extend(tables[site])
                        edges[site] = (tables[site], 'table jump')
                    else:
                        edges[site] = (op.op_str, 'indirect jump')
                    if op.mnemonic == 'jmp':
                        break
                if op.group(CS_GRP_RET) or op.mnemonic in ('ud2', 'int3'):
                    break
                site += op.size
        return edges

    return walk


def main(repo, staged):
    target = repo / 'target'
    census = target / 'census'
    report = target / 'rendermap/menu-x1/report'
    elf = repo / '_decomp/ps5-retail/eboot.elf'
    names = {int(r['producer_va'], 16): r for r in read_tsv(report / 'producer-first-hit.tsv')}
    worklist = {int(r['producer_va'], 16) for r in read_tsv(report / 'worklist.tsv')}
    assert {0x381BB, 0x38443, 0x3E5DB} <= names.keys() & worklist
    boundary = read_tsv(report / 'boundary-hits.tsv')
    tree = read_tsv(census / 'menu-path-tree.tsv')
    pairs = read_tsv(census / 'menu-x1-indirect.tsv')
    assert len(pairs) == 131
    assert not any({r['caller'], r['target']} & {'000227E0', '011F7180'} for r in pairs)
    assert any(r['producer_va'] == '011F7771' and '03CF16F0@' in r['call_chain'] for r in tree)
    submit = next(r for r in boundary if 'sample:1197093:' in r['chain_id'])
    alloc = next(r for r in boundary if 'sample:1197094:' in r['chain_id'])
    witness = {}
    for suffix in ('log', 'log.err'):
        log = target / f'ps5-menu-r27-witness.{suffix}'
        for number,line in log_lines(log):
            m = MARKER.match(line)
            if m and '%' not in m[3]:
                witness[m[2]] = f'{log.name}:{number} {m[3].strip()}'
    assert 'deferred_frame_input' in witness and 'deferred_frame_binding' in witness
    assert not {'deferred_rollover_entry', 'deferred_menu_rollover', 'deferred_copy_entry',
                'deferred_normalized', 'deferred_normalized_native', 'deferred_raw_native'} & witness.keys()
    assert 'ctx=0 ' in witness['deferred_frame_binding']

    rows = []

    def add(site, function, kind, condition, note, *, root=RO, owner=OWNER, status='open', evidence='', observed=False):
        rows.append(dict(zip(FIELDS, ('u2', root, f'{site:08X}', function, kind, owner, condition,
                                     evidence or 'retail ELF static walk', 'observed' if observed else 'static', status, note), strict=True)))

    for row in read_tsv(census / 'r27-gates-t6.tsv'):
        if row['root'] != ROOT:
            continue  # PMT is not u2.
        site = int(row['site_elf'], 16)
        row['pkg'] = 'u2'
        if site == 0x23A54 and row['function'] == 'Typed deferred op 2':
            row.update(kind='native', condition='op 2 and valid ordinal with acquired ordinary native output on owned recorder',
                       fix_status='closed', note='Bypass DCC retile only; preserve ctx+123B8 dirty mask. Alternate/unowned routes listed separately.')
        elif site in OP2_LEAVES:
            row.update(kind='native', condition='only admitted op 2 native primary arm', fix_status='closed',
                       note='Native primary has no console DCC surfaces; the decoder avoids this leaf on admitted arm only.')
        elif 'Typed deferred op ' in row['function'] and site in HANDLERS:
            row['note'] += ' ' + EXTRA_WITNESS[HANDLERS.index(site)]
        elif row['function'] == 'Regular renderer input gate':
            row['stock_evidence'] = witness['deferred_frame_input']
            row['note'] = witness['deferred_frame_binding'] + '; input RCX is not the executor ctx.'
        elif row['function'] == 'Null captured frame context':
            row['stock_evidence'] = witness['deferred_frame_binding']
        elif site in (0x11F7771, 0x11F7998):
            row['root'] = R
            row['stock_evidence'] = (submit if site == 0x11F7771 else alloc)['call_chain']
            row['note'] += ' Coordinate with u1; this package never fakes a submission, acquired block, or returned node.'
        if site in SYNC:
            row['note'] += ' A later install_sync_primitives detour owns this individual packet only; it is not reached for a native group before decoder admission.'
        row['stock_evidence'] = row['stock_evidence'].replace('r26 g5 witness', 'r27 g5 witness')
        rows.append(row)

    add(0x23A54, 'Selected primary retile residual admission', 'owner-refusal',
        'op 2 but no qualified primary, alternate/legacy backing, slot or generation mismatch', EXTRA_WITNESS[2])
    add(0x315D6, 'DCC retile context invalidation', 'native', 'admitted native-primary op 2',
        'OR original 0x700002F0FF into ctx+123B8 after full-group validation; no logical GPU content write.', status='closed')
    add(0x22DF0, 'Legacy decoder replay', 'stock-safe', 'live 0E3BF118 legacy label base and no registered native recorder',
        'Positive stock-device discriminator used by existing command-recorder guard. Replay original bytes, not a bypass.', status='closed')
    add(0x22DF0, 'Mixed native and legacy decoder device', 'owner-refusal', 'live 0E3BF118 legacy label base after native recorder registration',
        'Not expected on the native menu device; if it occurs, witness the first nonzero label-base publisher and device ownership before claiming replay.')
    add(0x23B1C8, 'Deferred queue producer count', 'stock-safe', 'typed enqueue > writes ordinal at 23B1C3 then increments dcb+C080',
        'CPU append only, bound 0x800. Need the matching raw row at caller 0022FF55 or actual enqueue caller to identify operand owner.',
        owner='stock 0023B010', status='closed')
    add(0x23B0B1, 'Deferred queue capacity drain (group)', 'guarded', 'count >= 0x800, first/next class differs', SOURCE)
    add(0x23B0D5, 'Deferred queue capacity drain (final)', 'guarded', 'count >= 0x800, final header group', SOURCE)
    add(0x2468A7, 'Inline deferred producer count', 'stock-safe', 'typed enqueue > writes ordinal at 246891 then increments ctx+1E690',
        'CPU append after 00240EF0 producer prepares operands. Match row address with first consumer before replacing any prepared field.', owner='stock 00240EF0', status='closed')
    add(0x245AEB, 'Inline capacity drain (final)', 'guarded', 'count >= 0x800 before enqueue', SOURCE)
    add(0x26A9C5, 'RendererCopyRegion deferred group', 'guarded', 'ctx+1E690 nonzero and pending header group boundary', SOURCE)
    add(0x26A9ED, 'RendererCopyRegion final deferred group', 'guarded', 'ctx+1E690 nonzero, final group before the upload',
        SOURCE + ' Stock 0026AA07/11 clears count/companion after both drains. For C25 native upload, witness the ctx and raw list before the 000B561C owner refuses (the stock 000B83A3 will be bypassed).')

    roll_rows = (
        (0x11F71C3, 'Mark closing engine node', 'uncovered', 'unconditional dereference [ctx+12170]+10', 'Need real owner/node at rollover entry; empty typed list does not imply a node exists.'),
        (0x11F71FE, 'Sort pending deferred records', 'stock-safe', 'ctx+1E690 > 0', 'Stock sort helper precedes adjacent header>>30 groups; typed ordinals a separate header field. Leave the stock ordering and retirement alone.'),
        (0x11F7291, 'Retire pending group after decode', 'stock-safe', 'normal return of final group', 'Clear ctx+1E690 and +1E698 together in stock order; no GPU completion claim.'),
        (0x11F7320, 'Record in-place release event', 'uncovered', 'node+B0 == 1', 'Need same-context label identity, timeline/sequence, native consumer and whether 011F7BD6 runs.'),
        (0x11F73E8, 'Record alternate ring release event', 'uncovered', 'node+B0 != 1 and DCB nonempty or node+68 nonzero', 'Need node+68, ctx+490D0 lane and label waiter; never use WSI semaphore for it.'),
        (0x11F742C, 'Publish closing command descriptor', 'uncovered', 'span dwords != 0 and callback object ctx+12660 == 0', 'Need descriptor owner at ctx+12658 and exact command payload; nonempty is not proof of transferable command bytes.'),
        (0x11F753F, 'Wait for retiring ring slot', 'uncovered', 'mode != 1 and selected retire stamp != -1', 'Need legacy label/sequence and actual completion ledger stamp, not CPU-side retirement alone.'),
        (0x11F7646, 'Emit ring release packet', 'uncovered', 'ordinary (not preclosed) ring branch', 'Need final span and sender/consumer; compare completion proof from 000B44E0.'),
        (0x11F76D0, 'Close CPU span in command storage', 'uncovered', 'after DCB span detachment regardless of deferred count', 'Need writable CPU span lease ctx+12130/38/3c/40, rollover node+0/+8 identity, and retire owner.'),
        (0x11F7740, 'Stamp backing dependencies A', 'uncovered', 'closing node dep_a list nonempty', 'Need dep nodes, backing registration key, logical lane+counter, retirement on real queue completion.'),
        (0x11F7758, 'Stamp backing dependencies B', 'uncovered', 'closing node dep_b list nonempty', 'Same node+0x98 list evidence, first consumer and retirement. Do not write console table.'),
        (0x11F77D3, 'Publish successor CPU node', 'uncovered', 'reserve 0xbc bytes in CPU arena or call 00B6A800', 'Need real returned node lifetime through 011F7B90, out-edges and ref counts; cannot fabricate a return.'),
        (0x11F7957, 'Release old command block reference', 'uncovered', 'saved ctx+12650 nonzero and ref reaches zero', 'Need old native block token, fence proof, retire list ownership, no early destruction.'),
        (0x11F79D5, 'Publish new DCB span and overflow callback', 'uncovered', 'successful 03DA6050', 'Need return and begin/size outputs plus next command consumer and allocator ownership.'),
        (0x11F7A14, 'Record optional new-block command and map its location', 'uncovered', 'ctx+12670 != 0', 'Need optional payload semantic and its addr reader at ctx+12678.'),
        (0x11F7A20, 'Reset renderer CPU caches', 'stock-safe', 'reached after DCB publication', 'Keep original invalidation and conditional child transfer; do not bypass by returning early.',),
        (0x11F7B77, 'Roll child ACB/compute transfer context', 'uncovered', 'caller flag && ctx+12108 child && child+12124==1', 'Need child owner and whether list/span nonempty at 01316EF0; 0249FFB0 drains its access records; it terminates through aggregate publish 0158DA20 or zero-payload close 012DADD0.'),
        (0x11F7BA7, 'Relink prior command buffer', 'uncovered', 'span nonempty and ctx+12660 != 0', 'Need callback object and original chaining mode; use native frame ordering rather than emit packet.'),
        (0x11F7BD6, 'Acquire span through DCB overflow callback', 'uncovered', 'node+B0==1 and capacity insufficient', 'ELF [ctx+12630] is set to 001399A0 at 011F79C7 or 002546C0 at 011F7449; witness actual callback and block ownership.'),
        (0x11F7BF7, 'Acquire span through fallback DCB callback', 'uncovered', 'scratch span too short for release packet', 'Know actual native queue owner before replacing callback.'),
        (0x3DA6111, 'Wait on allocator budget/slot semaphore', 'uncovered', 'no shared allocation credit and wait flag CAS', 'Need real backpressure/allocator ownership, not a successful fake block.'),
        (0x3DA6156, 'Acquire new legacy command block', 'uncovered', 'allocator ring credits available', 'Reference sample 1197094; capture real output begin/size, block id and reclamation receipt.'),
    )
    for site, name, kind, condition, note in roll_rows:
        add(site, name, kind, condition, note, root=R, owner='stock 011F7180 / 03DA6050',
            status='closed' if kind == 'stock-safe' else 'open', observed=site == 0x3DA6156,
            evidence=alloc['call_chain'] if site == 0x3DA6156 else '')
    add(0xB46E5, 'DCB command recorder guard', 'owner-refusal', 'legacy label base absent and (span dwords nonzero or storage-list tail null)',
        'Submit chain has real AGC submit in stock; u1 verified that 000B561C is unrelated C25, so no shared primitive was supplied.',
        root=R, owner='installers/frame/attach_ps5_cmd_recorders.py / sv-frame/startup_cmd_recorders.rs',
        observed=True, evidence=submit['call_chain'])

    walk = disassembly(elf)
    edge_ops = defaultdict(set)
    targets = {}
    for op, start in enumerate(HANDLERS):
        for site, edge in walk(start, DEFERRED_BYTES, (0x23593,)).items():
            targets[site] = edge
            edge_ops[site].add(op)
    for site, edge in walk(DEFERRED_BYTES[0], DEFERRED_BYTES).items():
        targets.setdefault(site, edge)
    existing = {int(row['site_elf'], 16) for row in rows}
    for site, (dst, edge) in sorted(targets.items()):
        if site in existing:
            continue
        op_set = edge_ops[site]
        parent = ','.join(map(str, sorted(op_set))) or 'normalizer/range/canary'
        hit = names.get(site)
        evidence = (f"menu-x1 producer-first-hit.tsv rank {hit['rank']} {hit['call_chain']}" if hit else '')
        if edge == 'table jump':
            add(site, 'Resolve relative decoder jump table', 'stock-safe', f'{len(set(dst))} unique candidate targets (op {parent})',
                'Static CFG only; a candidate need not be executed or reachable for every input.', status='closed')
        elif dst in CPU_CALLEES:
            add(site, CPU_CALLEES[dst], 'stock-safe', f'{edge} {dst:08X} (op {parent})',
                'No renderer work performed at this endpoint.', status='closed')
        else:
            op2 = site in OP2_LEAVES
            add(site, (f'Decoder {edge} {dst:08X}' if isinstance(dst, int) else f'Decoder {edge} {dst}'),
                'native' if op2 else 'guarded', f'reachable in static op {parent}',
                'Elide DCC retile for admitted op 2, preserve invalidation.' if op2 else SOURCE,
                status='closed' if op2 else 'open', evidence=evidence, observed=bool(hit))
    existing = {int(row['site_elf'], 16) for row in rows}
    for bounds, label in ROLLOVER_WALKS.items():
        for site, (dst, edge) in sorted(walk(bounds[0], bounds).items()):
            if site in existing:
                continue
            cpu = dst in CPU_CALLEES or dst in (0xE8C1F0, 0x1000, 0x1050, 0x8F670E0)
            hit = names.get(site)
            evidence = f"menu-x1 producer-first-hit.tsv rank {hit['rank']} {hit['call_chain']}" if hit else ''
            add(site, f'{label} {edge} {dst:08X}' if isinstance(dst, int) else f'{label} {edge} {dst}',
                'stock-safe' if cpu else 'uncovered', f'static alternative in {bounds[0]:08X}',
                'Stock canary or CPU lock/wait helper (not proof of a signal).' if cpu else
                'Capture actual caller/node owner, selected span mode, label/stamp receipt and retired block if reached.',
                root=R, owner='stock rollover', status='closed' if cpu else 'open',
                evidence=evidence, observed=bool(hit))

    cuts = dict(WINDOWS + ANCHORS)
    cuts.update({0x11F7771: 'e86acdebfe', 0x11F7998: 'e8b3e6ba02', 0xB46E5: '4c898578ffffff'})
    sizes = {site: len(raw)//2 for site,raw in cuts.items()}
    sizes.update({site: n for site,(_,n,_) in FIXED_SITES.items() if site not in sizes})
    code = elf_bytes(elf, sizes)
    assert {site: code[site].hex() for site in cuts} == cuts
    with pefile.PE(str(staged), fast_load=True) as pe:
        for site in (*dict(ANCHORS), 0x11F7771, 0x11F7998):
            at = site+0x10000
            mounted = pe.get_data(at, sizes[site])
            if site in SYNC:
                assert mounted[0] == 0xE9
                thunk = at+5+struct.unpack_from('<i', mounted, 1)[0]
                assert pe.get_section_by_rva(thunk).Name.rstrip(b'\0') == b'.svtext'
            else:
                assert mounted == code[site], hex(site)
        for site in (*dict(WINDOWS), 0xB46E5):
            rva = site + 0x10000
            jmp = pe.get_data(rva, 5)
            assert jmp[0] == 0xE9
            thunk = rva+5+struct.unpack_from('<i',jmp,1)[0]
            assert pe.get_section_by_rva(thunk).Name.rstrip(b'\0') == b'.svtext'
            if site == 0x22DF0:
                args = bytes.fromhex('488b73784c89fa4c8b9c2400020000418b0b4c8b45084989d9')
                assert pe.get_data(thunk, 384).count(args) == 1
    assert 0x4098A in walk(0x23A54, DEFERRED_BYTES, (0x23593,))
    assert all(r['fix_status'] in ('open', 'closed') for r in rows)
    with (census / 'r28-gates-u2.tsv').open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=FIELDS, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(sorted(rows, key=lambda r: (r['root'], r['site_elf'], r['function'])))
    queue = {'package': 'r28-u2', 'items': [
        dict(elf_va=f'{site:08X}', name=name, expected_elf_head_hex=code[site].hex(),
             comment=comment + ' Static evidence; see r28-u2 census for reachability limits.')
        for site,(name,_,comment) in FIXED_SITES.items()
    ]}
    (target / 'ida-queue-r28-u2.json').write_text(json.dumps(queue, indent=2)+'\n', encoding='utf-8')
    print(dict(sorted(Counter((r['kind'], r['fix_status']) for r in rows).items())), len(rows))
    print('ELF anchors and decoder table, attached deferred ABI and open rollover primitive bytes verified.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('main_repo', type=Path)
    parser.add_argument('staged_pe', type=Path)
    args = parser.parse_args()
    main(args.main_repo, args.staged_pe)
