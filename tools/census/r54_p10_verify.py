"""Verify r54-p10's offline submit and deferred records evidence. Never runs the title."""

import argparse
import csv
import io
import json
from pathlib import Path
import struct
import subprocess

from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_GRP_CALL, CS_GRP_JUMP
from capstone.x86_const import X86_OP_IMM
import pefile

from r53_g4_verify import BIAS, program_headers

REF = 'rendermap/r21-p16:target/census/menu-path-tree.tsv'
# These are saved return PCs adjacent to the sampled frame, not sampled PCs.
OBSERVED_SUBMIT = {
    0x000B46B3: 'svtr:stack:109242',
    0x011F7771: 'svtr:stack:108393',
    0x08522217: 'svtr:stack:589',
    0x08BD1EB2: 'svtr:stack:109246',
    0x08BD24D2: 'svtr:stack:109239',
}
DIRECT_SUBMIT = set(OBSERVED_SUBMIT) | {0x000A5365, 0x000B2FB4, 0x002F87E2, 0x01316544}
ANCHORS = (
    (0x03CF1708, '4885c07478', 'TestResourceOperationBeforeSpanReceipt',
     'Result of 03CF1810 is the resource operation object, not the command receipt. Zero skips the rollover/wait; wrapper returns R14.'),
    (0x03CF1724, '807f0c017529', None,
     'Active renderer takes accounting-mode guard and rollover; inactive renderer loads last lane-0 stamp.'),
    (0x03CF1749, 'e8325a50fd', None,
     'Passes child flag 1 for stock rollover; receipt passed to wait via 03CF174E/1765. Stock reference reaches this edge (stack:108393).'),
    (0x08BD1D08, '49895c1610', 'InitializeQueuedWorkerSpanNodeSlot',
     '08BD1CE0 zeroes EBX; initialize slot+10 to null before enqueueing the slot, not a publication of completed work.'),
    (0x08BD1DFE, '4c8934c1', 'EnqueueWorkerJobSlotForRecording',
     'Enqueue slot pointer in queue 0E6B48F0; copied out at 08BBD0CF, not the same as publishing slot+10.'),
    (0x08BBD0CF, '4c8b34c1', 'DequeueWorkerJobSlotForRecording',
     '08BBCF30 loads the same queue and saves the non-null slot at RBP-D8 for node handoff at 08BC1C6A.'),
    (0x08BBEF53, '41ff5508', 'InvokeQueuedWorkerJobOperation',
     'Candidate logical job producer in 08BBCF30: slot job callback +8 receives logical values +10/+18. Actual selected target was not retained.'),
    (0x08BC1BC9, 'e8122b69f7', None,
     'Close queued worker span with ESI=0; unlike the worker current-span exit, this prepares a node for publication rather than submitting directly.'),
    (0x08BC1C6A, '4989442410', 'PublishClosedWorkerSpanToEventSlot',
     '08BBCF30 stores RAX from the close to saved queue slot+10; first submit-side load is 08BD1EA6. Worker/storage retirement is distinct.'),
    (0x08BC1CC9, '41c644242001', 'MarkQueuedWorkerSlotProducerDone',
     'After node publication and CPU job recycling, sets slot+20 and handles packed credits; this is not GPU completion.'),
    (0x08BD1E81, 'f0410fc14628', None,
     'XADD adds 0x02000000 to slot+0x28 and returns previous credits; both credit branches reach the slot event wait.'),
    (0x08BD1ECA, '418b462841816628ffffff0f', 'ExtractQueuedWorkerWaiterAndKeepCredits',
     'High old-credit route strips waiter bits and signals the indexed event before the common worker wait; no GPU completion implied.'),
    (0x08BD1EF3, 'eb99', 'JoinQueuedWorkerSubmitAfterWaiterSignal',
     'High-credit route rejoins 08BD1E8E, before the same 08BD1EB2 direct submit as the lower-credit route.'),
    (0x08BD1EAA, '48895f184c897720', None,
     'Writes CPU credit callback and slot to node +18/+20. Generic submit can publish this callback with a queue completion record; preserve the separate post-call CPU credit.'),
    (0x08BD241F, 'e8bc2268f7', None,
     'Active worker closes its logical state through 002546E0 before it closes node storage; not the event-slot submit path.'),
    (0x000B455B, '4c8b7b304d85ff743c', None,
     'Outer submit reads node+90 action list; an empty list jumps to the independent global bootstrap rearm test.'),
    (0x000B45A0, '803dd1a5300e01', 'TestBootstrapSpanRearmWithoutDetachedAction',
     'Independent global rearm allows bootstrap recursion even without a detached action; stack:109242 does not by itself prove a nonempty +90.'),
    (0x000B47DD, '4d896f18', 'AttachDcbCompletionStampToRetireRecord',
     'Stock associates retirement records with R13 stamp; separate from synchronous return and the worker credit continuation.'),
    (0x011F7B90, '4c89e0', None,
     'Parent returns its saved receipt even after active-child rollover.'),
    (0x03B2A180, '40887738', None,
     'Publishes companion lane at ACB+38 / context+121E8 after constructor bitmap selection. Do not infer the selected lane from worker ordinal.'),
    (0x08BC1E90, 'e83b593a00', None,
     'Signals bit 1 on the saved request slot+18 after the producer publication; not a GPU fence.'),
    (0x01316FE9, '83796800410fb696e8210100', None,
     'Tests command dwords and loads child lane from ctx+121E8. Command occupancy and retirement are different.'),
    (0x013170C7, 'c743d800000000', 'ResetChildAcbSuccessorCreditCount',
     'After node publication reset old accumulation then apply packed credits via 0131711C or 01317165.'),
    (0x0131724C, '41ff4d20', 'RetireChildAcbOldCreditOwner',
     'On final local reference, clears +40, appends owner to successor chain and increments its credit count; not queue-completion proof.'),
    (0x012DAE1F, 'f0480fc70f', 'CheckEmptyAcbCloseEpochSlot',
     'Zero payload close checks a modulo-64 sequence slot through CMPXCHG16B; only the console ring, not an actual GPU receipt.'),
    (0x012DAFEA, '48895018', 'MarkEmptyAcbRetireRecordWithoutNewStamp',
     'Uses -1 for this ordinary empty-ACB retire record, with other tags handled separately by the adjacent branch.'),
    (0x012DAF1F, 'e9dc9a2407', 'ReclaimClosedAcbStorageEpoch',
     'Tail-calls 08524A00 with node storage and packed sequence+offset after retiring node chains; zero dwords does not skip ring reclamation.'),
    (0x08524A35, '41890c06', None,
     'Marks the old ring record closed with bit 31 before atomic cursor advancement.'),
    (0x0249FFDC, 'e84f3cdbfd', 'SortAcbAccessRecordsBeforeGroupDrain',
     'Sort 24-byte access records at 0249FFB0, then split on header>>30.'),
    (0x024A0031, 'e95a33dbfd', 'DrainFinalAcbAccessSortGroup',
     'Final tail group uses 00253390, not the DCB typed jump table 09D4F178.'),
    (0x024A0054, 'e83733dbfd', 'DrainIntermediateAcbAccessSortGroup',
     'Intermediate groups also use 00253390; retain ordering across stock sort-group boundaries.'),
    (0x0025343E, '41f7c500000020', 'PartitionAcbAccessAtTypedRecord',
     'Tag bit 29 enters distinct interval-flush path to 00253B4E. It is not a DCB pixel-work opcode here.'),
    (0x00253B67, 'f7c600000020751d', 'SkipTypedAcbHeaderInRangeFlagFold',
     'Tagged records do not contribute range flags or get dispatched as content by this ACB consumer.'),
    (0x00253B75, '0d80030200', None,
     'For non-tagged ranges, bit 5 folds in 0x20380 and bit 6 contributes 0x20. Bit 0 separately selects ACB event 7.'),
    (0x0023B035, '0f8213010000', 'CheckAcbAccessRecordAppendCapacity',
     '0023B010 starts by checking count against 0x800. Normal append jumps to 0023B14E; at capacity the same ACB list reaches the DCB content interpreter.'),
    (0x0023B0B1, 'e82a77deff', 'DrainAcbAccessOverflowIntermediateGroup',
     'Capacity drain uses 000227E0, not the cache-only 00253390 called by child rollover.'),
    (0x0023B0D5, 'e80677deff', 'DrainAcbAccessOverflowFinalGroup',
     'Capacity drain also sends the final sort group to 000227E0, then clears count and companion before appending.'),
    (0x0023B18B, '498b7e18', None,
     'ACB writer loads pointer to the 48-bit selection, distinct from backing at input+10.'),
    (0x002468AE, '48094120', None,
     'DCB writer dirties the issuing renderer context after count publish. The ACB tagged publisher dirties its own context at 0023B1CF.'),
    (0x0002DD08, 'f68353070000b0', 'CheckDeferredColorClearControlBeforeMaterialize',
     'One last gate before 0002DDBC in the stock opcode-0 path. 0002DDBC is stack-backed, not independent evidence of the original enqueue producer.'),
    (0x0002DDCF, '490986a8fdffff', None,
     'First CPU invalidation after conditional op-0 materialization. Keep through translated producer and actual consumer dependencies.'),
)
IMPORTS = {
    0x08F68D90: b'UglJIZjGssM#a#Y',  # driver submit DCB
    0x08F68E60: b'0fWWK5uG9rQ#Z#X',  # EOP patch address
    0x08F68E70: b'MlEw1feXcjg#Z#X',  # EOP patch data
    0x08F68FA0: b'KT-hTp-Ch14#Z#X',  # ACB acquire
    0x08F68FD0: b'cFazmnXpJOE#Z#X',  # ACB event write
}


def verify_reference():
    data = subprocess.run(['git', 'show', REF], check=True, stdout=subprocess.PIPE).stdout
    rows = list(csv.DictReader(io.StringIO(data.decode('utf-8-sig')), delimiter='\t'))
    prefix = ' <- 000B44E0 SubmitRendererCommandSpan@'
    observed = set()
    for row in rows:
        chain = row['call_chain']
        # An immediately adjacent caller of B44E0 proves which stock E8 ran.
        for item, caller in zip(chain.split(' <- '), chain.split(' <- ')[1:]):
            if item.startswith(prefix[4:]):
                observed.add(int(caller.rsplit('@', 1)[1], 16) - 5)
    assert observed == set(OBSERVED_SUBMIT), sorted(map(hex, observed))
    for site, sample in OBSERVED_SUBMIT.items():
        assert any(row['chain_id'] == sample and prefix in row['call_chain']
                   and f'@{site + 5:08X}' in row['call_chain'] for row in rows), sample
    assert any(row['chain_id'] == 'svtr:stack:4142' and row['producer_va'] == '0002DDBC'
               and '@0002DDC1' in row['call_chain'] for row in rows)
    for site, sample in ((0x00253BA5, 108603), (0x00253BC0, 108601)):
        assert any(row['chain_id'] == f'svtr:stack:{sample}' and row['producer_va'] == f'{site:08X}'
                   and '00B76890@00B768D6' in row['call_chain'] for row in rows)
    return len(rows)


def verify_images(elf_path, stock_path, stage_path):
    with (elf_path.open('rb') as elf, pefile.PE(str(stock_path), fast_load=True) as stock,
          pefile.PE(str(stage_path), fast_load=True) as stage):
        headers = list(program_headers(elf))
        loads = [(addr, off, size) for kind, _, off, addr, _, size, _, _ in headers if kind == 1]

        def source(va, count):
            off = next(f + va - base for base, f, size in loads
                       if base <= va and va + count <= base + size)
            elf.seek(off)
            return elf.read(count)

        def compare(va, expected):
            assert source(va, len(expected)) == expected, f'{va:08X}: ELF changed'
            assert stock.get_data(va + BIAS, len(expected)) == expected, f'{va:08X}: stock PE changed'

        def stage_eq(va, expected):
            assert stage.get_data(va + BIAS, len(expected)) == expected, f'{va:08X}: stage changed'

        for va, hex_bytes, _, _ in ANCHORS:
            raw = bytes.fromhex(hex_bytes)
            compare(va, raw)
            stage_eq(va, raw)
        for va in DIRECT_SUBMIT:
            raw = b'\xe8' + struct.pack('<i', 0x000B44E0 - va - 5)
            compare(va, raw)
            stage_eq(va, raw)
        for va in (0x000B44E0, 0x011F7180, 0x0158DA20, 0x012DADD0, 0x0002DDBC):
            stage_eq(va, b'\xe9')

        # Decoder closure: no other direct or indirect calls, and all jumps
        # stay within the fully decoded ACB access fold. Check its stock image
        # as one unit; the two import callsites may have staged owner guards.
        lo, hi = 0x00253390, 0x00253C28
        body = source(lo, hi - lo)
        compare(lo, body)
        md = Cs(CS_ARCH_X86, CS_MODE_64)
        md.detail = True
        insns = list(md.disasm(body, lo))
        assert sum(i.size for i in insns) == len(body)
        starts = {i.address for i in insns}
        calls = {}
        for i in insns:
            if i.group(CS_GRP_CALL):
                assert i.operands[0].type == X86_OP_IMM
                calls[i.address] = i.operands[0].imm
            if i.group(CS_GRP_JUMP):
                assert i.operands[0].type == X86_OP_IMM and i.operands[0].imm in starts
        assert calls == {0x00253BA5: 0x08F68FD0, 0x00253BC0: 0x08F68FA0, 0x00253BE7: 0x08F68A00}
        for site in calls.keys() - {0x00253BE7}:
            stage_eq(site, b'\xe9')
        for va in (0x03CF1749, 0x011F7B77, 0x013175B1, 0x0131701E, 0x0131702C):
            assert source(va, 1) == b'\xe8'
            stage_eq(va, source(va, 5))

        _, _, dyn_off, _, _, dyn_size, _, _ = next(h for h in headers if h[0] == 2)
        elf.seek(dyn_off)
        tags = dict(struct.iter_unpack('<QQ', elf.read(dyn_size)))
        reloc = {slot: info >> 32 for slot, info, _ in struct.iter_unpack('<QQq', source(tags[23], tags[2]))}
        for va, nid in IMPORTS.items():
            plt = source(va, 6)
            compare(va, plt)
            stage_eq(va, plt)
            assert plt[:2] == b'\xff\x25'
            slot = va + 6 + struct.unpack_from('<i', plt, 2)[0]
            name_off, = struct.unpack('<I', source(tags[6] + 24 * reloc[slot], 4))
            assert source(tags[5] + name_off, len(nid) + 1) == nid + b'\0', hex(va)

    return [dict(va=f'{va:08X}', name=name, kind='code', expected_bytes=raw, comment=note)
            for va, raw, name, note in ANCHORS if name is not None]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('elf', 'stock', 'staged'):
        parser.add_argument(name, type=Path)
    parser.add_argument('--ida-queue', type=Path)
    args = parser.parse_args()
    reference_rows = verify_reference()
    queue = verify_images(args.elf, args.stock, args.staged)
    if args.ida_queue:
        args.ida_queue.write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8')
    print(f'{reference_rows} retained reference rows; {len(OBSERVED_SUBMIT)} stock submit returns; '
          f'{len(DIRECT_SUBMIT)} unchanged direct calls; {len(ANCHORS)} anchors; '
          f'closed ACB decoder CFG; {len(IMPORTS)} retail NIDs; {len(queue)} IDA annotations')


if __name__ == '__main__':
    main()
