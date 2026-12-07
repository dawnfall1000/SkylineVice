"""Verify r51-s6 command-span boundaries in ELF and PEs without running them."""

import argparse
import json
from pathlib import Path
import re
import struct

import pefile

# ELF VA, original head, name, evidence/limit. Names describe stock,
# not native replacement or observed execution.
ANCHORS = (
    (0x000A5365, 'e876f10000', 'SubmitPassRunnerClosedDcbSpan', 'Stock pass runner 0009B250 already stamped resource generations. Return 000A536A allocates a successor from ctx+12130/40/50/58; not a native continuation.'),
    (0x000B2AB6, '41ff8520210100', 'BeginComputeFlushInlineSpanClose', 'After packed command accounting at 000B2AA6..AB0 (mode 0x02000000), increments ctx+12120 before reading the active node and pending records.'),
    (0x000B2FB4, 'e827150000', 'SubmitComputeFlushClosedDcbSpan', 'Owner 000AF2A0; generation stamping of node+90/+98 list precedes submit; successor allocation starts at 000B2FB9.'),
    (0x000B4585, 'e806651700', 'InterpretDetachedDcbBackingActions', 'Only outer submit depth, nonempty node+90 list. Temporary TLS binding uses the bootstrap alias 0E3BEB70. Not safe to call from native.'),
    (0x000B46B3, 'e828feffff', 'SubmitRecursiveBootstrapDcbSpan', 'Internal recursion from stock submission only; the native boundary does not run this interpreter.'),
    (0x00022F2F, 'e8cc62f408', 'WaitDeferredSelectedVideoOutSlot', 'Normalized range bit 11. Reads title VideoOut handle 0E3BD530 and selected output slot 0E7BB968. Native path uses the acquired primary lease, not an AGC wait.'),
    (0x000235DF, 'c1e012', 'SelectDeferredRangeEvent8CacheAction', 'Extracts raw header bit 7 into per-range cache action; zeroed if the combined group bit-8 event already performed it.'),
    (0x000235F1, '41f7c600020000', 'SelectDeferredRangeEvent10CacheAction', 'Bit 9 drives the second per-range cache action unless group bit 10 already performed it.'),
    (0x000236BC, 'ffe0', 'DispatchDeferredTypedOpcode', 'Bit 29 tagged record; low byte 0..6 indexes signed relative jump table 09D4F178. Typed cases are not range barriers.'),
    (0x0022AABA, '4c8b5f08', 'LoadDetachedActionEngineBacking', 'Action +8 holds an engine resource and action +A holds packed selector. Backing +12 is a console registry ID, not native identity.'),
    (0x002F791F, '41ff8520210100', 'BeginTlsSharedBatchInlineSpanClose', '002F7270 TLS mode and pressure checks precede this; accounting bit 25 set at 002F7915 gate. Subsequent ctx+12170 and legacy resource registry consumers remain.'),
    (0x002F87E2, 'e8f9bcdbff', 'SubmitTlsSharedBatchClosedDcbSpan', '002F7270 via inline close plus resource stamps; 002F87E7 requires old arena and allocates successor.'),
    (0x011F71C3, '41c644241001', 'MarkPrimaryLegacySpanClosing', 'Stock writes active node+10 after setting ctx+12120. Native primary bypasses the node only when no legacy node/span arena is live.'),
    (0x011F7B67, '80be2421010001', 'TestLinkedComputeContextActiveForRollover', 'Parent ctx+12108 selects child; low flag byte nonzero and child +12124 == 1 required. Still refused natively.'),
    (0x011F7B77, 'e874f31100', 'RolloverLinkedComputeContext', 'RDI child+121B0, RSI child. Stock calls only after the parent has submitted and reset CPU state. Child result is not forwarded as parent RAX.'),
    (0x0131605E, '41ff8520210100', 'BeginTlsBatchRetirementInlineSpanClose', '01315AA0 TLS batch retirement/credits at 01315F63..016008 precede pressure/mode checks. ColorPicker return chain is one static caller, not sole owner.'),
    (0x01316544, 'e897dfd9fe', 'SubmitTlsBatchRetirementClosedDcbSpan', '01315AA0 records/deferred and legacy registry side effects already happened. Return 01316549 requires a successor in the old arena.'),
    (0x01316F1F, 'c6411001', 'MarkAcbNodeClosing', 'Stock child close requires a current node even for zero payload. RDI child+121B0, RSI child on parent edge.'),
    (0x0131701E, 'e8fd692700', 'PublishClosedAcbAggregate', 'Node+68 nonzero edge; consumes child+48BE0/48BE8 and accounting/lane. Existing native ticket needs a typed admitted producer.'),
    (0x0131702C, 'e89f3dfcff', 'RetireEmptyLegacyAcbNode', 'Zero node+68 still closes the stock storage node and clears pending retire chains afterward. Not a no-op.'),
    (0x013175B1, 'e8fa891801', 'DrainRolloverAcbAccessRecords', 'ACB+c080 count positive gate; records are at ACB+80. Stock clears count and companion after this drain.'),
    (0x08BD0FDB, '8a05afcb5105', 'ReadRenderWorkerStartupGate', 'Reads 0E0EDB90 controlling creation of 08BD10E0. Value 1 witnessed elsewhere r49; not evidence that worker submit paths ran.'),
    (0x08BD1E8E, '498b7e18', 'WaitBeforeSubmittingQueuedWorkerSpan', 'Common join after both old-credit branches; the high branch may have clobbered EAX. Slot+18 is the event input.'),
    (0x08BD1EB2, 'e829264ef7', 'SubmitQueuedWorkerEventSpan', 'Node comes from slot+10. Installs callback 08BC4140 and slot at node+18/+20; continuation also invokes callback with slot.'),
    (0x08BD240F, '4c89f7', 'BeginWorkerActiveContextSpanClose', 'Worker ctx byte +0C == 1; entry calls 085230F0 then closes stock command storage.'),
    (0x08BD24D2, 'e809204ef7', 'SubmitWorkerActiveContextClosedSpan', 'Continuation writes ctx+49065/66 then clears TLS owner and returns job node and credits to work queue.'),
)

SUBMIT_CALLERS = (0x000A5365, 0x000B2FB4, 0x000B46B3, 0x002F87E2, 0x011F7771,
                  0x01316544, 0x08522217, 0x08BD1EB2, 0x08BD24D2)
TYPED_TABLE = 0x09D4F178
TYPED_TARGETS = (0x236BE, 0x23B96, 0x23A54, 0x23AE4, 0x2374A, 0x23C01, 0x23F08)
WITNESS_SITES = {0x011F7180, 0x000B44E0, 0x01316EF0, 0x08BD1E87, 0x08BD240F}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('elf', 'stock', 'staged'):
        parser.add_argument(arg, type=Path)
    parser.add_argument('--ida-queue', type=Path)
    args = parser.parse_args()

    with (args.elf.open('rb') as binary, pefile.PE(str(args.stock), fast_load=True) as stock,
          pefile.PE(str(args.staged), fast_load=True) as stage):
        header = binary.read(0x40)
        assert header[:5] == b'\x7fELF\x02'
        ph = struct.unpack_from('<Q', header, 0x20)[0]
        stride, count = struct.unpack_from('<HH', header, 0x36)
        loads = []
        for i in range(count):
            binary.seek(ph + i * stride)
            row = struct.unpack('<IIQQQQQQ', binary.read(56))
            if row[0] == 1:
                loads.append(row)

        def elf(va, size):
            off = next(off + va - base for _, _, off, base, _, length, _, _ in loads
                       if base <= va and va + size <= base + length)
            binary.seek(off)
            return binary.read(size)

        def both(va, expected):
            assert elf(va, len(expected)) == expected, f'{va:08X}: ELF mismatch'
            assert stock.get_data(va + 0x10000, len(expected)) == expected, f'{va:08X}: stock PE mismatch'

        preserved = set()
        for va, head, *_ in ANCHORS:
            raw = bytes.fromhex(head)
            both(va, raw)
            if stage.get_data(va + 0x10000, len(raw)) == raw:
                preserved.add(va)

        for va in SUBMIT_CALLERS:
            raw = elf(va, 5)
            both(va, raw)
            assert raw[0] == 0xE8 and va + 5 + struct.unpack_from('<i', raw, 1)[0] == 0xB44E0
            assert stage.get_data(va + 0x10000, 5) == raw, f'{va:08X}: caller detoured; re-judge'

        for va in (0xB44E0, 0x11F7180, 0x22DF0):
            assert stage.get_data(va + 0x10000, 1) == b'\xe9', f'{va:08X}: missing guard'
        for va in (0x22AA90, 0x1316EF0, 0x08BD1E8E, 0x08BD240F):
            assert stage.get_data(va + 0x10000, 6) == elf(va, 6), f'{va:08X}: new detour'

        table_bytes = elf(TYPED_TABLE, 4 * len(TYPED_TARGETS))
        both(TYPED_TABLE, table_bytes)
        assert tuple(TYPED_TABLE + d for d in struct.unpack('<7i', table_bytes)) == TYPED_TARGETS

    witness = Path(__file__).with_name('r51-s6-command-span.cdb').read_text(encoding='ascii')
    probes = {}
    for line in witness.splitlines():
        if line.startswith('$$'):
            assert ';' not in line
        if m := re.match(r'^bp(\d+) retail\+0x([0-9a-f]+) ', line):
            bid, rva = int(m[1]), int(m[2], 16)
            assert bid not in probes and line.endswith(f'bc {bid}; gc"')
            assert line.count('{') == line.count('}')
            probes[bid] = rva - 0x10000
    assert set(probes.values()) == WITNESS_SITES and len(probes) == len(WITNESS_SITES)

    if args.ida_queue:
        items = [dict(va=f'{va:08X}', name=name, kind='code', expected_bytes=head, comment=note)
                 for va, head, name, note in ANCHORS]
        items.append(dict(va=f'{TYPED_TABLE:08X}', name='DeferredTypedOpcodeRel32Table', kind='data',
                          expected_bytes=table_bytes.hex(), comment='Seven signed relative entries for 000236BC; indices correspond to low-byte typed opcodes 0..6.'))
        args.ida_queue.write_text(json.dumps(items, indent=2) + '\n', encoding='utf-8')
    changed = sorted({va for va, *_ in ANCHORS} - preserved)
    print(f'{len(ANCHORS)} ELF/stock anchors, {len(SUBMIT_CALLERS)} intact direct submit edges, '
          f'{len(TYPED_TARGETS)} typed handlers, {len(probes)} witness sites, '\
          f'{len(preserved)} preserved staged anchors; changed anchors: {[f"{va:08X}" for va in changed]}')


if __name__ == '__main__':
    main()
