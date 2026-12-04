"""Rejudge the 17 t5 terrain rows against the pinned ELF and a staged PE.

Offline only: reads bytes, never executes the title or any generated thunk.
The external-atlas coverage here must not close the alternate-job gates.
"""
import argparse
import csv
import hashlib
import json
import mmap
import struct
from collections import Counter
from contextlib import ExitStack
from pathlib import Path


COLS: tuple[str, ...] = tuple(('pkg root site_elf function kind owner condition stock_evidence '
                              'observed_or_static fix_status note').split())
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
PE_SHA = 'f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4'
# Operations have different owners even where they share the stock leaf.
DECISIONS = {
    '0354BD39': ('open', 'uncovered', 'startup_config_bind + terrain raster producer',
        '0197A7F0 serves the config bind. The later nonempty batches use 0354C6ED -> 000FC310 (24-byte vertex reservation), then 0354C8BE -> 011ED3A0 -> 00074A50; not a draw at BD39. No native terrain raster recipe; mounted VS 6341 passes, PS 6100 fails r49 memory preparation at 0x318. Need batch/vertex/target recording and PS lowering; do not infer reachability from the runtime resolver hook.'),
    '0354AB6F': ('witness', 'native', 'startup_row181_terrain_feedback / process 2689',
        'Active cut A982 -> ABBE, native 2689 plus BA48 sampled and BA60 packed storage. New prebuild and work-bit restore. With C373101=1 and C36C2BC>0, correlate native terrain_feedback_process context/generation with BA48 producer and BA60 write/list consumer.'),
    '0354AE19': ('witness', 'native', 'startup_row181_terrain_feedback / list 2690',
        'Active cut AC29 -> AE68, native 2690 plus BA60 and BA50 current slice. With C373101=1 and C36C2BC>0, correlate native terrain_feedback_list generation with 2689 and collect current BA50+50/+54 before rotation.'),
    '0354D139': ('witness', 'native', 'startup_row181_terrain_copy / frame page copy',
        'Active native page-copy cut at D139; selected copy count at CFE6, source BA20 at D007 and destination at D0AB. On count>0, require terrain_page_copy_recorded plus both engine copy origins/backings and the matching active generation.'),
    '0354DB7B': ('open', 'guarded', 'startup_row181_terrain_feedback / s7',
        'Focus is now D6F4 before console work, not the untouched stock call DB7B. Job+0xC==0xC3 selects 2693; native typed R16_UINT per-mip stores and dispatch/ordering are still required.'),
    '0354DE05': ('open', 'guarded', 'startup_row181_terrain_feedback / s7',
        'D6F4 before console work; job+0xC!=0xC3 selects 2691 with job+0x10 16-byte payload, unlike the pending clear at D31B. Reusing the pending clear result would erase different content.'),
    '0354DFAD': ('open', 'guarded', 'startup_row181_terrain_feedback / s7',
        'D6F4 before console work. After DB7B, job+0x18>job+8 selects mip-zero 2694 (not a retained DE05 stage). Need exact native image binding and producer barrier.'),
    '0354E54F': ('open', 'guarded', 'startup_row181_terrain_feedback / s7',
        'E126 guard uses the nonzero count at [C35A0B0+0x1008*[C36C324]+0x1227C]; E54F is stock. r49 now decodes 2692 and refuses typed runtime-indexed Store at 0x94. Needs native R16_UINT store route and ordered update records.'),
    '0354A781': ('witness', 'owner-refusal', 'startup_row181_terrain_compute / feedback setup',
        'r49 native prebuild receipt confirms the setup bank. Active A3C7 cut; if C36C2BC>0, capture BA50 shell, +50/+54, BA60 range [side*side*mips], ctx+1E690 and terrain_feedback_setup generation. A native effect without either publication no longer replays stock.'),
    '0354D615': ('witness', 'owner-refusal', 'startup_row181_terrain_compute / pending clear',
        '03DEB838 sets pending; D31B takes it only when byte==1. r49 published six variants. Native clear makes its own storage mip views from the C2D0 root, independent of the legacy alias vector. Capture C2D0 native root+geometry, ctx+1E690, terrain_indirection_clear generation and byte at D6CD. No pending clear on retry/refusal.'),
    '03745721': ('witness', 'owner-refusal', 'startup_row181_terrain_copy / warmup',
        'Page loop covers admitted atlas/BC0 extents. At nonzero page count, capture RSI BC0 and RDX atlas copy records plus s2 terrain_page_copy_recorded; source must have tracked producer write and matching generation.'),
    '03745CE0': ('witness', 'native', 'startup_texture_compression::dispatch / BA20 only',
        'Revised for the row181 BA20 route: active caller cut 03745536 -> 0374553B; only BA9F0 native source, BA20 job, mip=0, override=0, selector=0. Need actual job/source views, fast flag and generation. Populated 02BB7577 stays open in t3/t12/s7; not covered by this row decision.'),
    '03745ED7': ('closed', 'native', 'startup_texture_compression::dispatch / BA20 only',
        'Row181 external-atlas caller never reaches this console transition; tracked native sampled read and storage write on exact current alias. Job+38/40 now require the engine vector and bounds; a null mip entry returns the original null. Alternate-job rows remain open.'),
    '03745F32': ('closed', 'native', 'startup_texture_compression::dispatch / BA20 only',
        'Bypassed only for BA20; the native recorder publishes a 16-byte constants slice and binds the reflected 2697/2698 descriptors, not stock cold cache cells. Alternate-job rows remain open.'),
    '037460BB': ('closed', 'native', 'startup_texture_compression::dispatch / BA20 only',
        'Bypassed only for BA20. BA9F0 sampled view is resolved from the engine owner with a lease; no console alias slot word. Alternate-job rows remain open.'),
    '03746167': ('closed', 'native', 'startup_texture_compression::dispatch / BA20 only',
        'Bypassed only for BA20. Native 2697/2698 records ceil(extent/32) groups and keeps the device resources through fence. Stock adds 31 at 037460D4/D8. Alternate-job rows remain open.'),
    '037462BE': ('open', 'uncovered', 'startup_texture_compression::dispatch / internal copy (s7)',
        'External job+58!=0 branches from 03746206 to 037462C9 and returns job+20. For internal job, RSI = RBP-70 is destination job+18, RDX = RBP-B0 is source RBP-D8 intermediate (the inherited t5 text has directions reversed). Need native final BC backing/mip, block image and per-mip copy retained through first use.'),
}
# Stock windows verified in the independently pinned ELF and baseline PE.
CUTS = {
    0x0354A3C7: '488b358216e208', 0x0354A982: '488b1d0719e208',
    0x0354AC29: '488b1d6016e208', 0x0354D139: 'e8c2d7d1fc',
    0x0354D31B: 'c5f96e0595efe108', 0x0354D6F4: '4c8b25c5c5e906',
    0x0354E126: '48833d92bbe90600', 0x03745536: 'e8a5070000',
    0x03745721: 'e8da51b2fc', 0x03745CA4: 'e8574cb2fc',
    0x02BB7577: 'e864e7b800', 0x0197A7F0: None,
}
UNCHANGED = {
    0x0354AB6F: 'e80c603dfd', 0x0354AE19: 'e8625d3dfd',
    0x0354DB7B: 'e800303dfd', 0x0354DE05: 'e8762d3dfd',
    0x0354DFAD: 'e8ce2b3dfd', 0x0354E54F: 'e82c263dfd',
    0x03745ED7: 'e8b499affc', 0x03745F32: 'e899a91efd',
    0x037460BB: 'e810801efd', 0x03746167: 'e814aa1dfd',
    0x037462BE: 'e83d46b2fc',
}
# Only instruction starts checked against both original artifacts enter the IDA batch.
IDA = [
    (0x03DEB702, '66b80100', 'SelectTerrainMipVectorPitch',
     'Mode 3 uses pitch 1; other modes use owner+74 divided by six for mode 2, else by one. This is CPU vector pitch, not a descriptor index.'),
    (0x03DEB72B, '438984a328220100', 'PublishTerrainStockMipTableIndex',
     'Destination C35A0B0+12228 == C36C2D8; old indices were derived from the console pointer in the selected mip record. Native clear uses the backing and independently owned Vulkan views.'),
    (0x03DEB838, 'c605810a580801', 'SetTerrainIndirectionClearPending',
     'Sets C36C2C0 after paged owner publication; pending path D31B clears it at D6C6 only on a native record or the original stock path.'),
    (0x0354AB68, 'c6832421010001', 'MarkProcessTerrainFeedbackWork',
     'Engine ctx+12124 work publication on the active ProcessFeedbackBuffer path; covered by the native early cut only after command recording.'),
    (0x0354AE12, 'c6832421010001', 'MarkBuildTerrainFeedbackWork',
     'Engine ctx+12124 work publication on the active ComputeFeedbackList path; covered by the native early cut only after command recording.'),
    (0x0354C6ED, 'e81efcbafc', 'ReserveTerrainBatchVertexStream',
     'Calls 000FC310 with ESI=3*batch count and EDX=24. Reservation precedes the 011ED3A0 rectangle draw; config bind alone does not lower it.'),
    (0x08D4EA24, '49894638', 'PublishCompressionMipViewVector',
     'Engine vector (BA38 for the external terrain job) is copied to job+38. Length copied into +40 by 08D4EA2D. Native BA20 admission checks exact publication and alias.'),
    (0x03745DF5, '4885ff', 'CheckCompressionSelectedMipView',
     'Null job+38[mip] exits with RAX=0 before transition/dispatch. Native BA20 owner preserves this gate.'),
    (0x03746206, '0f85bd000000', 'SkipCompressionResultCopyForExternalJob',
     'job+58!=0 jumps to 037462C9 and returns external job+20 without an internal copy.'),
    (0x037462BE, 'e83d46b2fc', 'CopyCompressedMipToInternalFinalBacking',
     'RSI = RBP-70 is destination job+18; RDX = RBP-B0 is source RBP-D8 intermediate. Only internal jobs reach this call.'),
]


def pe_bytes(buf):
    p, = struct.unpack_from('<I', buf, 0x3c)
    sections, = struct.unpack_from('<H', buf, p + 6)
    opts, = struct.unpack_from('<H', buf, p + 20)
    ranges = [struct.unpack_from('<IIII', buf, p + 32 + opts + i * 40)
              for i in range(sections)]
    def read(va, count):
        rva = va + 0x10000
        for _, sec, size, offset in ranges:
            if sec <= rva <= sec + size - count:
                x = offset + rva - sec
                return buf[x:x + count]
        raise ValueError(f'no PE file range at ELF {va:08X}')
    return read


def elf_bytes(buf):
    ph, = struct.unpack_from('<Q', buf, 32)
    size, count = struct.unpack_from('<HH', buf, 54)
    ranges = [struct.unpack_from('<IIQQQQQQ', buf, ph + size * i) for i in range(count)]
    def read(va, n):
        for ty, _, offset, start, _, size, _, _ in ranges:
            if ty == 1 and start <= va <= start + size - n:
                x = offset + va - start
                return buf[x:x + n]
        raise ValueError(f'no ELF file range at {va:08X}')
    return read


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--root', type=Path, default=Path('D:/SkylineVice'))
    p.add_argument('--stage', type=Path, required=True)
    args = p.parse_args()
    root = args.root
    out = root / 'target'
    with ExitStack() as stack:
        def mapped(path):
            fh = stack.enter_context(path.open('rb'))
            return stack.enter_context(mmap.mmap(fh.fileno(), 0, access=mmap.ACCESS_READ))
        e = mapped(root / '_decomp/ps5-retail/eboot.elf')
        p = mapped(out / 'ps5-boot-current/retail.exe')
        assert hashlib.sha256(e).hexdigest() == ELF_SHA
        assert hashlib.sha256(p).hexdigest() == PE_SHA
        elf, pe, stage = elf_bytes(e), pe_bytes(p), pe_bytes(mapped(args.stage))
        used = []
        for site, hexbytes in CUTS.items():
            raw = bytes.fromhex(hexbytes) if hexbytes is not None else elf(site, 5)
            assert elf(site, len(raw)) == pe(site, len(raw)) == raw, f'{site:08X}'
            j = stage(site, 5)
            assert j[0] == 0xe9, f'cut absent: {site:08X}'
            dest = site + 5 + struct.unpack_from('<i', j, 1)[0]
            assert dest + 0x10000 >= 0x10000000 and stage(dest, 1) != b'\0'
            used.append((site, site + len(raw)))
        used.sort()
        assert all(a[1] <= b[0] for a, b in zip(used, used[1:]))
        for site, hexbytes in UNCHANGED.items():
            raw = bytes.fromhex(hexbytes)
            assert elf(site, len(raw)) == pe(site, len(raw)) == stage(site, len(raw)) == raw, f'{site:08X}'
        for site, target in {0x0354BD39: 0x0197A7F0, 0x0354C6ED: 0x000FC310,
                             0x0354C8BE: 0x011ED3A0, 0x011ED3D2: 0x00074A50}.items():
            raw = elf(site, 5)
            assert raw[0] == 0xe8 and raw == pe(site, 5) == stage(site, 5)
            assert site + 5 + struct.unpack_from('<i', raw, 1)[0] == target
        queue = []
        for site, hx, name, comment in IDA:
            raw = bytes.fromhex(hx)
            assert elf(site, len(raw)) == pe(site, len(raw)) == raw, f'{site:08X}'
            queue.append(dict(va=f'{site:08X}', kind='site', name=name, expected_bytes=hx, comment=comment))

    with (out / 'census/r24-gates-master.tsv').open(encoding='utf-8-sig', newline='') as fh:
        old = [row for row in csv.DictReader(fh, delimiter='\t') if row['pkg'] == 't5' and row['fix_status'] == 'open']
    assert len(old) == len(DECISIONS) == 17 and {row['site_elf'] for row in old} == DECISIONS.keys()
    for row in old:
        fix, kind, owner, note = DECISIONS[row['site_elf']]
        row.update(pkg='s2', kind=kind, owner=owner, fix_status=fix, note=note,
                   observed_or_static='static', stock_evidence='Pinned ELF, stock/staged PE, r39-f2/r43-j5, r49 witness (see handoff).')
    with (out / 'census/r51-gates-s2.tsv').open('w', encoding='utf-8', newline='') as fh:
        w = csv.DictWriter(fh, COLS, delimiter='\t', extrasaction='ignore', lineterminator='\n')
        w.writeheader()
        w.writerows(old)
    (out / 'ida-queue-r51-s2.json').write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8')
    print(f'{len(used)} non-overlapping cuts, {len(UNCHANGED)} unchanged stock calls, '
          f'{len(queue)} original IDA signatures, {len(old)} gate decisions: '
          f'{dict(Counter(row["fix_status"] for row in old))}')


if __name__ == '__main__':
    main()
