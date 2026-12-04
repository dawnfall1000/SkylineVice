"""Offline byte receipts for r53-g4's command-span walk; no PE execution."""

import argparse
import json
from pathlib import Path
import struct

import pefile


# ELF VA, original bytes, IDA candidate name (None for already named/anchor-only), evidence.
ANCHORS = (
    (0x00022EB2, '4c898390050000', 'RememberLastRangeAcquireBit4',
     'Prepass mask 09C7D4F4 lane 1 is 0x10. The last matching record is compared at 23569/23681.'),
    (0x00023482, '448d1cc8', 'ComposeNormalizedLowRangeAccessBits',
     'Nonzero active interval counters +660/664/668/66C form low bits 0..3.'),
    (0x00023503, 'c1e704', 'ComposeNormalizedBit4RangeAccess',
     'Bit 4 propagated from the next interval lane; next store at 23543.'),
    (0x00023154, 'c4e37914c008', 'SelectLowRangeGlobalAcquire',
     '09C95500 lane 2 is 2. Combines with bit 2 at 23168 etc. and only issues cache acquire.'),
    (0x0002315A, 'c4c37914c60c', 'SelectLowRangeLocalDcbEvent',
     '09C95500 lane 3 is 1. Its release/wait uses the same DCB label/sequence (232F1/232F5 and 2331B/23343).'),
    (0x000232CC, '41f6c601', None, 'Bit 0 local DCB event gate.'),
    (0x000232F1, '458b75784d8b6570', None, 'Load DCB-local sequence and label.'),
    (0x0002326B, 'e8005ef408', None, 'Global acquire for low flags.'),
    (0x0002331B, 'e8205cf408', None, 'Same-DCB release.'),
    (0x00023343, 'e8985ef408', None, 'Same-DCB wait on that release.'),
    (0x00023569, '483b8390050000', None, 'Last marked range changes the AcquireMem range/scope.'),
    (0x00023681, '483b8390050000', None, 'Last marked range selects command-engine handback.'),
    (0x00023FDF, 'e8ec51f408', None, 'Parser stall when the last marked range has no acquire to hand back.'),
    (0x0003192D, '418b074421f083f808', 'FindBit3NonTypedRangeForCacheAcquire',
     'Mask 0x20000008 rejects typed records; 31938/3193C load interval; 31959 only issues AcquireMem.'),
    (0x00031959, 'e81277f308', None, 'Address-and-length acquire for bit 3.'),
    (0x0113C928, '84c0', None, 'First native binding observation label; not a TLS writer.'),
    (0x0851BF03, '488998d8ffffff', None, 'Stock renderer TLS writer; native device redirection skips it.'),
    (0x019891B0, 'e8cb1a8100', None, 'Stock primary context arena start, skipped by the admitted native begin.'),
    (0x0219ADD8, '48898370210100', None, 'Initial stock command node publication with action tails already seeded.'),
    (0x011F7853, '48898370210100', 'PublishRolloverSuccessorCommandNode',
     'Stock rollover installs successor node; distinct from the DCB base update at 011F79B6.'),
    (0x0023FA55, '48891848899ff0250100', 'LinkDetachedBackingActionTail',
     'Append to the context tail seeded from node+90 by 0219ADBF, then advance ctx+125F0. One writer, not a proof of selected action.'),
    (0x0022AAEC, '488b7f0a', None, 'Packed selector load overlaps the +8 backing load in the stock representation.'),
    (0x0023B199, '8d8c0e00000020', 'EncodeTypedAcbAccessRecordHeader',
     '23AF10 family builds bit 29 tag with low-byte opcode and high group; count at ACB+C080, not primary list.'),
    (0x0023B1C8, '4489a380c00000', 'PublishTypedAcbAccessCount',
     'After both operands and preincrement ordinal; consumed by child close 013175B1.'),
    (0x00246864, '8d8c1100000020', 'EncodeTypedDcbAccessRecordHeader',
     '240EF0 family builds bit 29 tag with opcode; record+8/+C selector, +10 backing; 2468A7 publishes count.'),
    (0x002468A7, '44898990e60100', 'PublishTypedDcbAccessCount',
     'Writes primary list count at context+1E690; child list is a separate publication.'),
    (0x013170B9, '488943c0', 'PublishRolloverSuccessorAcbNode',
     'Common continuation of payload and zero-payload close; at ACB-40, not the parent DCB node.'),
    (0x08BD1FAA, '488988d8ffffff', 'PublishWorkerActiveRendererContext',
     'Worker path follows 08BD1F74 command storage start, then job execution; not primary TLS ownership.'),
    (0x08BD2767, '488988d8ffffff', 'RepublishWorkerRendererContext',
     'Worker alternative follows 08BD273B command storage start and precedes job vtable slot +18.'),
    (0x08BD1EB7, '4c89f7', 'ResumeQueuedWorkerSpanCpuCredit',
     'Exact direct-submit return. Calls 08BC4140(slot) at 08BD1EBA; RAX is not a GPU receipt.'),
    (0x08BD1015, 'e8165fcbfa', 'StartRetailGraphicsWorkerCallback',
     '08BD0FF0 materializes 08BD10E0 as the callback argument; no direct call xref to callback required.'),
    (0x000236BE, '488b8b88030000', 'DecodeTypedColorMaterialization', 'Opcode 0 decoder entry; 2DDBC is branch-local and remains guarded.'),
    (0x00023B96, '488b8388030000', 'DecodeTypedFillTextureOperation', 'Opcode 1 decoder entry; distinguish metadata fill from a content write.'),
    (0x00023AE4, '488b8388030000', 'DecodeTypedColorDrawOperation', 'Opcode 3 decoder entry; 2C387 is a conditional draw.'),
    (0x0002374A, '488b8388030000', 'DecodeTypedDepthMetadataOperation', 'Opcode 4 decoder entry; distinguish HTILE-only work from logical depth output.'),
    (0x00023C01, '488b8388030000', 'DecodeTypedConditionalDrawOperation', 'Opcode 5 decoder entry; 28D28 is a conditional draw.'),
    (0x00023F08, '488b8388030000', 'DecodeTypedDrawOrZeroFill',
     'Opcode 6: 2F420 is a conditional draw; 2F954/2F9AC use DcbDmaData with src=2, immediate=0, dst=3. Not an image-to-image copy.'),
    (0x0002F89E, '488903', 'SelectTypedZeroFillRegistryBank',
     'Store the destination base entry + 0x7C + 0x50 * u16(entry+0x68) to the decoder local. Distinct from the logical color at entry+0x6C.'),
    (0x0002F954, 'e85797f308', 'EmitTypedOperationZeroFillRun',
     'DcbDmaData WmAc2MEj6Io; destination base + dword index, size is 4 * run, immediate zero. Native owner/range not proved.'),
    (0x0002F9AC, 'e8ff96f308', 'EmitTypedOperationFinalZeroFillRun',
     'Same zero-fill choice for final nonzero run. Advance to logical backing span before allowing a native fill.'),
)
CHANGED_TO_JUMP = {0x00023FDF, 0x0002331B, 0x00023343, 0x00031959}
# Exact NID, library id, module id in the retail dynamic symbol table.
IMPORTS = {
    0x08F68E80: b'W0WEyog0f74#Z#X',  # sceAgcAcquireMemSetEngine
    0x08F68F40: b'wr23dPKyWc0#Z#X',  # sceAgcCbReleaseMem
    0x08F69070: b'57labkp+rSQ#Z#X',  # sceAgcDcbAcquireMem
    0x08F690B0: b'WmAc2MEj6Io#Z#X',  # sceAgcDcbDmaData
    0x08F69130: b'Yw0jKSqop+E#Z#X',  # sceAgcDcbDrawIndexAuto
    0x08F691D0: b'u2T2DiA5hRI#Z#X',  # sceAgcDcbStallCommandBufferParser
    0x08F691E0: b'VmW0Tdpy420#Z#X',  # sceAgcDcbWaitRegMem
}
BIAS = 0x10000


def program_headers(elf):
    header = elf.read(64)
    assert header[:6] == b'\x7fELF\x02\x01'
    offset = struct.unpack_from('<Q', header, 0x20)[0]
    stride, count = struct.unpack_from('<HH', header, 0x36)
    for i in range(count):
        elf.seek(offset + i * stride)
        yield struct.unpack('<II6Q', elf.read(56))


def target(instruction_bytes, va):
    return va + 5 + struct.unpack_from('<i', instruction_bytes, 1)[0]


def verify(elf_file, stock_file, stage_file):
    with (elf_file.open('rb') as elf, pefile.PE(str(stock_file), fast_load=True) as stock,
          pefile.PE(str(stage_file), fast_load=True) as stage):
        headers = list(program_headers(elf))
        loads = [(addr, off, size) for kind, _, off, addr, _, size, _, _ in headers if kind == 1]

        def source(va, count):
            at = next(off + va - base for base, off, size in loads
                      if base <= va and va + count <= base + size)
            elf.seek(at)
            return elf.read(count)

        def both(va, expected):
            assert source(va, len(expected)) == expected, f'{va:08X}: original ELF differs'
            assert stock.get_data(va + BIAS, len(expected)) == expected, f'{va:08X}: stock PE differs'

        def staged(va, count):
            return stage.get_data(va + BIAS, count)

        for va, hex_bytes, _, _ in ANCHORS:
            raw = bytes.fromhex(hex_bytes)
            both(va, raw)
            if va in CHANGED_TO_JUMP:
                assert staged(va, 1) == b'\xe9', f'{va:08X}: missing AGC guard'
            else:
                assert staged(va, len(raw)) == raw, f'{va:08X}: stage changed; re-audit'

        both(0x09C7D4F4, bytes.fromhex('60102004'))
        both(0x09C95500, struct.pack('<4H', 0x800, 8, 2, 1))
        _, _, dyn_offset, _, _, dyn_size, _, _ = next(h for h in headers if h[0] == 2)
        elf.seek(dyn_offset)
        tags = dict(struct.iter_unpack('<QQ', elf.read(dyn_size)))
        reloc = {slot: info >> 32 for slot, info, _ in struct.iter_unpack('<QQq', source(tags[23], tags[2]))}
        for va, nid in IMPORTS.items():
            plt = source(va, 6)
            both(va, plt)
            assert plt[:2] == b'\xff\x25' and staged(va, 6) == plt
            slot = va + 6 + struct.unpack_from('<i', plt, 2)[0]
            sym = reloc[slot]
            name_off, = struct.unpack('<I', source(tags[6] + 24 * sym, 4))
            assert source(tags[5] + name_off, len(nid) + 1) == nid + b'\0', f'{va:08X}: NID differs'
        both(0x0854399C, bytes.fromhex('e8ff42fdff84c07502cd41'))
        device_call = staged(0x0854399C, 11)
        assert device_call[0] == 0xE8 and target(device_call, 0x0854399C) == 0x0417C103
        assert device_call[5:] == bytes.fromhex('84c07502cd41')
        assert staged(0x0417C103, 13).endswith(bytes.fromhex('488b75d8ff25'))
        assert staged(0x019886AF, 1) == b'\xe9'
        assert staged(0x019886B8, 12) == b'\x90' * 12  # no stock TLS load or original setup call
        for va in (0x00022DF0, 0x000B44E0, 0x011F7180, 0x0158DA20, 0x012DADD0):
            assert staged(va, 1) == b'\xe9', f'{va:08X}: missing admission guard'

    return [dict(va=f'{va:08X}', expected_bytes=raw, name=name, kind='code', comment=note)
            for va, raw, name, note in ANCHORS if name is not None]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('elf', 'stock', 'staged'):
        parser.add_argument(arg, type=Path)
    parser.add_argument('--ida-queue', type=Path)
    args = parser.parse_args()
    queue = verify(args.elf, args.stock, args.staged)
    if args.ida_queue:
        args.ida_queue.write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8')
    print(f'{len(ANCHORS)} original/staged checkpoints, two decoder masks, {len(IMPORTS)} retail NIDs, '
          f'primary TLS bypass, five admission entries, {len(queue)} IDA annotations')


if __name__ == '__main__':
    main()
