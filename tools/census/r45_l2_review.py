"""Reconcile the frozen round-45 l2 witness scope without executing the title.

The full audit is informational; only reviewed closed/open rows go to the
merge ledger. A same-address hit is a lead, not a disposition. Manual rules
check the capture identity, original instruction(s), staged window(s), and
specific values from raw lines as appropriate. Re-review on a new capture.
"""
from __future__ import annotations

import argparse
import csv
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'boot'))
from r25_witness_gen import Elf, Pe
from r25_witness_parse import LINE, parse_fields

ROOT = Path('D:/SkylineVice')
MASTER = 'r24-gates-master.tsv'
VALUES = 'r25-witness-values-r43-witness.tsv'
LOG = 'ps5-menu-r43-witness.log'
COLS = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split()
PC = re.compile(r'(?<![\w])(?:0x)?([0-9a-f]{8})(?![\w])', re.I)


def records(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        return list(csv.DictReader(stream, delimiter='\t'))


def lines(path):
    raw = path.read_bytes()
    encoding = ('utf-16' if raw.startswith((b'\xff\xfe', b'\xfe\xff')) else
                'utf-16-le' if raw[1:2] == b'\0' else 'utf-8-sig')
    return raw.decode(encoding).splitlines()


def write(path, cols, rows):
    with path.open('w', encoding='utf-8', newline='') as stream:
        out = csv.DictWriter(stream, fieldnames=cols, delimiter='\t', lineterminator='\n')
        out.writeheader()
        out.writerows(rows)
    assert records(path) == rows, path


def hex_sites(text):
    return {s.upper() for s in PC.findall(text)}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--root', type=Path, default=ROOT)
    cli.add_argument('--target', type=Path)
    cli.add_argument('--master', type=Path, help='frozen r43 master input, if the live master advanced')
    cli.add_argument('--out', type=Path, required=True, help='directory for the TSVs and the IDA queue')
    args = cli.parse_args()
    target = args.target or args.root / 'target'
    census = target / 'census'
    w = {i: row for i, row in enumerate(records(args.master or census / MASTER), 2)
         if row['fix_status'] == 'witness' and row['reached_on_menu'].strip().lower() != 'no'}
    assert len(w) == 1038, 'expected the frozen r43 gate-master snapshot'
    keys = ('root', 'site_elf', 'function', 'condition')
    assert len({tuple(row[k] for k in keys) for row in w.values()}) == len(w)
    value_rows = dict(enumerate(records(census / VALUES), 2))
    assert Counter(row['status'] for row in value_rows.values()) == {
        'observed': 188, 'native': 206, 'armed-silent': 575, 'not-armed': 3,
    }
    by_pc = defaultdict(set)
    by_tag = {}
    for i, row in value_rows.items():
        key = (row['pkg'], row['site_elf'], row['tag'])
        assert key not in by_tag, key
        by_tag[key] = i
        for pc in (row['site_elf'], row['call_site']):
            if pc:
                by_pc[pc].add(i)

    logs = {name: lines(target / name) for name in (LOG, LOG + '.err')}
    assert 'R25W_WITNESS_ARMED' in logs[LOG]
    assert not any('Syntax error' in line for line in logs[LOG])
    survey = [(i, json.loads(line.removeprefix('SURVEY ')))
              for i, line in enumerate(logs[LOG], 1) if line.startswith('SURVEY {')]
    first_stop_line, first_stop = survey[0]
    assert len(survey) == 6 and first_stop['site'] == '0x39591fe' and not first_stop['priorSkip']
    assert all(e['priorSkip'] for _, e in survey[1:])
    raw = defaultdict(list)
    for name, content in logs.items():
        for i, line in enumerate(content, 1):
            if match := LINE.match(line):
                pkg, site, tag, body = match.groups()
                raw[pkg, site.upper(), tag].append((f'{name}:{i}', parse_fields(body), line))
    assert len([line for line in logs[LOG + '.err'] if re.search(
        r'^SkylineVice regular frame FrameGeneration .*Presented$', line)]) == 256  # complete receipt lines; some are interleaved
    assert any('epoch: 262,' in line and 'presented image' in line for line in logs[LOG + '.err'])

    elf = Elf(args.root / '_decomp/ps5-retail/eboot.elf')
    baseline = Pe(target / 'ps5-boot-current/retail.exe')
    staged = Pe(target / 'ps5-boot-native-menu-r43-witness/retail.exe')
    ida = []

    def window(va, original, staged_prefix=None, check_baseline=True):
        expect = bytes.fromhex(original)
        assert elf.read(va, len(expect)) == expect, (hex(va), original, 'ELF')
        rva = va + 0x10000
        if check_baseline:
            assert baseline.read(rva, len(expect)) == expect, (hex(va), original, 'baseline')
        got = staged.read(rva, len(expect))
        assert (got == expect if staged_prefix is None else got.startswith(bytes.fromhex(staged_prefix))), (
            hex(va), got.hex(), staged_prefix)
        return f'ELF {va:08X} {original}; r43 PE {rva:08X} {got.hex()}'

    def label(va, name, kind, expect, comment, patched=None):
        window(va, expect, patched)
        ida.append(dict(va=f'0x{va:08X}', name=name, kind=kind, expected_bytes=expect, comment=comment))

    def sample(pkg, pc, tag, *, after_skip=False, **fields):
        key = (pkg, pc, tag)
        i = by_tag[key]
        row = value_rows[i]
        assert row['status'] in {'observed', 'native'}, (key, row['status'])
        assert len(raw[key]) == int(row['lines']), (key, row['lines'], len(raw[key]))
        matches = [(ref, f, line) for ref, f, line in raw[key]
                   if 'unreadable' not in f and all(f.get(k) == v for k, v in fields.items())]
        matches = [(ref, f, line) for ref, f, line in matches
                   if (ref.startswith(LOG + ':') and int(ref.rsplit(':', 1)[1]) > first_stop_line) == after_skip]
        assert matches, (key, fields, after_skip)
        ref, f, _ = matches[0]
        values = ' '.join(f'{k}={f[k]}' for k in fields)
        return f'{VALUES}:{i} ({ref}) {pkg}/{pc}/{tag} {values}'.rstrip() + (' [after skip]' if after_skip else '')

    def text(pattern, name=LOG + '.err'):
        found = [i for i, line in enumerate(logs[name], 1) if re.search(pattern, line)]
        assert len(found) == 1, (name, pattern, found)
        return f'{name}:{found[0]}'

    decisions = {}
    refinements = {}

    def classify(i, pkg, site, status, kind, refs, note):
        assert (w[i]['pkg'], w[i]['site_elf']) == (pkg, site), (i, pkg, site)
        assert i not in decisions and status in {'closed', 'open'}
        decisions[i] = status, kind, '; '.join(refs), note

    def refine(i, refs, note):
        refinements[i] = ('; '.join(refs), note)

    def g3(pc, tag, **fields):
        return sample('g3', pc, tag, **fields)

    def g6(pc, tag, **fields):
        return sample('g6', pc, tag, **fields)

    fade = (sample('g11', '00000000', 'fade_pipeline_format', format='R8G8B8A8_UNORM'),
            text(r'^SkylineVice prebuilt the fade pipeline \(R8G8B8A8_UNORM\)$'))
    for i in (66, 82):
        assert w[i]['function'] == 'fade ProgressPipeline'
        classify(i, 'g11', '-', 'closed', 'native', fade,
                 'The existing output initialization prebuilds this fixed single-sample RGBA8 fade pipeline before recording; this is a successful prebuild, not proof of a later fade draw. Generic reader/Scaleform variant keys remain separate.')

    classify(193, 'g3', '064D6A16', 'closed', 'stock-safe', (
        g3('064D6A16', 'row180_03819340', rsi='0000000000000028'),
        g3('064D6A16', 'row180_03819340_ret', rax='00000000001000ff'),
        window(0x064D6A16, 'e8252934fd'),
    ), '03819340 is the stock CPU texture-layout/size helper (r25_c11_gate_table.py); the paired outputs feed aligned allocation at 064D6A82. RAX is not a GPU object or allocation receipt.')
    classify(197, 'g3', '064D740A', 'closed', 'native', (
        g3('064D740A', 'row180_c15'), g3('064D740A', 'row180_c15_ret'),
        text(r"effect registry: served 'trailmap' .*caller ELF 0x637e3b8"),
        text(r"effect registry: served 'trailmapCompute' .*caller ELF 0x637e43f"),
        text(r"effect registry: served 'trailmapRender' "),
        window(0x064D740A, 'e8a169eaff'),
        window(0x0637E3B8, '488915514a0a05', 'e9'),
        window(0x0637E43F, '488905d2490a05', 'e9'),
        window(0x0637E459, '410fb79ef80c0000'),
    ), 'C15 startup on this path survived. The two exact lookup receipts feed the installed CPU cell writers; the original unconditional 0637E459 dereference of the first cell precedes the observed unskipped outer return. Close the startup declaration/reader gate only, not the 58 static alternatives, parameter binding or a native draw/dispatch.')
    classify(200, 'g3', '064D7DDD', 'open', 'owner-refusal', (
        text(r'row 180 G4 keyed 0x0386b3cb left stock: unexpected G4 attachment shape'),
        text(r"effect registry: served 'ColorPicker' .*caller ELF 0x2f31f94"),
        window(0x013182FD, '48833dbb190d0900', 'e9'),
        window(0x0131761D, '48833d9b260d0900', 'e9'),
    ), '02F31FDF already admits CPU stage publication and 013182FD/0131761D already have native compute cuts. Missing: native tile raster/clear in 01317B80 before 013182FD, starting at its attachment/clear sites 01317DC1/01317DD3/01317DFF and following selected geometry at 0131810A -> 013191B0 (+48 vcall and draw continuations) and 01318263 -> 01315AA0. Record actual geometry/state/counts into 560x16 RGBA8-sRGB 0BED19F0 / D16 0BED19F8, publish access/lifetime on the active generation, then enable 0386B3CB with 0386B3FF and feed Reduction/SetPickedColors as selected. Nonempty graphics inputs were not sampled; do not arm or synthesize the raster from this init refusal.')
    refine(212, (g3('064D8979', 'next4_call_ret', rax='deadbeefcafebabe', qC62BA98='0000001017566b00'),
                 g3('0394FFAC', 'next4_inner_alloc', rdx='0000000000000001', rcx='00000000000000f8')),
           'Outer call publishes a shell; inner count 1 / stride 0xf8 is a foreign first hit, not the two 0x5dc0 x 0x40 lanes. New probes at 0394FFAC and 0394FFB1 filter [RBP+8]=0394FDF3 (ELF) on both sides. Still need Next4 binder/map/access generation, consumer and last-use before arming its detached owner.')
    classify(213, 'g3', '064D8988', 'closed', 'native', (
        g3('064D8988', 'c26_outer', rdi='0000000000000002'),
        g3('03864662', 'c26_planner_ret', qD6FF3F8='00000010176bff60'),
        g3('064D8988', 'c26_outer_ret', qD6FF3F8='00000010176bff60'),
        sample('g9', '038648A5', 'keyedextra_publish', key='0x6e0025 published'),
    ), 'Mode-2 startup planner completed with nonzero LUT root through the stock CPU recipe and shared native 03868860 publication. Close this initialization only. Keep the optional C26 planner/recorder off: queued 02D73FC0/019784F0 sky/mip work, target accesses and retirement remain separate.')
    classify(216, 'g3', '064D89A6', 'closed', 'native', (
        g3('0642E807', 'shadowzcm_wrapper', wrapper='000000fd3e475060'),
        g3('064D89A6', 'row180_shadowzcm_draw_ret'),
        text(r'retained 3 CPU recipes for shadowZCM lookup 0xf3136c1c group 1 \(site 0x642e80f\)'),
        text(r'retained 3 CPU recipes for shadowZCM lookup 0x090317e9 group 2 \(site 0x642e8cb\)'),
        window(0x0642E80F, '0fb6c0b9b0000b00', 'e9'), window(0x0642E8CB, '0fb6c0b9b0000b00', 'e9'),
    ), 'Exact 064D89AB parent uses the installed shadowZCM recipe owner, not the old disarmed p5 guard. Both groups bypass the stock appender with its original empty CPU continuation. No GPU draw is demonstrated by these retained CPU recipes.')

    for i, pc, tag, size, align, ret, alloc in (
        (1631, '0649D81C', 'decoration_alloc_storage', '38', '8', '0000001004158080', 'small CPU bin 0004FA10'),
        (1632, '0649DAEC', 'decoration_alloc_blend_manager', '6a0', '10', '0000001004184780', 'aligned CPU heap 000F1E00'),
    ):
        classify(i, 'g4', pc, 'closed', 'stock-safe', (
            sample('g4', pc, tag, target_rva='000000000079b340', rsi=f'{int(size,16):016x}', rdx=f'{int(align,16):016x}'),
            sample('g4', pc, tag + '_ret', rax=ret), window(int(pc, 16), 'ff104885c0'),
        ), f'PE RVA 0079B340 resolves to CPU heap entry ELF 0078B340, {alloc}; {size}h bytes, {align}h alignment, nonnull. This exact allocation is stock-safe; manager/resource creation is a separate operation.')
    classify(1633, 'g4', '0649C4EB', 'closed', 'stock-safe', (
        sample('g4', '0649C4EB', 'decoration_open_aux_file', target_rva='000000000395e8d0'),
        sample('g4', '0649C4EB', 'decoration_open_aux_file_ret', rax='ffffffffffffffff'),
        window(0x0649C4EB, 'ff90200100004883f8ff0f8469040000'),
    ), 'PE RVA 0395E8D0 is file-open/stat ELF 0394E8D0. Return -1 takes original 0649C964 failure branch. Do not infer this call’s errno, optional file-success branch or 0649C983 from it.')

    refine(1675, (g6('0654D2A0', 'terrain_prebuild_mount_ret', rax='0000000000000001'),),
           'Full catalog returned true; terrain prebuild is optional and may publish setup with zero R16_UINT clear variants. New native terrain_prebuild_bank receipt records fingerprints, device, storage capability/limits and variant count; retain the distinct dispatch witness.')
    refine(1690, (g6('0654E6F2', 'sps1_preset_row', name='f7006c616d726f6e', selector='0000000000000007'),
                  window(0x0654E6F2, 'e8c9a83ffd', 'e9')),
           'First input name is normal\\0 and the historically named selector is the name length (7), not a material selector. Entrypoint hit cannot distinguish native status 1 from stock fallback 0. New native sps1_preset_result emits exact shell/TID, length and disposition; invalid input 2 remains distinct.')
    classify(1691, 'g1', '00573507', 'closed', 'stock-safe', (
        g6('00573507', 'index_member_dispatch', target_rva='000000000609bb90', rdi='00000000a04928e3'),
        window(0x00573500, '488b0789f789d6ffe0'), window(0x0608BB90, '81c7bdc5afe3e9b51861fa'),
    ), 'Close the indirection identity only: RAX selects ELF 0608BB90, which adjusts EDI and tail-jumps to 0069D450. This is a member trampoline, not a vtable; no assertion of callback queue execution, row-181 vertex ownership or GPU work.')
    classify(1724, 'g1', '059AD9B5', 'closed', 'stock-safe', (
        g6('059AD9B5', 'optional_mode0_worker', edi='0', qB073EC8='0000001019644030'),
        window(0x059AD9B5, 'e966e40bfb'),
    ), 'Only the requested mode-zero forwarding edge is closed: EDI=0 selects 00A6BE20. The +18 callbacks at 00A6BF55/65/75/85/95 still need their E551220-series receivers/vptrs and matched target before classifying descendants.')
    assert first_stop['claim']['index'] == 181
    assert first_stop['returns'] == ['0x3d48e44', '0x301e617', '0x301e510']
    stop_tid = first_stop['tid'].removeprefix('0x')
    classify(1727, 'g1', '0608ACE8', 'open', 'owner-refusal', (
        g6('0608ACE8', 'config_seeded_buffers', tid=stop_tid),
        f'{LOG}:{first_stop_line}',
        g6('0608ACE8', 'config_seeded_buffers_ret', after_skip=True, tid=stop_tid),
        text(r"effect registry: 'rope_standard' left to stock: .*unsupported materialized stage family or binary type"),
        window(0x0608ACE8, 'e8c369cdfc'),
        window(0x02D61832, 'e8b9ccebff'),
        window(0x02C1E50B, 'e860000000'),
        window(0x02C1E60B, '488d3db9160407e819a8d200'),
    ), 'This is an ancestor of the first stop, not an independently safe return. 02D616B0 reaches 02C1E4F0 via 02D61832, then 02C1E570 via 02C1E50B. The same row-181 thread hits the rope_standard FXDB materialization miss before 0608ACED; the logged rejoin is after INT41 was skipped. Fix selected materialization in the shared 03948FC0/03948E30 effect owner (l1), and require an unskipped 0608ACED and actual first consumer before closure.')
    for i, pc, tag, edge, window_bytes, remaining in (
        (1748, '0699CB1C', 'shared_asset_init', '03708090', 'e86fb5d6fc', 'actual PMT record, resolved slot target and 014CA090 backing shape'),
        (1753, '080F9CEB', 'config_resource_materialization', '07CF92B0', 'e8c0f5bfff', 'selected config child identity, backend resource and first consumer'),
    ):
        classify(i, 'g1', pc, 'closed', 'stock-safe', (
            g6(pc, tag), g6(pc, tag + '_ret', rax='deadbeefcafebabe'),
            window(int(pc, 16), window_bytes),
        ), f'Only exact stock call -> {edge} and executed caller continuation are closed. Canary RAX is not a successful resource result; still need {remaining} for descendant coverage.')
    classify(1767, 'c4', '014C9CA1', 'closed', 'stock-safe', (
        sample('g7', '014C9CA6', 'texfamily_state_block_gate', mips='1', slices='1', flags='0x8', freelist_0E3B51E0='0x1004264ab0'),
        sample('g9', '014C9CA6', 'texfamily_stock_return', which='3', caller_admitted='1'),
        window(0x014C9CA1, 'e8fa167000'), window(0x01BCB3A0, '554889e54157', 'e9'),
    ), 'Nonzero 0E3B51E0 is the initialized CPU state-ID link array, not a live AGC allocator or the packed head (0E3B51E8). Hook chose stock for the verified 1x1 state block; no corresponding assertion before first stop. Keep the original CPU helper and its failure, not the descriptor-pool pop. STOCK trace is disposition before replay, not an actual return receipt.')
    refine(1772, (sample('g14', '014C9BB4', 'resource_primitive_caller_ret', factory_return='000000000425aa4a', aux_slot='0000000000000000'),),
           'Observed admitted 0424AA4A, 0401538F and 0532618E ELF returns are other parents. At the requested 014CC721/03C58288/0394FC19/0394FC6F sites capture exact outer return, count, actual stride and device limit before concluding on those cases.')
    refine(1778, (sample('g9', '0386A7B4', 'aux_color_view_0386A7B4', outer_rva='0000000002761b59', extent_w='20', extent_h='8'),),
           'Sample belongs to outer ELF 02751B59, not C24 at 06480424/06480429. Non-null view and the sampled global extent do not establish C24; capture actual C24 owner result or route-qualified 06480429 stock fallback.')
    classify(1779, 'c4', '0386894B', 'closed', 'native', (
        sample('g9', '02750F30', 'keyedextra_publish', key='0xf000e published', backing='0x1016db5380'),
        sample('g9', '02751001', 'keyedextra_publish', key='0x110010 published', backing='0x1016db5500'),
        window(0x0386894B, 'e830b88600'),
    ), 'Both exact caller/key publications succeeded through the shared keyedextra engine owner. Trace does not report prior==0; success makes that distinction immaterial for this publication gate. Follow-on deferred sampled-view access and trailmap recorder are separate.')
    refine(1872, (sample('g1', '02DE7CB0', 'deferred_release_run', run='256', released='0'),),
           'Sampled drain is empty; it is not evidence that QueueDeferredUiReleaseCandidate processed a nonnull object. Keep exact enqueue object/consumer vfunc and matched timeline release witness.')
    refine(2030, (g3('000B5631', 'c25_post_admission', bank='0', active='0', pending='0', armed='0'),),
           'Idle C25 observed again; the count!=0 owner refusal is not decided by a zero-count hit. Need first active 0x1434-byte emitter, stage/groups, resource generations and retirement.')
    for i, pc in ((2255, '05307B20'), (2257, '05307E68')):
        refine(i, (sample('y4', pc, 'mode1_reader', w384158='0'),),
               'Tag is not a mode value. Captured transient mode is zero, so mode-1 stock opportunity remains unwitnessed.')
    for i, pc in ((2649, '025D3512'), (2650, '025D3538'), (2651, '025D355E')):
        refine(i, (sample('g14', pc, 'resource_primitive_caller_ret'),),
               'Shared-PC return does not carry the row-189 stage parent. The amended probes qualify both input and return by 03C58D84/03C58E10 and retain root/count/stride/backing; no row-189 inference here.')
    refine(3423, (sample('y4', '0113CB33', 'regular_mode1_pre_record', w384158='0', qE7BBB58='0000000000000000'),),
           'Preclear, rebind, presentation, and UI prepass mode 15 are real but do not prove transient byte [0E384158]=1 or the nonempty ordered draw. Keep the after-ready selector/result witness.')
    refine(101, (sample('g13', '08387C71', 'audio_ring_avail_test', avail='0'),
                 sample('g13', '0838598D', 'audio_ajm_opus_register_result', rc='0')),
           'Ring empty in the sample; AJM registration succeeded, decode/PCM not seen. Need actual selected cue/AWC and its active stream gate up to voice/PCM publication; r45-l3 owns input/audio.')
    audio = sample('g13', '08387811', 'audio-summary', ports='39', grains='140704',
                   mix_callbacks='2656', mix_frames='1274880', grains_nonzero='0',
                   mix_nonzero_callbacks='0', mix_peak='0e0')
    assert all(f['grains_nonzero'] == f['mix_nonzero_callbacks'] == '0'
               for _, f, _ in raw['g13', '08387811', 'audio-summary'])
    classify(3693, 'c2', '08387811', 'open', 'uncovered', (audio,),
             'Native audio transport ran but acceptance failed: source and postmix were silent. Identify the selected title music cue/AWC and active voice/PCM publication; investigate producer/AJM only on the attributed path. No evidence that SDL or the provider needs gain, bypass, fake PCM, or a startup forced-success. r45-l3 owns this.')

    label(0x00573507, 'DispatchIndexMemberToSelectedWorker', 'instruction', 'ffe0',
          'r43 R25W target_rva 0609BB90 = ELF 0608BB90; member pointer was [original RDI], not a vtable. Exact sampling only.')
    label(0x0608BB90, 'AdjustIndexMemberArgumentAndTailCall', 'function', '81c7bdc5afe3e9b51861fa',
          'r43 reached via 00573507; adjusts EDI by immediate and tail-jumps to 0069D450. Do not infer downstream resource work.')
    label(0x0649D81C, 'AllocateDecorationCpuStorageCall', 'instruction', 'ff104885c0',
          'r43 +0 resolved to ELF 0078B340; 0x38 bytes, 8 alignment, nonnull. CPU heap, not graphics allocation.')
    label(0x0649DAEC, 'AllocateDecorationCpuBlendManagerCall', 'instruction', 'ff104885c0',
          'r43 +0 resolved to ELF 0078B340; 0x6A0 bytes, 0x10 alignment, nonnull. Constructor and downstream use separate.')
    label(0x0649C4EB, 'OpenOptionalDecorationFileViaDevice', 'instruction', 'ff9020010000',
          'r43 slot +0x120 selected ELF 0394E8D0 and returned -1; stock 0649C4F5 jumps to 0649C964. Errno not captured for this invocation.')
    label(0x0394FFAC, 'CallNext4SharedStructuredAllocator', 'instruction', 'e8affb5eff',
          'r43 first unqualified hit was foreign (1 x 0xF8); for Next4 both entry and return require [RBP+8] = mapped ELF 0394FDF3.')
    label(0x0654E6F2, 'ResolveMountedSps1PresetRowEffect', 'instruction', 'e8c9a83ffd',
          'r43 input normal NUL, declared length 7; R25W entry did not see status. Native bridge 1 = retained effect, 0 = stock fallback, 2 = invalid.', 'e9')
    label(0x02D61832, 'InitializeRopeFromSeededConfig', 'instruction', 'e8b9ccebff',
          '02D616B0 -> 02C1E4F0 via this call; r43 same-thread sample brackets first rope_standard stop at 039491FE. Outer return 0608ACED was after diagnostic skip.')
    label(0x01317DC1, 'BindColorPickerRasterTargets', 'instruction', 'e87a3fedff',
          'Stock attachment selection before 01317DD3 depth binding and 01317DFF clear, upstream of native Reduction cut 013182FD. r43 did not witness nonempty raster inputs.')

    ledger, audit = [], []
    def seen(i):
        row = value_rows[i]
        return row['status'] in {'observed', 'native'} and int(row['lines']) > int(row['unreadable'])

    for i, row in w.items():
        candidates = sorted({n for pc in hex_sites(row['site_elf']) for n in by_pc[pc]})
        positive = [n for n in candidates if seen(n)]
        scope = ('pkg-hit' if any(value_rows[n]['pkg'] == row['pkg'] for n in positive) else
                 'site-hit' if positive else 'silent' if candidates else 'no-site')
        status, evidence, note = 'witness', '', row['note']
        if i in decisions:
            status, kind, evidence, note = decisions[i]
            item = {key: row[key] for key in COLS}
            item.update(pkg='l2', kind=kind, fix_status=status, observed_or_static='observed',
                        stock_evidence=f'{MASTER}:{i}; {row["stock_evidence"]}; {evidence}', note=note)
            ledger.append(item)
        elif i in refinements:
            evidence, note = refinements[i]
        audit.append(dict(master_line=str(i), pkg=row['pkg'], **{k: row[k] for k in keys},
                          match=scope, fix_status=status, value_lines=','.join(map(str, candidates)),
                          evidence=evidence, note=note))

    assert len(audit) == len(w) and len(ledger) == len(decisions)
    args.out.mkdir(parents=True, exist_ok=True)
    write(args.out / 'r45-gates-l2.tsv', COLS, ledger)
    write(args.out / 'r45-l2-audit.tsv', audit[0].keys(), audit)
    queue = args.out / 'ida-queue-r45-l2.json'
    queue.write_text(json.dumps(ida, indent=2) + '\n', encoding='utf-8')
    assert json.loads(queue.read_text(encoding='utf-8')) == ida
    print('candidate buckets:', dict(Counter(r['match'] for r in audit)))
    print('dispositions:', dict(Counter(r['fix_status'] for r in audit)), f'IDA entries: {len(ida)}')


if __name__ == '__main__':
    main()
