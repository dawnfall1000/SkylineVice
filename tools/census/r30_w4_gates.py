"""Publish the w4 shader-only gate ledger from stock/r29 receipts and ELF bytes."""

import argparse
import csv
import json
import mmap
import struct
from collections import Counter
from pathlib import Path


FIELDS = ('pkg root site_elf function kind owner condition stock_evidence '
          'observed_or_static fix_status note').split()


def main(root):
    target = root / 'target'
    census = target / 'census'
    report = target / 'rendermap/menu-x1/report'
    stock = (report / 'boundary-hits.tsv').read_text(encoding='utf-8-sig').splitlines()
    r29 = (target / 'ps5-menu-r29-witness.log.err').read_text(encoding='utf-8-sig', errors='replace').splitlines()
    assert '0x642ee76' in r29[7390] and 'unported native recorder' in r29[7390]
    assert '0x6438931' in r29[7392] and 'unported native recorder' in r29[7392]
    assert all(pc in stock[n - 1] for n, pc in [(442, '024A26A8'), (515, '0315DEDD'),
                                               (556, '0633B0F7'), (557, '0633C15E'), (558, '0633CA6E')])
    rows = []

    def add(root, site, name, kind, owner, condition, evidence, note, *, observed=False, closed=False):
        rows.append(dict(zip(FIELDS, ('w4', root, site, name, kind, owner, condition, evidence,
                                      'observed' if observed else 'static', 'closed' if closed else 'open', note), strict=True)))

    shadow = '0642E6F0 shadowZCM / shadowSmartBlit'
    shadow_owner = 'startup_shadow_blit_readers.rs:skylinevice_shadow_blit_reader'
    add(shadow, '0642EE76', 'copyDepthBlit config reader', 'guarded', shadow_owner,
        'owned effect; selector 0 / only graphics pass 0', 'r29 .err:7391; FXDB 0-2596/1-2910',
        'CPU interner and config bind are native but the effect-load guard always stops. w1: preserve key publication; then use exact attachment and depth state.', observed=True)
    add(shadow, '02ADF9FA', 'copyDepthBlit bind and draw reader', 'guarded', shadow_owner,
        'native effect and live shadow draw', 'ELF / r23-p1; static, not menu-x1 or r29 hit',
        'w1: capture native source view/layer, typed vertex range/layout, depth target and viewport/raster/depth settings; keep original scoped continuation.')
    add(shadow, '02ADF11B', 'computeDepthCopy explicit bind reader', 'guarded', shadow_owner,
        'row base plus BL variation', 'ELF 02ADF12F/02ADF153; mounted 5-1335..1339',
        'w1: capture BL, chosen stage, actual 0x20-byte constants, source/dest layer/mip generations and groups at dispatch.')
    add(shadow, '06438931', 'computeDepthCopy virtual bind and dispatch', 'guarded', shadow_owner,
        'row base plus dword [rbp-0x54]', 'r29 .err:7393; ELF 06438962',
        'Capture [rbp-54h] (byte from entry [rdi+1Ch], ELF 0643888C/A5), +D8 resources, +B8 constants, r12d/r15d/[rbp-58h] at 06438975/87. Guard logs hardcoded variation 0; w1.', observed=True)
    add(shadow, '0197A7F0', 'shared native config bind', 'native', 'startup_config_bind.rs:skylinevice_render_config_bind',
        'typed native configuration', 'r25-c2; 02ADFA20 direct call', 'CPU bind is not pipeline admission.', closed=True)
    add(shadow, '0642E8CB', 'shadowZCM retained recipes', 'native', 'startup_row180_p5_shadowzcm.rs:retained_recipes',
        'recipe loop receives owned shadowZCM; native CPU keys only', 'r29-v1; r29 wrapper ingress values, not graphics draw',
        'Capture first retained recipe consumed by a draw: selected VS/PS, formats, depth/colour keys, declaration and bindings. No pipeline inferred.')

    world = '0369E590 -> 0633B210/0633B760 Weathering'
    weather_owner = 'startup_row180_weathering3.rs:skylinevice_row180_weathering3_reader'
    add(world, '0369F58B', 'Profiled Weathering world wrapper', 'uncovered', 'stock 0633B210',
        '0A3E9CC0 profiling branch alternatively bare 0369F5BB', 'ELF and menu-x1 boundary:557–558 (bare)',
        'w3: preserve separate 0369F590 profile cleanup and 0369F5C0 common tail.')
    add(world, '0633AF55', 'Weathering accumulate 5-3145', 'guarded', weather_owner,
        'owned effect, Weathering #0', 'menu-x1 boundary:556; mounted 8x8x1',
        'At 0633B0F3 capture sampled/storage roots 0B3F4EF8/F08/F18, level, formats, constants, groups, exact last-writer ordering.', observed=True)
    add(world, '0633BFE2', 'Weathering classifier 5-3146', 'guarded', weather_owner,
        'owned effect, Weathering #3', 'menu-x1 boundary:557; mounted 16x16x1',
        'At 0633C15A capture classifier inputs, G-buffer/depth/flags/height/stencil aliases and mips, constants and workgroups. Preserve both uniform group barriers.', observed=True)
    add(world, '0633C38D', 'Mirror / tiled branch', 'stock-safe', 'stock CPU branch',
        '[rbp+0x28] == 0 selects tiled', 'stock bare path dispatches generator and all tiled draws, r27-t4',
        'Do not issue mirror and tiled passes in a single invocation.', closed=True)
    add(world, '0633C8E8', 'Weathering generator 5-3147 selection', 'guarded', weather_owner,
        'owned effect + tiled branch', 'menu-x1 boundary:558', 'Use prebuilt pipeline only when matching stage and valid live views are proven.', observed=True)
    add(world, '0654D2A0', 'Weathering generator pipeline factory', 'native', 'startup_weathering_pipeline.rs:prebuild_generator',
        '5-3147 fingerprint and complete descriptor/push layout known before full owner publication', 'FXDB byte receipt; r27-t4 existing transformer',
        'Closed prebuild wiring, not a device-run receipt or a dispatch claim.', closed=True)
    add(world, '0633CA6A', 'Weathering generator dispatch', 'uncovered', 'startup_weathering_args.rs:record_generator (not wired)',
        'typed generator plus live C09 generation needed', 'menu-x1 boundary:558; r29 probe armed-silent',
        'Capture 0B3F53E4/E8 pixel size, unsigned flags view, exact 0B3F53C0/D8 writer aliases, 0B3F53D0 reader span and reset/classifier receipts.', observed=True)
    add(world, '0633D99A', 'TiledWeathering stage bank (128 pairs)', 'guarded', weather_owner,
        'owned effect; bin plus bank-half bit selects variation', 'menu-x1 boundary:560–623; FXDB program ledger; r29 probe armed-silent',
        'At 0633D9EF capture actual bin/half, config, attachments, ctx+49068/+49060/+4905C and list buffer range; 64 unique VS and 127 unique PS. Continue with 0633D9F4.', observed=True)
    add(world, '0633D9EF', 'TiledWeathering indirect emit', 'uncovered', 'startup_reader_draws.rs:record_indirect_draw (not wired)',
        'one slot per bin; exact writer alias and draw pass', 'menu-x1 boundary:560–623',
        'One shared emitter consuming 16*bin and the correct tile-list span; not a new patch per call.', observed=True)
    for i, line in enumerate(stock, 1):
        if 'DrawIndirect <- 0006B7D0@0006B954 <- 0633D990@0633D9F3 <- 0633B760@' in line:
            ret = int(line.split('0633B760@', 1)[1][:8], 16)
            add(world, f'{ret - 4:08X}', 'Weathering tiled stage consumer call', 'uncovered', 'stock 0633D990 -> 0006B7D0',
                'shared indirect draw, native bank prep not wired', f'menu-x1 boundary:{i}',
                'See 0633D99A / 0633D9EF; only one primitive replacement is needed for all bins.', observed=True)
    assert sum(r['function'] == 'Weathering tiled stage consumer call' for r in rows) == 64
    reset = '0315CB80 Weathering reset'
    add(reset, '0315DCFC', 'Weathering reset 5-3148 selection', 'guarded', weather_owner,
        'owned effect and Weathering #5', 'menu-x1 boundary:515; mounted 8x8x1, stock 64 z groups',
        'ArgsReset handles C09 alone. Capture 0315DEAB/DED9 constants and all output views, and join 0315DFA1 label to same-frame classifier wait.', observed=True)
    add(reset, '0315DED9', 'Weathering flag/list reset writes', 'uncovered', 'startup_weathering_args.rs:ArgsReset (C09 half only)',
        'nonzero XY and 64 Z, independent flag/list side effects', '5-3148 ISA +44/D0/110; r29 reset probes armed-silent',
        'Need exact view formats, extents and index span before flag/list lowering, and previous frame retirement.', observed=True)
    mirror = '065086E0 -> 0633B760 Weathering mirror'
    add(mirror, '0633C3E5', 'Weathering common vertex stage 0-303', 'native', 'startup_weathering_fullscreen.rs:lower',
        'valid mounted auxiliary #1/#2 with zero interpolants', 'FXDB byte receipt + ISA 0x40..74; not a witnessed mirror invocation',
        'CPU SPIR-V cached. Native pipeline vertex ABI is triangle-list, three vertices, firstVertex=0; verify actual emit state.', closed=True)
    add(mirror, '0633C595', 'Weathering auxiliary graphics pair', 'guarded', weather_owner,
        'C11 stack mode 1 selects auxiliary #2; #1 is a distinct CPU-bank entry', 'ELF/r27-t4; static, no stock mirror emission sample',
        'FS6977 (mirror) and FS6976 (other) unlowered. At 0650871D/06508995 capture active TLS ctx and aliases 0BF1FB00..18; at 0633C595 capture attachments, formats, writes and firstVertex.')
    for site, stage, axis in [('0134F1F6', '5-3149', 'horizontal'), ('0134F3F4', '5-3150', 'vertical')]:
        add('0134EF90 Weathering height map', site, f'ESM Gaussian {axis} {stage} candidate', 'guarded', weather_owner,
            'native effect; corresponding selector ingress', 'ELF + FXDB; not attributed to menu-x1',
            'Witness actual selector, axis, source/destination image generations/mips, constants and dispatch groups before lowering this off-witness branch.')

    ui = '01A1FFA0 Scaleform -> 01A21276'
    for selector, stage, need in [
        ('0x1005', '0-54/1-119', 'layout, two affine rows, vertex colour and factor encodings'),
        ('0x100e', '0-106/1-127', 'layout, s[10:11] row source, row generation/range and factor.Z indices'),
        ('0x40006', '0-48/1-103', 'position/UV/Cxform rows, fill and dither image + layer producer'),
    ]:
        add(ui, '01A2043B', f'Menu selector {selector} shader pair {stage}', 'native',
            'startup_menu_providers.rs:register_menu_providers', 'variant validated against frozen shader identities',
            'producer-first-hit #255/257–258 (shared path); r28-u8 pass map', 'Existing CPU SPIR-V; this package prevents retrying a failed prelower inside a frame.', closed=True)
        add(ui, '01A21276', f'Menu selector {selector} pipeline / live bindings', 'owner-refusal',
            'startup_menu_providers.rs:menu_provider; startup_sf_publish.rs', 'missing compatible live draw key/resources',
            'shared stock draw sample; not proof of selector-specific native admission',
            f'Capture {need}; correlate same-generation pipeline key (format, recipe, raster, blend, depth/stencil) and recording before first draw.')
    add(ui, '0197A7F0', 'Menu prebuild key producer', 'native', 'startup_menu_providers.rs:prebuild_pipeline',
        'need fully derived PrebuildSpec, some values from live draw ctx', 'r26-s10; no r29 menu pipeline key witness',
        'Capture full menu_pipeline_key, including ctx write mask, constants, stencil reference and actual primitive, and verify values exist at an earlier recorder-independent producer.')
    add('regular output', '0113D213', 'RGBA8 fade and mode-15 prebuild', 'native', 'abi/renderer_output.rs:prebuild_menu_pipelines',
        'known retail RGBA8 state', 'r26-s10: two prebuilt keys', 'Existing prebuild, no new work.', closed=True)
    add('024A0070 InstanceCulling', '024A26A3', 'CS_Prop / CS_Slod batch culling', 'uncovered', 'startup_instance_culling.rs:plan_segment (CPU only)',
        'compute job with live batches; 5-619 and 5-634', 'menu-x1 boundary:440–446, x1-long provider/FXDB join',
        'Stock witness scripts ps5-instance-culling{,-args}-witness.cdb: exact S+48/50/58 writers, dispatch grid and item input/texture semantics, first indirect consumer at 0634EF6D.', observed=True)
    add('02BB7577 / 0354A300 terrain', '03745CE0', 'Texture compression compute stage selection', 'uncovered',
        'startup_texture_compression.rs:CPU cache', 'admitted extent/format/non-null mip; stock shader slots left cold', 'menu-x1 boundary:392,451 sampled arms; r28-u6',
        'Capture 03745CE0 job/view/mip/override, branch slot, source and destination aliases, groups at 03746167, post-copy 037462BE generation.', observed=True)
    add('terrain later draw', '0354BD39', 'Terrain graphics after config bind', 'guarded', 'startup_state_flush.rs:native pass probe',
        'native pass at ctx+121D8 (not terrain compute bank)', 'r27-t5/r28-u6; not attributed to stock menu-x1',
        'At bind and first draw capture 0643DBAE key, exact pass and stage IDs and ordered bindings/attachment formats.')
    add('085434B0 primary renderer init', '0854399C', 'Builtin AGC shader bank skipped for this native route', 'stock-safe',
        'native primary retarget before 08517CA0', 'normal primary init route only',
        'stock creates eight builtins; current primary installer bypasses bank, r26-s10',
        'No claim for secondary/recreate arms; menu stage pairs are from mounted FXDB.', observed=True, closed=True)
    add('08514DC0 opt-in fusion', '0851556F', 'Native pass fusion frontier', 'stock-safe', 'original fusion kept for unclaimed effects',
        'legacy consumers only; native stage pairs use independent FXDB mount', 'r26-s10; no menu-path native enrolment witness',
        'If a native pass reaches fusion, record ownership and consumers at 0851556F/085155CE before moving the cut.', closed=True)

    assert len({(r['root'], r['site_elf'], r['function']) for r in rows}) == len(rows)
    out = census / 'r30-gates-w4.tsv'
    with out.open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, FIELDS, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)
    with out.open(encoding='utf-8') as f:
        assert list(csv.DictReader(f, delimiter='\t')) == rows
    print(len(rows), dict(Counter((r['kind'], r['fix_status']) for r in rows)))

    comments = [
        (0x0643888C, '0fb6471c', 'ReadShadowDepthCopyVariationByte', 'Reads the variation byte from the incoming engine job record +1Ch; spills at 064388A5 and consumes at 06438962. +18h supplies dispatch Z.'),
        (0x06438962, '034dac', 'ShadowDepthCopyAddLiveVariation', 'Adds [rbp-54h] to FXDB technique start, before reading pass byte 5. R29 guard logs a constant variation 0; this is not a live variation witness.'),
        (0x02ADF153, '01c6', 'ShadowDepthCopyAddBlVariation', 'Adds the current BL (zero-extended at 02ADF12F) to FXDB technique start. Distinguish variants 1335..1339 before lowering the consumer.'),
    ]
    elf = root / '_decomp/ps5-retail/eboot.elf'
    with elf.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        po, = struct.unpack_from('<Q', data, 32)
        ps, pn = struct.unpack_from('<HH', data, 54)
        ph = [struct.unpack_from('<IIQQQQQQ', data, po + j * ps) for j in range(pn)]
        for site, pin, _, _ in comments:
            known = bytes.fromhex(pin)
            p = next(o + site - v for t, flags, o, v, _, z, *_ in ph if t == 1 and flags & 1 and v <= site <= v + z - len(known))
            assert data[p:p + len(known)] == known
    queue = {'package': 'r30-w4', 'address_space': 'ELF VA', 'items': [
        {'va': f'0x{site:08X}', 'expected_hex': pin, 'name': name, 'comment': body}
        for site, pin, name, body in comments]}
    (target / 'ida-queue-r30-w4.json').write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('repository', type=Path)
    main(parser.parse_args().repository)
