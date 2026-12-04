#!/usr/bin/env python3
"""Join r39 f1 identities with r52 checked disposition and verified ELF bytes."""

import argparse
import csv
import json
from collections import Counter
from pathlib import Path


# Only update rows for which r52 has new evidence. Keep site_elf exactly as
# inherited so merge_gates sees the old and new entries as the same gate.
UPDATES = {
    '062FD152': ('open',
        '00300190(ctx, [index-slot+8] index count, live instance count, firstIndex=0, uc=0); stock return 062FD157',
        'r49 PE CALL still stock at site and 00300190 entry detoured. Native index lease exists; emitter interception alone does not provide native attachment, storage-image and pass bindings. u10 owner.'),
    '062FCF77': ('open',
        '[0B3EFC60+8*stack_selector] -> 011EE9E0; 011DE090(effect, ctx, [effect_record+8], 1/5/7/3) -> 062FCFAD',
        'r49 native declaration observed; active guard still installed. Conservative programs all validate; replace binding/draw from engine operands in u10, not by replaying the null PSO table.'),
    '062FA3B4/062FA3D8/062FA3FC/062FA424': ('open',
        'r8d=1/5/7/3; esi=[rbx+0/+60/+18/+50]; rdx=[rbx+C0/B0/B8/C8]; r9 points to index slot; stack PSO 1/2/3/4',
        'r49 0-154/158/160/156 + 1-344 pass lower/spv_check/spirv-val. The stock-mount provider still refuses with stale reasons. Native pipeline, actual reflection resources, fragment storage atomics and depth/state/barriers remain u10 work; old decode blocker is gone.'),
    '062F8BD6': ('witness',
        '[rbx] != 0; manager=[0BED1BF8], manager+8 points to nonzero word; (+AC|+9C)!=0 OR ([manager+D8] != null && [+114]!=0); variation 8+2*byte[0E7C2180]',
        'Probe 062F8B7C [rbx]/manager/Trinity, 062F8BB0 +AC/+9C, 062FB88A/B896 secondary/+114; distinguish actual 062F8BD6 hit from 062FB8A3 fallback. Relevant base CS 5-283 needs native Vulkan RT from engine scene geometry, not shader pointer chasing. Pro 5-285 remains unsupported, not selected with Trinity=0.'),
    '062F8E55': ('open',
        'compute selector [0B3EFA91] pass +0x30; return from dispatch 062F9088; ceil([[[rbx+110]+8]+8]/64),1,1',
        'r49 5-277 validates (64x1x1), three one-channel typed STORAGE_TEXEL_BUFFER descriptors USER[0]+0/10/20. Need exact native format, resource owners, and writes consumed downstream. Zero light count 062F8B83 branches into this reset, not around it.'),
    '062F91B4': ('open',
        'portal PSO [0B3EFC60] then 011DE090 variation 8; nonempty draw downstream at 062FB4BA -> 0006E830(ctx,0x3c,instances), return 062FB4BF',
        'r49 0-161+1-345 both validate. PSO bind precedes feature/count gates 062F92FA and 062F9300..9324, so silent actual draw cannot close the earlier binding guard. Need portal stream keyed by engine declaration, mesh, color/depth owners and pipeline. Witness flag, candidate and light counts, actual draw.'),
    '062F9B83': ('open',
        '062F9B54 [rbx+28]!=0; bind +0x48, ceil(r14d/64),1,1 -> 00920B80 062F9D39; zero skips to 062F9D8D',
        'r49 5-278 validates (64x1x1), one SSBO USER[0]+0. Need native buffer/write barrier and exact dispatch at u10; witness [rbx+28] and r14d.'),
    '062FA67D': ('open',
        'semantic [0B3EFAB6] takes [rbx+20] at 062FA661; dispatch 062FA7FC ceil([[[rbx+20]+8]+8]/64),1,1',
        'r49 5-281 validates (64x1x1), two uniform and one one-channel storage texel buffer. Native format/view source and dependency on preceding producer still required at u10.'),
    '062FA9A4': ('open',
        'bind +0x60; mode-two indexed arrays B9AAD50/40/20 at 062FA8D5/DC/E3; constants at 062FAB7E..ABA7; dispatch 1,1,1 at 062FABC6',
        'r49 5-279 validates (1x1x1), two SSBOs USER[2]+0/10; witness selected index [0B9AAE58], exact backing aliases and packed constants. Native dispatch remains u10.'),
    '062FB8A3': ('open',
        'manager absent, inactive or empty after tests 062F8B99..8BBC and 062FB88A..B89D; bind +0xA8, rejoin 062F8D3A, dispatch at 062F8DE5',
        'r49 5-282 validates (32x1x1); one SSBO USER[2]+0x20. Variations 7 and 8/10 converge on 062F8D3A mode-two member 4 slot and ceil(N/32); fallback is not the zero-light arm, which jumps to 062F8E55.'),
    '062FCE7C': ('open',
        'semantic word [r12+0x10] != 0; [0B9AAB20]+0x28 -> ctx+0x40+8*(semantic>>2), low 2 bits dirty; release prior transient then zero pending size',
        'Member 3 is 12x4 R32_UINT, held by Arc acquire(image,0B9AAB20); r49 12/12 mode-two roots retained. Guard is real before 062FCF77. Patch prevents failed native allocation from passing as stock; it does not lower a live binding. u10 should acquire lease from the engine cell; retain through submission. Witness semantic and prior temp at ctx+E780 slot.'),
    '062EEEFA/062EEF01': ('closed',
        'R_X86_64_RELATIVE record at 0F4B5240 (addend at 0F4B5250) installs 062ED910 in .ctors cell 0A3EBC50; DT_INIT 00000010 scans backwards from 0A3ED960',
        'Both PE tables contain the correctly relocated entry with no intervening -1 sentinel (931 words); constructor unconditionally stores zeros to 0BE45C58/0B3EFC88 on that path. Static pre-start initialization, not observed re-publish or per-frame reset.'),
}

# Anchor bytes come from the audit's ELF column, never generated PE thunk bytes.
IDA = {
    0x036A512C: ('CallRetailDeferredTiledFrameJob', 'Direct call from 0369E590; stock return 036A5131.'),
    0x062F6DDF: ('ReadDeferredLightingFrameRangeRoot0', 'Unguarded stock [root+28] before access bookkeeping 0023F890. r49 has the native sidecar guard here before all f1 pass selections.'),
    0x062F8BD6: ('SelectRetailDeferredTiledLaserRayPass', 'Compute variation 8 + 2*Trinity (not 8+sel). The secondary active count at [manager+D8]+114 can also take this branch.'),
    0x062FB8A3: ('SelectRetailDeferredTiledLaserFallback', 'Compute variation 7 after nonempty light count when the native-ray predicate is false. Stock rejoins shared mode-two slot/dispatch path.'),
    0x062F91B4: ('SelectRetailDeferredTiledPortalPso', 'TiledPixelTechnique var 8. This binding precedes portal feature, candidate and light count tests; not an actual draw receipt.'),
    0x062FCE7C: ('SourceLightProxyModeTwoUintRange', '0B9AAB20, 12x4 R32_UINT. Slot=(semantic>>2), dirty/namespace=(semantic&3), semantic at effect record +10. Native lease must survive frame submission.'),
    0x062FD152: ('EmitRetailLightProxyIndexedInstances', '00300190(ctx,[index-slot+8],instance_count,0,0). Return 062FD157; descriptor and fixed-state tails remain live.'),
    0x062EEEFA: ('InitRetailPointCapsuleQuadIndexSlot', 'Zeroes BE45C58 via the one-time constructor reached from DT_INIT .ctors slot A3EBC50.'),
    0x062EEF01: ('InitRetailSpotIndexSlot', 'Zeroes B3EFC88 in the same ctor; separate from 0699EEA0 retirement.'),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('inherited', 'audit_dir', 'gates', 'ida'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    with args.inherited.open(encoding='utf-8-sig', newline='') as f:
        reader = csv.DictReader(f, delimiter='\t')
        fields = reader.fieldnames
        rows = list(reader)
    assert fields is not None and len(rows) == 18
    assert {r['pkg'] for r in rows} == {'f1'}
    assert len({r['site_elf'] for r in rows}) == len(rows)
    assert set(UPDATES) == {r['site_elf'] for r in rows if r['fix_status'] != 'closed'}
    for row in rows:
        row['pkg'] = 'u2'
        if row['site_elf'] in UPDATES:
            row['fix_status'], row['stock_evidence'], row['note'] = UPDATES[row['site_elf']]
            row['observed_or_static'] = 'static (ELF and r49 staged-PE comparison)'
    with args.gates.open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fields, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)
    with (args.audit_dir / 'f1-pe.tsv').open(encoding='utf-8', newline='') as f:
        raw = {int(r['site_elf'], 16): r['elf'] for r in csv.DictReader(f, delimiter='\t')}
    queue = [{'va': f'0x{va:08X}', 'name': name, 'kind': 'instruction',
              'expected_bytes': raw[va], 'comment': comment} for va, (name, comment) in sorted(IDA.items())]
    args.ida.write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8', newline='\n')
    print(dict(Counter(r['fix_status'] for r in rows)), f'{len(queue)} IDA anchors')


if __name__ == '__main__':
    main()
