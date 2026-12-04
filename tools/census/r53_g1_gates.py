"""r53-g1: re-judge the 79 Weathering rows of target/census/r51-open-by-owner-s4.tsv (pkg x2).

    py -3.12 tools/census/r53_g1_gates.py <main-checkout> <sites.tsv from r53_g1_tiled_sites.py> <out.tsv>
Keeps each input row's pkg, root, site_elf and function so the master merge supersedes it.
"""
import csv, sys, collections
from pathlib import Path

main, sites_path, out_path = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
rows = [r for r in csv.DictReader(open(main / 'target/census/r51-open-by-owner-s4.tsv', encoding='utf8'), delimiter='\t')
        if r['pkg'] == 'x2' and 'Weathering' in r['root']]
assert len(rows) == 79, len(rows)
sites = {r['site_elf']: r for r in csv.DictReader(open(sites_path), delimiter='\t')}
CALL = 'tiled stage consumer call'
SHARED = ('prim/startup_weathering_tiled_draw.rs (child of startup_reader_draws) + '
          'installers/sched/attach_ps5_weathering_tiled_draw.py (0006B7D0 entry cut); seams 0633D99A '
          '(weathering3 reader) and 0633D9DE (G3 bank reader)')
UP = ('a generator owner that publishes RecordedArgs (indirect_args::publish_generator) and a '
      'PipelineProvider for the 128 bank passes')
out = []


def add(r, status, obs, owner, cond, evidence, note, kind=None):
    out.append(dict(pkg=r['pkg'], root=r['root'], site_elf=r['site_elf'], function=r['function'],
                    kind=kind or r['kind'], owner=owner, condition=cond, stock_evidence=evidence,
                    observed_or_static=obs, fix_status=status, note=note))


for r in rows:
    f, s = r['function'], r['site_elf']
    if f == CALL:
        t = sites[s]
        add(r, 'closed', 'static', 'shared 0633D990 -> 0006B7D0 owner: ' + SHARED,
            f'edx={t["edx"]} ecx={t["ecx"]} bin={t["bin"]} (call #{t["call_index"]}); slot = bin or bin+64 by ESI&1',
            'ELF call rel32 and arg setup byte-walked by tools/census/r53_g1_tiled_sites.py: rdi=rbx, esi=r14d, edx/ecx '
            'immediates; 64 sites, edx+ecx a permutation of 0..63, order equals TILED_ORDER (startup_weathering_pass.rs)',
            'Routing row only: no per-site arm; the shared owner takes bin from the C09 byte offset (EDX<<4 at '
            '0633D9E5..9EC) and checks it against the linked-pass slot. Execution still depends on the open rows '
            '0633D99A/0633D9EF/0633CA6A/0633C8E8.')
    elif s == '0633D9EF':
        add(r, 'open', 'static', SHARED,
            'C09 root native, linked pass in the 128-pass bank, generator record published in the active recording',
            'ELF 0633D9EF e8dcddd2f9 -> 0006B7D0; its front half equals the 0008DF30/0006E830 draw primitive '
            '(dirty mask 09AB6820, callback ctx+121A0, ctx+12124, ctx+49068 E0000000)',
            'Owner coded and cargo-checked: draw_primitive_with(.., Some(indirect recorder)) -> RecordedArgs::record_draw '
            '(lease, bin range, same-recording check). Remaining cut: ' + UP + '. Without them it stops typed, naming the bin.')
    elif s == '0633D99A' and f.startswith('tiled graphics'):
        add(r, 'open', 'static', 'startup_row180_weathering3.rs reader (seam) + ' + SHARED, 'owned effect; bin plus bank-half bit',
            'bank slot = pass registered by gate_inner (register_bank); ELF 0633D9A1..9C7 slot = bin + 0x40*(ESI&1)',
            'Seam done: the 0633D99A reader returns stock only when a generator record is published, else the old typed '
            'stop. Remaining cut: PipelineProvider for the 128 tiled passes (Recipes::prepare_graphics with state from '
            'ctx 121D0/12228/1221E/1221C via reader_pipelines blend_state/depth_stencil_state/raster_cull) and the '
            'ResourcePath-to-slot join of g7 (startup_sv_pixel_binding.rs).')
    elif s == '0633D99A':
        add(r, 'open', 'static', 'sv-shader exec/wqm32.rs + alu.rs; g7 quad-control feature gate',
            '120 tiled FXDB links write WQM to EXEC',
            'target/shader-cache/r52/lower-report.tsv: Weathering PS 126/127 tiled + PS 6976/6977 lower and pass spirv-val '
            'on the CPU; PS 7098 (SpecialFeaturesEnabled) failed there and is r52-v6 row 1-7098',
            'The refusal no longer exists on the CPU path. Not closed: clipped/partial-quad behaviour has no GPU receipt '
            '(parent-only) and stage/attachment/sample-state selection is the tiled provider above.')
    elif s == '0633C3E5' and f.startswith('General'):
        add(r, 'open', 'static', 'sv-shader exec/wqm32.rs + alu.rs; g7 quad-control feature gate',
            'both auxiliary PS 6976/6977 write WQM to EXEC',
            'lower-report r52: PS 6976 (image_get_lod) and 6977 (s_wqm_b64) lower and pass spirv-val',
            'Same remaining cut as 0633D99A: GPU partial-quad receipt and the mirror recipe selection '
            '(ClassifiedBranch::Mirror in startup_weathering_pass.rs exists).')
    elif s == '0633C3E5':
        add(r, 'open', 'static', 'startup_row180_weathering3.rs reader (typed stop); startup_weathering_pass.rs Mirror branch',
            'owned effect, aux #1 or #2', r['stock_evidence'],
            'Still a typed stop. Remaining cut: mirror orchestrator at 0633C3E5 supplying the C11 attachments to '
            'record_classified(ClassifiedBranch::Mirror); not touched by this package.')
    elif s == '0633C595':
        add(r, 'open', 'static', 'startup_weathering_pass.rs ClassifiedBranch::Mirror (3-vertex record_draw) behind 0633C3E5',
            'C11 stack mode 1 selects auxiliary #2', r['stock_evidence'],
            'Remaining cut: the 0633C3E5 orchestrator above.')
    elif s == '0633CA6A':
        add(r, 'open', 'static', 'startup_weathering_args.rs::record_generator + publish_generator (r53-g1)',
            'valid views and active generation', r['stock_evidence'],
            'Publication API added (publish_generator/with_generator/retire_generator; retired in '
            'startup_weathering_pipeline::retire_device). Remaining cut: the dispatch owner at 0633C8E8/0633CA6A that '
            'supplies PreparedCompute, TileArgsGrid and the exact C09 write alias, then publishes the RecordedArgs.')
    elif s == '0633C8E8':
        add(r, 'open', 'static', 'startup_row180_weathering3.rs reader (typed stop); generator owner not written',
            'owned effect and tiled branch', r['stock_evidence'],
            'Still a typed stop. Remaining cut: generator dispatch owner (needs the classifier flags view from 0633C15A, '
            'list UAV 0B3F53D8/0B3F53D0 root, C09 alias 0B3F53C0/D8).')
    elif s == '0633AF55':
        add(r, 'open', 'static', 'startup_row180_weathering3.rs reader (typed stop); startup_weathering_pass.rs ComputeRecord(Accumulate)',
            'owned effect Weathering #0', r['stock_evidence'],
            'Still a typed stop. Remaining cut: accumulate dispatch owner with live 0B3F4EF8/F08/F18 views '
            '(CS 3145 lowers on the CPU, r52 lower-report).')
    elif s == '0633BFE2':
        add(r, 'open', 'static', 'startup_row180_weathering3.rs reader (typed stop); startup_weathering_pass.rs ComputeRecord(Classify)',
            'owned effect Weathering #3', r['stock_evidence'],
            'Still a typed stop. Remaining cut: classifier dispatch owner (CS 3146 lowers) with the flags storage view '
            'and the C09/list aliases the generator needs.')
    elif s == '0315DCFC':
        add(r, 'open', 'static', 'startup_row180_weathering3.rs reader (typed stop); startup_weathering_pass.rs::record_reset',
            'owned effect Weathering #5', r['stock_evidence'],
            'Still a typed stop. Remaining cut: reset owner (CS 3148 lowers) at 0315DEAB/0315DED9 with exact views.')
    elif s == '0315DED9':
        add(r, 'open', 'static', 'startup_weathering_args.rs::ArgsReset (C09-only) via record_reset',
            'nonzero XY and 64 Z', r['stock_evidence'],
            'ArgsReset::prepare/record exist; the reset owner above is the only missing caller. 64 Z is the C09 command count.')
    elif s in ('0134F1F6', '0134F3F4'):
        add(r, 'witness', 'static', 'startup_row180_weathering3.rs reader (typed stop)',
            'byte [0A921CF8]==1 and byte [0B3F54C0]==1 and qword [0B3F5488]!=0 at 0134F0AB/F0C2/F0CF in frame job 0134EF90',
            'ELF 0134F0AB cmp byte [0A921CF8],1; 0134F0C2 cmp byte [0B3F54C0],1; 0134F0CF cmp qword [0B3F5488],0; each '
            'failing branch goes to 0134F63D (skip). 0134EF90 has no direct caller (callback 019174A0).',
            'Decided by the live values [0A921CF8] (byte), [0B3F54C0] (byte), [0B3F5488] (qword): the Gaussian pair runs '
            'only if all three pass. r49 boot: probes in the weathering world path armed-silent over 107 frames. If skipped '
            'the row is off the menu; if reached the pair needs its own owner (CS 5-3149/3150).')
    elif s == '0369F58B':
        add(r, 'closed', 'static', 'stock 0633B210 wrapper (no installer window)', '0A3E9CC0 profiling vs 0369F5BB',
            'ELF 0369F586 call 0633AA60; 0369F58B call 0633B210; 0369F590 profiling-end stub call; 0369F595 jmp 0369F5C0; '
            'alternate 0369F5BB call 0633B210 falls into 0369F5C0. No installer window on 0369F58B..0369F5C0 '
            '(grep tools/title-startup, crates).',
            'Stock-safe: both arms call the same 0633B210 and share the 0369F5C0 tail; the profiling cleanup is untouched. '
            'Re-check after any installer that patches the 0633B210 prologue.')
    else:
        raise SystemExit('unhandled ' + s + ' ' + f)
assert len(out) == 79
cols = ['pkg', 'root', 'site_elf', 'function', 'kind', 'owner', 'condition', 'stock_evidence', 'observed_or_static', 'fix_status', 'note']
with open(out_path, 'w', newline='', encoding='utf8') as fh:
    w = csv.writer(fh, delimiter='\t', lineterminator='\n')
    w.writerow(cols)
    for o in out:
        w.writerow([o[c] for c in cols])
print(len(out), dict(collections.Counter(o['fix_status'] for o in out)))
