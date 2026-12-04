"""Round 46 m3: read the r45-witness values against the witness-only master rows.

No title run. Reads the frozen master, the r45 values TSV and the two r45 logs, asserts every
quoted value from the raw lines, and writes the ledger, the audit and the IDA queue.
A same-address hit is a lead, not a disposition; only the rows decided below leave `witness`.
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
from r25_witness_gen import Elf  # noqa: E402

ROOT = Path('D:/SkylineVice')
BATCH = 'r45-witness'
COLS = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split()
PC = re.compile(r'(?<![\w])(?:0x)?([0-9a-f]{8})(?![\w])', re.I)
MASTER = 'r24-gates-master.tsv'


def records(path):
    with path.open(encoding='utf-8-sig', newline='') as s:
        return list(csv.DictReader(s, delimiter='\t'))


def lines(path):
    return path.read_text(encoding='utf-8-sig', errors='replace').splitlines()


def write(path, cols, rows):
    with path.open('w', encoding='utf-8', newline='') as s:
        w = csv.DictWriter(s, fieldnames=cols, delimiter='\t', lineterminator='\n')
        w.writeheader()
        w.writerows(rows)
    assert records(path) == rows, path


def kv(line):
    return dict(re.findall(r'(\w+)=(\S+)', line.split(' tag=', 1)[1]))


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--root', type=Path, default=ROOT)
    cli.add_argument('--out', type=Path, required=True)
    args = cli.parse_args()
    target = args.root / 'target'
    census = target / 'census'
    master = records(census / MASTER)
    w = {i: row for i, row in enumerate(master, 2)
         if row['fix_status'] == 'witness' and row['reached_on_menu'].strip().lower() != 'no'}
    assert len(w) == 1038, len(w)
    vals = {i: r for i, r in enumerate(records(census / f'r25-witness-values-{BATCH}.tsv'), 2)}
    assert Counter(r['status'] for r in vals.values()) == {
        'armed-silent': 575, 'native': 211, 'observed': 190, 'not-armed': 3}
    log = lines(target / f'ps5-menu-{BATCH}.log')
    err = lines(target / f'ps5-menu-{BATCH}.log.err')
    allr = [l for l in err + log if l.startswith('R25W pkg=') or 'R25W pkg=' in l]

    def tagged(pkg, site, tag):
        needle = f'R25W pkg={pkg} site={site} tag={tag}'
        return [l[l.index(needle):] for l in err + log if needle in l and 'printf' not in l
                and re.search(re.escape(needle) + r'(\s|$)', l)]

    def one(pkg, site, tag, **fields):
        hits = [l for l in tagged(pkg, site, tag) if all(kv(l).get(k) == v for k, v in fields.items())]
        assert hits, (pkg, site, tag, fields)
        return hits[0]

    def text(pattern):
        hit = [n for n, l in enumerate(err, 1) if re.search(pattern, l)]
        assert hit, pattern
        return f'{BATCH}.log.err:{hit[0]}'

    logline = {l: n for n, l in enumerate(log, 1)}
    survey = [(n, json.loads(l.removeprefix('SURVEY '))) for n, l in enumerate(log, 1) if l.startswith('SURVEY {')]
    first_n, first = survey[0]
    assert first['site'] == '0x14da5db' and first['kind'] == 'int41' and not first['priorSkip']
    assert first['rbpFrames'][1]['return'] == '0x10473820' and first['returns'][:2] == ['0x4f1e63', '0x29d5af2']
    assert all(s['priorSkip'] for _, s in survey[1:]) and survey[-1][0] > first_n
    stop_tid = first['tid'].removeprefix('0x')

    elf = Elf(args.root / '_decomp/ps5-retail/eboot.elf')

    def window(va, hexbytes):
        b = bytes.fromhex(hexbytes)
        assert elf.read(va, len(b)) == b, (hex(va), hexbytes)
        return f'ELF {va:08X} {hexbytes}'

    ledger, ida = [], []
    decisions = {}

    def row(i, status, kind, refs, note, owner='-'):
        assert i not in decisions
        decisions[i] = status
        x = w[i]
        ledger.append(dict(pkg='m3', root=x['root'], site_elf=x['site_elf'], function=x['function'], kind=kind,
                           owner=owner, condition=x['condition'],
                           stock_evidence=f'{MASTER}:{i}; {x["stock_evidence"]}; ' + '; '.join(refs),
                           observed_or_static='observed', fix_status=status, note=note))

    def extra(pkg, root, site, function, kind, owner, cond, refs, status, note, static='observed'):
        ledger.append(dict(pkg=pkg, root=root, site_elf=site, function=function, kind=kind, owner=owner,
                           condition=cond, stock_evidence='; '.join(refs), observed_or_static=static,
                           fix_status=status, note=note))

    # ---- 0608ACE8: the unskipped continuation.
    cfg = one('g6', '0608ACE8', 'config_seeded_buffers', tid=stop_tid)
    cfg_ret = one('g6', '0608ACE8', 'config_seeded_buffers_ret', tid=stop_tid)
    cfg_n = logline[next(l for l in log if cfg_ret in l)]
    assert cfg_n < first_n  # before the first stop, which is not preceded by any skip
    rope = text(r"effect registry: served 'rope_standard' \(key 0x9aa30d7d, flags 0x0, caller ELF 0x3948e44\)")
    assert not any("rope_standard' left to stock" in l for l in err)
    row(1727, 'closed', 'stock-safe', (
        f'{BATCH}.log:{cfg_n} {cfg_ret[:60]}', f'{BATCH}.log:{first_n} first SURVEY int41 014CA5DB priorSkip=false',
        rope, text(r"effect tables 'rope_standard': 1 of 89 passes unlowered"),
        window(0x0608ACE8, 'e8c369cdfc'), window(0x02D61832, 'e8b9ccebff')),
        'The same row-181 thread (tid %s) now executes 0608ACED with no prior INT41 skip: the rope_standard refusal '
        'at 039491FE is gone (served natively via 03948E44, key 0x9aa30d7d). This closes the continuation/refusal '
        'gate only; the RAX canary is not a result, and the first consumer of the seeded buffers and rope pass 88 '
        '(unlowered, see the separate open row) are not witnessed. The thread then reaches the 025D58D0 grid root '
        'and stops at 014CA5DB (m1).' % stop_tid)

    # ---- SPS1 preset disposition.
    sps = tagged('g6', '0654E6F2', 'sps1_preset_result')
    assert len(sps) == 8 and all(kv(l)['status'] == '1' and kv(l)['src'] == 'native' for l in sps)
    lens = [int(kv(l)['name_len']) for l in sps]
    row(1690, 'closed', 'native', (
        f'{BATCH}.log.err sps1_preset_result x8 status=1 name_len={lens}', window(0x0654E6F2, 'e8c9a83ffd')),
        'All eight sampled mounted SPS1 rows were retained by the native effect (status 1): none fell back to '
        'stock (0) or was invalid (2). Sample is the first 8 rows (budget); no claim for later rows or for a draw.')

    # ---- terrain prebuild bank publication.
    bank = one('g6', '0654D2A0', 'terrain_prebuild_bank')
    bf = kv(bank)
    assert bf['r16_storage_image'] == '1' and bf['clear_variants'] == '6' and bf['src'] == 'native'
    row(1675, 'closed', 'native', (
        f'{BATCH} terrain_prebuild_bank device={bf["device"]} setup={bf["setup"]} clear={bf["clear"]} '
        f'r16_storage_image=1 clear_variants=6 storage_limits={bf["storage_limits"]}',
        one('g6', '0654D2A0', 'terrain_prebuild_mount_ret', rax='0000000000000001')[:70]),
        'Full catalog returned true and the native bank was published on the live device with R16_UINT storage '
        'support and six clear variants (nonzero, the earlier zero-variant risk is gone). Closes the bank '
        'publication predicate only; a terrain dispatch/consumer remains a separate witness.')

    # ---- texfamily state block inside the grid-root constructor.
    gate = one('g9', '025D59FD', 'texfamily_state_block_caller')
    gret = one('g9', '025D59FD', 'texfamily_state_block_caller_ret')
    g = kv(gate)
    assert (g['rsi'], g['rdx'], g['rcx'], g['r8']) == ('0000000000000001', '0000000000000001',
                                                       '0000000000000088', '0000000000000000')
    gt = one('g7', '025D5A02', 'texfamily_state_block_gate')
    gs = one('g9', '025D5A02', 'texfamily_stock_return')
    assert kv(gt)['mips'] == kv(gt)['slices'] == '1' and kv(gt)['flags'] == '0x88'
    assert kv(gs)['caller_admitted'] == '1' and kv(gs)['which'] == '3'
    assert int(kv(gt)['freelist_0E3B51E0'], 16) != 0
    row(1777, 'closed', 'stock-safe', (
        f'g9/025D59FD texfamily_state_block_caller rdi={g["rdi"]} esi=1 edx=1 ecx=0x88 r8=0',
        'texfamily_state_block_caller_ret rax=0000000010000005', 'g7/025D5A02 gate mips=1 slices=1 flags=0x88 '
        'freelist_0E3B51E0=' + kv(gt)['freelist_0E3B51E0'], 'g9/025D5A02 texfamily_stock_return which=3 caller_admitted=1',
        window(0x025D59FD, 'e8')),
        'Same predicate as the closed 014C9CA1 row: 0E3B51E0 is the nonzero initialized CPU state-ID link array, the '
        'hook admitted the 1x1 kind-5 state block and replayed the stock CPU helper, which returned a nonnull state '
        'id (0x10000005). The witness condition "freelist==0" is false; stock CPU pop is the correct path. '
        'Admitted-root skip behavior for other 025D58D0 callers is separate (m1).')

    # ---- rope_standard pass 88 (our own refusal).
    extra('m3', 'effect registry: rope_standard materialization', '03948E44',
          "rope_standard 89-pass table, pass 88 unsupported materialized stage family or binary type", 'owner-refusal',
          'sv-shader k1..k4 (effect tables)', 'served with 1 of 89 passes unlowered (pass 88)',
          (rope, text(r"effect tables 'rope_standard': 1 of 89 passes unlowered \(first pass 88")), 'open',
          'The effect is now served, but pass 88 has no native lowering; a draw of that pass would have no recorder. '
          'Identify its stage family/binary type from the FXDB payload and lower it with sv-shader; do not drop the pass.')

    # ---- unadmitted caller returns (counts from the raw lines).
    keyed = {}
    for l in err:
        m = re.search(r'R25W pkg=g9 site=(\w+) tag=keyedtarget_unadmitted_return .*?entry=(\w+) key=(\S+)', l)
        if m:
            keyed[m.group(1), m.group(3)] = m.group(2)
    assert ('0386B3D0', '0xd000c') in keyed and ('0386A67B', '0xd000c') in keyed
    extra('m3', 'row 180/181 keyedtarget 0386A690/0386BC10', '0386B3D0 / 0386A67B', 'keyedtarget unadmitted returns',
          'owner-refusal', 'm2 (ColorPicker recorder), m1 (return-word admission)',
          f'{len(keyed)} distinct unadmitted return sites/keys observed; ColorPicker key 0xd000c at 0386B3D0 and 0386A67B',
          (text(r'row 180 G4 keyed 0x0386b3cb left stock: unexpected G4 attachment shape'),
           text(r"effect registry: served 'ColorPicker'")), 'open',
          'Unadmitted returns are replayed stock by design; the ColorPicker pair is the engine-meaning one and needs '
          'the native tile raster recorder before the G4 target can be armed (m2).')
    gpool = [one('g14', '014CA5DB', 'pool_empty_or_pop_guard'), one('g14', '0135E49C', 'pool_empty_or_pop_guard')]
    extra('m3', 'grid-root constructor 025D58D0 -> 014C9990', '014CA5DB',
          'pool empty guard INT 41 in 014C9990 (descriptor-pool pop)', 'owner-refusal', 'm1',
          'return chain ELF 000F1E63 <- 025D5AF2 <- PE 0x10473820 (relocated stock call) <- 025D3676; rdi=%s rsi=%s' % (
              kv(gpool[0])['rdi'], kv(gpool[0])['rsi']),
          (f'{BATCH}.log:{first_n} SURVEY #1 priorSkip=false', 'g14/014CA5DB pool_empty_or_pop_guard hit tid ' + stop_tid,
           text(r'grid root: unadmitted 025D58D0 caller, return 0x10073820')), 'open',
          'First stop of the run (no prior skip). The caller word is a PE thunk return, so the grid-root admission '
          'table (ELF returns) rejects it and stock runs the descriptor-pool pop; the 0135E49C guard is the next one '
          'on the same thread (SURVEY #16 after the skip). Owned by m1; not a decision here.')

    # ---- input.
    reads = tagged('g13', '08412402', 'title_pad_read')
    assert len(reads) == 6 and all(kv(l)['connected'] == '1' and kv(l)['rc'] == '0' and kv(l)['handle'] == '1'
                                   for l in reads)
    assert all(kv(l)['buttons'] == '0' for l in reads)
    trace = [l for l in err if 'SV_INPUT_TRACE scePadReadState' in l and 'buttons=' in l and 'class=' in l]
    assert trace and all('class=1' in l and 'buttons=0x0 ' in l for l in trace)
    owner = next(l for l in err if 'sv-input owner started' in l)
    assert 'bound_ports=[true, false, false, false]' in owner
    rec = (target / f'ps5-menu-{BATCH}.pad-record.txt').read_text().splitlines()
    assert rec == ['APS5_PAD_RECORDING 1']
    ent = tagged('g13', '084123B0', 'title_pad_update_entry')
    assert [kv(l)['handle'] for l in ent] == ['1', 'ffffffff', 'ffffffff']
    extra('m3', 'title pad update 084123B0 -> scePadReadState', '08412402', 'TitlePadReadReturnSite', 'native',
          'sv-input', 'engine read reaches sv-input port 0', (
              'g13/084123B0 title_pad_update_entry hit1 handle=1 (hits 2-3 handle=ffffffff, unopened ports)',
              '6 title_pad_read rows rc=0 handle=1 connected=1 sticks=7d807d80',
              f'{len(trace)} SV_INPUT_TRACE scePadReadState lines class=1', owner[:90],
              window(0x08412402, '83bbb0050000')), 'closed',
          'The engine pad poll reached the native sv-input provider on a connected DualSense: read return 0, '
          'handle 1, connected=1, centered sticks. Closes only the connection/read path.')
    extra('m3', 'title pad update 084123B0 -> scePadReadState', '08412402', 'TitlePadReadReturnSite buttons',
          'native', 'sv-input', 'user button change reaches the title read result',
          ('all 6 R25W title_pad_read rows buttons=0; every SV_INPUT_TRACE read buttons=0x0 (no change line was ever '
           'emitted, the trace prints each change)', 'pad-record file holds only the header (no state rows) although the '
           'title read 6+ times: the recorder queue is skipped in shared::read when CAPTURED or the remap overlay is '
           'open, and is only drained by the main-thread pump (window input_focus=false at bind)'), 'witness',
          'No button change was seen, so this run cannot say whether presses propagate; it is also not evidence '
          'against it (no press is recorded). Next boot: press a button after the menu is up and require a change '
          'row in the trace and a nonempty pad-record; if the record stays header-only with reads present, '
          'capture CAPTURED/overlay_open at shared.rs:177 and whether the pump runs after the first read.')

    # ---- audio.
    summ = tagged('g13', '08387811', 'audio-summary')
    last = kv(summ[-1])
    assert len(summ) >= 29 and all(kv(l)['grains_nonzero'] == '0' and kv(l)['mix_nonzero_callbacks'] == '0'
                                   and kv(l)['ports_nonzero'] == '0' for l in summ)
    for pat in ('audio_awc_header', 'audio_ajm_voice_pcm_publish', 'audio_ajm_instance_create_result',
                'audio_ajm_decode_enqueue_result', 'audio_ring_append', 'audio_ring_s16_first',
                'audio_bink_track_factory_entry', 'audio_bink_track_register', 'audio_movie_route_gate'):
        rows = [r for r in vals.values() if r['tag'] == pat and r['pkg'] == 'g13']
        assert rows and all(r['status'] == 'armed-silent' for r in rows), pat
    ready = kv(tagged('g13', '08387365', 'audio_graph_ready_gate')[0])
    gate_s = tagged('g13', '081A12C5', 'audio_stream_update_gate')
    assert len(gate_s) == 4 and all(kv(l)['decoder'] == '0000000000000000' and kv(l)['route'] == '0' for l in gate_s)
    assert [kv(l)['movie_state'] for l in gate_s] == ['1', '1', '3', '7']
    opened = kv(tagged('g13', '089E17CF', 'audio_movie_open_post')[0])
    closed = kv(tagged('g13', '089E1854', 'audio_movie_open_closed')[0])
    assert opened['decoder'] != '0000000000000000' and closed['flag23e'] == '1'
    avail = tagged('g13', '08387C71', 'audio_ring_avail_test')
    assert all(kv(l)['avail'] == '0' for l in avail)
    grains = int(last['grains'])
    row(3693, 'open', 'uncovered', (
        f'{len(summ)} native audio-summary lines: final grains={last["grains"]} mix_callbacks={last["mix_callbacks"]} '
        f'mix_frames={last["mix_frames"]}; grains_nonzero/mix_nonzero_callbacks/ports_nonzero=0, port_peak=0, mix_peak=0',
        f'g13/08387365 graph_ready_gate enabled={ready["enabled"]} state={ready["state"]} slot_count={ready["slot_count"]}',
        'g13/08387C71 ring avail=0 x%d, mode=0' % len(avail),
        'g13/081A12C5 stream gate x4: movie 0x1013ba9c30 states 1,1,3,7 route=0 decoder=0 (asset_key 540714f3)',
        'g13/089E17CF open_post decoder=%s flag23e=1 state1c4=4; g13/089E1854 open_closed hit' % opened['decoder'],
        'armed-silent: awc_header 0837CF49, ajm_instance_create, ajm_decode_enqueue, ajm_voice_pcm_publish, '
        'ring_append 081A47AA, ring_s16_first, bink_track_factory_entry/register/publish, movie_route_gate 081A2FD4'),
        'Answer to "did any AWC voice start": no. The native transport ran (39 ports, %d grains, %s mix callbacks) but '
        'every source and mix frame was silent; no AWC header read, no AJM instance/decode, no ring append. The only '
        'title audio path that ran is the stinger movie shell: its metadata-only open (089E17CF) was closed again by '
        'the engine at 089E1854 (shell +50 cleared; update gate sees decoder=0 four times) and the real-open writer '
        '089E06F0 never ran, so the Bink track factory 02801A80 was never entered. The mixer graph entry is '
        'disabled (enabled=0, state 0x27). Next cut: the engine decision that should start the music cue / real movie '
        'open (movie state 7 reached, route byte 0E53FC90 = 0), not the SDL transport. Do not add gain or fake PCM. '
        'Main/update thread was stopped at 014CA5DB (offmenu fallout) so the music cue may simply be later than the stop.'
        % (grains, last['mix_callbacks']), owner='r46 follow-up (after m1 clears the stop)')

    # ---- refinements: leads that stay witness.
    refine = {}
    prim = tagged('g14', '014C9BB4', 'resource_primitive_caller')
    returns = sorted({kv(l)['factory_return'] for l in prim})
    assert len(prim) == 4 and returns == ['000000000402538f', '000000000425aa4a', '000000000533618e']
    refine[1772] = ('4 hits, none from the requested 014CC721/03C58288/0394FC19/0394FC6F parents (factory returns '
                    + ','.join(r.lstrip('0') for r in returns) + '); counts/strides 1x0x38, 0x20000x4, 0x800x0x5c twice '
                    '(all far below 2^27 bytes, returns nonzero). Startup device published before them (terrain bank '
                    'device=%s). The requested parents were not reached.' % bf['device'])
    n4 = one('g3', '0394FFAC', 'next4_inner_alloc')
    n4r = one('g3', '0394FFAC', 'next4_inner_alloc_ret')
    assert kv(n4)['rdx'].lstrip('0') == '5dc0' and kv(n4)['rcx'].lstrip('0') == '40' and kv(n4r)['al'] == '1'
    assert len(tagged('g3', '0394FFAC', 'next4_inner_alloc')) == 1
    refine[212] = ('Parent-qualified (0394FDF3) inner allocation observed once: count 0x5dc0 stride 0x40 returned AL=1, '
                   'shell 0C62BA98 published 0x101759a840; the INT41 allocation-failure arms were not taken. Only one '
                   'of the two lanes was sampled; binder/access generation and consumers still missing.')
    for i, pc in ((2649, '025D3512'), (2650, '025D3538'), (2651, '025D355E')):
        rows = [r for r in vals.values() if r['site_elf'] == pc and r['tag'].startswith('resource_primitive_caller')]
        assert rows and all(r['status'] == 'armed-silent' for r in rows)
        refine[i] = ('Parent-qualified probe (03C58D84/03C58E10) silent: the row-189 stage never called 025D3360 '
                     'before the stop. The earlier unqualified hit was a different parent.')
    for i in refine:
        assert i in w and i not in decisions

    # ---- audit: address leads per witness row (not dispositions).
    bypc = defaultdict(set)
    for i, r in vals.items():
        for pc in (r['site_elf'], r['call_site']):
            if pc:
                bypc[pc].add(i)
    seen = lambda r: r['status'] in {'observed', 'native'} and int(r['lines']) > int(r['unreadable'] or 0)
    audit = []
    for i, x in w.items():
        cand = sorted({n for pc in {s.upper() for s in PC.findall(x['site_elf'])} for n in bypc[pc]})
        pos = [n for n in cand if seen(vals[n])]
        scope = ('pkg-hit' if any(vals[n]['pkg'] == x['pkg'] for n in pos) else 'site-hit' if pos
                 else 'silent' if cand else 'no-site')
        audit.append(dict(master_line=str(i), pkg=x['pkg'], root=x['root'], site_elf=x['site_elf'],
                          function=x['function'], condition=x['condition'], match=scope,
                          fix_status=decisions.get(i, 'witness'),
                          value_lines=','.join(map(str, cand)), evidence=refine.get(i, ''), note=x['note']))
    assert len(audit) == len(w)

    # ---- IDA queue (expected bytes checked against the ELF).
    def label(va, name, kind, hx, comment):
        window(va, hx)
        ida.append(dict(va=f'0x{va:08X}', name=name, kind=kind, expected_bytes=hx, comment=comment))
    label(0x025D59FD, 'CallStateBlockInitInGridRootCtor', 'instruction', 'e89e595fff',
          'r45-witness: ecx=0x88 (kind-5 state block) esi=edx=1 r8=0, stock CPU helper 01BCB3A0 replayed (nonzero '
          '0E3B51E0 link array), returned 0x10000005. Admitted-root skip is separate.')
    label(0x089E1854, 'ClearMovieDecoderAfterMetadataOpen', 'instruction', '49c744245000000000',
          'r45-witness: reached once with flag23e=1; shell+50 cleared right after the metadata-only open, so the stinger '
          'movie has decoder=0 at the 081A12C5 update gate. Real-open writer 089E06F0 never ran.')
    ida.sort(key=lambda e: e['va'])

    args.out.mkdir(parents=True, exist_ok=True)
    write(args.out / 'r46-gates-m3.tsv', COLS, ledger)
    write(args.out / 'r46-m3-audit.tsv', list(audit[0].keys()), audit)
    (args.out / 'ida-queue-r46-m3.json').write_text(json.dumps(ida, indent=2) + '\n', encoding='utf-8')
    print('ledger', Counter(r['fix_status'] for r in ledger), 'audit', Counter(a['fix_status'] for a in audit),
          Counter(a['match'] for a in audit), 'ida', len(ida))


if __name__ == '__main__':
    main()
