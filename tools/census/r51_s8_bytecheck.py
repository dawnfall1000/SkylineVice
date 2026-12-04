"""Offline r51-s8 anchors, call-edge checks and canonical IDA queue generation."""
import argparse
import json
from pathlib import Path
import struct
import pefile

ANCHORS = {
    0x0148C4D0: ('554889e541574156', 'CreateRetailPointerSlotAuxRecord', 'Existing name: stock 0x20 shell, 2C4 tag, and borrowed acceleration-storage pointer in console slot; not an encoded ordinary buffer V#.'),
    0x0148C511: ('e8da3ac9fe498946184889184c897808', 'PublishRetailAccelerationPointerAuxSlot', 'Pool pop, shell+18, slot[0]=backing pointer, slot[1]=0. Only direct caller of constructor is 014A2C8E; native cut belongs upstream of console storage sizing.'),
    0x014A2AA0: ('554889e541574156', 'ProvisionAccelerationBucketStorage', 'Candidate name from storage sizing and BLAS sibling; early exit if first aux already published, loop on owner+10C, per-lane count from owner+88. Exact AS class and all consumer/retire paths unverified.'),
    0x014A2C7A: ('e8612eedff', 'QueryRetailAccelerationBucketStorageSizes', 'EDI carries the packed request: count in low 26 bits and 2-bit lane selector at 26. RBP-38/RBP-40 are output sizes.'),
    0x014A2C83: ('e8f8fe7701', 'AllocRetailAccelerationBucketStorage', 'Uses size from RBP-38, not the scratch out-slot at RBP-40. Same 256-byte alignment allocator as the independent unit-geometry AS build allocation.'),
    0x014A2C8E: ('e83d98feff488b7db8488b4f084a8904f9', 'PublishRetailAccelerationBucketAuxShell', 'Stock continuation publishes returned shell in [owner+8][lane]; 014A2CA9 separately stores backing in a 0x68-byte lane record rooted at owner+18.'),
    0x01375AE0: ('554889e541574156', 'GetRetailAccelerationBucketStorageSizes', 'Calls paired 013666F0 / 01365FF0 size helpers also used by the typed triangle geometry path at 01364A80. Helpers return status F when [E7C217D]!=1 without writing sizes.'),
    0x02C22B80: ('554889e541574156', 'AllocRetailRenderBucketAligned256', 'Allocates requested size from E7911C0 provider with alignment 256; zero or failed result takes INT 41. Caller 02C22B4D provides independently recovered triangle geometry evidence.'),
    0x0260A56B: ('e8203bbdfe', 'BindFireVolumeStencilPassFirstBranch', 'Both live branches select D82F1A0 and variation 0. Selector cells A1 and A2 only feed warmup here.'),
    0x0260AA8C: ('e8ff35bdfe', 'BindFireVolumeStencilPassSecondBranch', 'Selects D82F1A0 and variation 0, not checkfalse/checktrue. Native bindings still unproven.'),
    0x0120E20C: ('e81f06e6fe', 'DrawBoundVertexRecordAuto', 'DRAW-AUTO(ctx,[record+0],0) with primitive 5, one stream. Record B423800 is only three of this helper\'s five direct callers; qualify by pass and shell identity.'),
    0x0260A893: ('e83810befe', 'SelectFireVolumePassAttachments', 'Target selection, not the native draw site.'),
}

EXTRA = {
    0x00120016: '488b1d63ec290e',
    0x00120072: 'cd41',
    0x013666F0: '803d86ba450d01',
    0x01365FF0: '803d86c1450d01',
    0x0120E17A: '498b4e080fb7510c',
    0x08516AE0: '488d053923e801488907c3',
}
CALLS = {0x0148C511: 0x0011FFF0, 0x014A2C7A: 0x01375AE0, 0x014A2C83: 0x02C22B80,
         0x014A2C8E: 0x0148C4D0, 0x0260A56B: 0x011DE090, 0x0260AA8C: 0x011DE090,
         0x0120E20C: 0x0006E830, 0x0260A893: 0x011EB8D0}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('elf', type=Path)
    p.add_argument('stock_pe', type=Path)
    p.add_argument('staged_pe', type=Path)
    p.add_argument('--queue', type=Path)
    a = p.parse_args()
    elf = a.elf.open('rb')
    progs, width, count = struct.unpack_from('<Q14xHH', elf.read(64), 32)
    elf.seek(progs)
    segments = [struct.unpack_from('<II6Q', elf.read(width)) for _ in range(count)]
    stock, staged = [pefile.PE(str(x), fast_load=True) for x in (a.stock_pe, a.staged_pe)]
    rows = {va: val[0] for va, val in ANCHORS.items()} | EXTRA
    for va, hx in rows.items():
        expected = bytes.fromhex(hx)
        off, vaddr = next((off, v) for kind, _, off, v, _, size, _, _ in segments
                          if kind == 1 and v <= va and va + len(expected) <= v + size)
        elf.seek(off + va - vaddr)
        data = elf.read(len(expected))
        assert data == expected == stock.get_data(va + 0x10000, len(expected)), (hex(va), data.hex())
        if va in CALLS:
            assert data[0] == 0xe8 and va + 5 + struct.unpack_from('<i', data, 1)[0] == CALLS[va], hex(va)
    for va, patched in [(0x0148C511, False), (0x014A2C7A, False), (0x014A2C83, False),
                        (0x014A2C8E, False), (0x0260A56B, False), (0x0260AA8C, False),
                        (0x0120E20C, False), (0x0120E17A, True)]:
        hx = bytes.fromhex(rows[va]); data = staged.get_data(va + 0x10000, len(hx))
        assert (data[0] == 0xe9 if patched else data == hx), (hex(va), data.hex())
    for va in (0x0006E830, 0x011DE090):
        print(f'r49 PE {va:#010x}: {staged.get_data(va + 0x10000, 8).hex()}')
    if a.queue:
        a.queue.write_text(json.dumps([
            {'va': f'{va:08X}', 'name': name, 'kind': 'function' if bytes.fromhex(hx)[0] == 0x55 else 'instruction',
             'expected_bytes': hx, 'comment': comment} for va, (hx, name, comment) in ANCHORS.items()
        ], indent=2) + '\n', encoding='utf-8')
    print(f'{len(rows)} exact ELF/stock PE windows, {len(CALLS)} direct edges, 8 staged windows')

if __name__ == '__main__':
    main()
