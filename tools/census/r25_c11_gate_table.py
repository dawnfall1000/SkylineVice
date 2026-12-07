"""Join the row-180 gate ledger with current byte receipts and stock evidence.

Offline only. First run r24_row180_tip.py with the c11 worktree and an output
named r25-c11-tip.tsv in the main checkout's target/census.
"""

import argparse
import csv
from collections import Counter, defaultdict
from pathlib import Path


ROOT = '064E8D00 (cb 068D8D00)'
FIELDS = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split()


def load(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        return list(csv.DictReader(stream, delimiter='\t'))


def add(rows, site, function, kind, owner, condition, evidence, status, note):
    rows.append(dict(zip(FIELDS, ('c11', ROOT, site, function, kind, owner,
                                  condition, evidence, 'static', status, note), strict=True)))


def shared_owner(site, old):
    if site == '0386894B':
        return 'c4 / startup_deferred_lighting_targets.rs'
    if site == '01BC70DF':
        return 'c10 / decoration and shared texture-view owner'
    if site in {'000B4911', '000AF115'}:
        return 'c6 / completion-span owner'
    if site in {'0851556F', '085155CE'}:
        return 'c8 / shared shader-stage interner; c3 for UI call ancestry'
    if site in {'000381BB', '00038443'}:
        return 'c7 / startup_reader_deferred.rs'
    if site in {'00255507', '000B4841', '000B484E'}:
        return 'c1/c6 / frame finish and completion-span owners'
    return {
        'g8': 'c10 / device/toolkit stage owner; c8 shaders',
        'g9': 'frame target or raw-view primitive owner (r24-g9; no c11 detour)',
        'g12-join': 'shared primitive owner; c12 for root attribution only',
    }.get(old, old)


def shared_witness(site, sink):
    if site in {'0851556F', '085155CE'}:
        return 'capture exact mounted technique, stage pair and first native consumer, including UI ancestry'
    if '08F68EE0' in sink or site == '00001F76':
        return 'identify provider result and first live reader of each handle exported by 00001340'
    if site in {'000381BB', '00038443'}:
        return 'DEFERRED_NORMALIZED header, selector, backing, context and live submit generation'
    if '08F68DC0' in sink or site in {'000B484E', '000B4911', '000AF115'}:
        return 'capture the actual span producer, recorder context, epoch/slot and completion receipt'
    if site in {'025D3512', '025D3538', '025D355E'}:
        return 'capture outer 025D3360 return word, shell, lane identity, logical range and TLS alias gate'
    if '014C9990' in sink:
        return 'capture outer return, seed vs borrowed range (cfg+00/+08/+10/+18) and first live reader'
    if '08F68F' in sink:
        return 'capture logical clear target/view, load/store role, state and selected recorder owner'
    return 'capture outer return, logical descriptor/backing, selected view/format and lifetime on first native use'


def main(repo):
    census = repo / 'target/census'
    report = repo / 'target/rendermap/menu-x1/report'
    prior = load(census / 'r24-gates-g3.tsv')
    staged = defaultdict(list)
    for row in load(census / 'r25-c11-tip.tsv'):
        staged[row['producer_va'].upper().removeprefix('0X')].append(row)
    stock = defaultdict(list)
    for row in load(census / 'menu-path-tree.tsv'):
        stock[row['producer_va'].upper().removeprefix('0X')].append(row)
    reports = {}
    for filename, key in [('producer-first-hit.tsv', 'producer_va'), ('worklist.tsv', 'producer_va'),
                          ('boundary-hits.tsv', 'stub_elf_va')]:
        ledger = defaultdict(list)
        for lineno, row in enumerate(load(report / filename), 2):
            value = row[key].strip()
            if value:
                ledger[f'{int(value, 16):08X}'].append(lineno)
        reports[filename] = ledger

    rows = []
    shared = 0
    for previous in prior:
        row = dict(previous, pkg='c11')
        site = row['site_elf']
        if 'shard-row180 path ' in row['stock_evidence']:
            path = row['stock_evidence'].split('shard-row180 path ', 1)[1].rstrip(')')
            candidates = [s for s in staged[site] if s['path'] == path]
        else:
            candidates = staged[site]
        if len(candidates) == 1:
            current = candidates[0]
            row['note'] += f" | r25 default stage [{current['path']}]: {current['tip_status']}: {current['evidence']}"
        if row['kind'] == 'uncovered' and row['observed_or_static'] == 'observed':
            shared += 1
            row['owner'] = shared_owner(site, previous['note'].rsplit(' ', 1)[-1])
            evidence = stock[site]
            details = [f"{v['root_kind']}:{v['root']} ({v['evidence']})" for v in evidence]
            if details:
                row['stock_evidence'] += '; stock paths: ' + '; '.join(dict.fromkeys(details))
            for filename in ('producer-first-hit.tsv', 'worklist.tsv'):
                if indices := reports[filename][site]:
                    row['stock_evidence'] += f'; {filename} rows ' + ','.join(map(str, indices))
            row['note'] += '; witness: ' + shared_witness(site, row['condition'])
        elif row['kind'] == 'uncovered' and row['observed_or_static'] == 'static' and candidates:
            for stub in candidates[0]['sink'].split()[0:1]:
                if indices := reports['boundary-hits.tsv'][stub]:
                    row['stock_evidence'] += '; shared sink only: boundary-hits.tsv rows ' + ','.join(map(str, indices))
            if len(candidates) == 1 and not row['condition'].startswith('direct body '):
                row['note'] += '; witness: selected incoming return chain and exact primitive operands at this cut, not a sink-only hit'

        if site == '064D6A16':
            row.update(kind='stock-safe', fix_status='closed', owner='stock 03819340',
                       condition='512x512, one layer/mip, fmt 1C, usage 0x28; returns size/alignment via RDX/RCX',
                       stock_evidence='original ELF 064D69D5..064D6A21; handoff-census-p2.md block B',
                       note='Pure layout arithmetic/table walk; 0133EEE0/00256670/00256950 are CPU helpers. Preserve original zero-return sizing, stock aligned heap call and failure continuation.')
        if site == '064D7EE7':
            row.update(kind='native', fix_status='closed', owner='attach_ps5_row180_named_scopes.py:259; mounted effect lookup',
                       function='02F365B0 prefilter_env_map startup declarations and named-shell publications',
                       condition='effect metadata scan + CPU state and 02F36922 CALL / 02F3695B tail JMP',
                       stock_evidence='original ELF 02F365B0..02F369A4; handoff-ngraph.md; current stage exact named constructor cuts',
                       note='Startup operation only. No command emission inside this function; downstream emitter remains separate; named owner must admit exact cell/hash/return chain.')
        if site == '064D740A':
            row['note'] += '; 0637E3B8/43F now route inline misses for trailmap/trailmapCompute (FXDB ready); 0637E446 wrapper still separate. Do not equate render wrapper, inline render cell and compute cell.'
        if site == '064D7DD3':
            row['note'] += '; classifier 02996A72 is already G5-owned for exact 02996A77 return; broader classifier branches are not thereby served.'
        if site == '02F2EB84':
            row.update(function='Cascade live-seeded vertex root', owner='02C1F370 shared vertex owner family',
                       condition='destination owner+370; 15 x 16; flags 104; live CPU seed owner+60 span F0; no secondary backing',
                       note=row['note'] + '; witness concrete owner/publication plus seed writers, reader return/mode and destruction generation. Generic upload alone is not safe with stock readers.')
        if site == '041574B0':
            row.update(owner='c4 / incumbent 014C9990 family (borrowed span not yet admitted)',
                       condition='C27 mode 2; 48h x 30h; cfg+10=[0C08BB48], cfg+18=0xD80; attr=live R12D',
                       note=row['note'] + '; witness backing origin/range and ownership at 04157467, consumer 00927F35, and release 064DC3AF.')
        if site == '03A6DBD4':
            row.update(owner='shared 025D3360 triple-root owner family',
                       condition='three fresh shell calls (shell,1,0x2004,4,2,0; 2,2D,0,0)',
                       note=row['note'] + '; witness slot/entry count 0C099EA8, selected lane and recorded consumers 0134FC15/013500C8 and 061E7A89/061E7B91, retire 064DC3C7.')
        if site == '064DA1D0':
            row['note'] += '; witness both incoming returns 0350814D/03828772, source span N+1 x 80 at RBP-5080, key and native record binding at 064DA4EA/061AD17C.'
        if site == '064D8992':
            row['condition'] = 'row uses immediate mode 2, which calls 04157040 + 03A6DAF0 before typed/raw bank'
            row['note'] += '; 025D4490 leaves are G5-owned for exact return 066FF1D6; live auxiliary owners still open.'
        if site == '066FF1D1':
            row.update(kind='native', fix_status='closed', owner='startup_row180_ph_g5.rs:339',
                       note='Stock CPU call records the exact 066FF1D6 ancestry; all four root and six view children are native G5 for this recipe. TLS flag arms affect the input, not reach of the CPU call.')
        if site == '0650872B':
            row['note'] = 'c2 recorder ingress: acquire_weathering_accesses. Witness RBX (TLS ctx), +1218C/+12110/+12114/+121B0, four alias/backing IDs and first bind at 06508995 -> 0633B760; later access sites also remain. Installer identity checks are not a recorded hazard.'
        rows.append(row)

    if shared != 37:
        raise ValueError(f'expected 37 shared observed input rows, got {shared}')

    add(rows, '064D6A82', 'Aligned engine heap allocation for calculated span', 'stock-safe', 'stock engine heap',
        'RDI=[0E7911C0], RSI=rounded span, RDX=max(0x100, out_align)',
        'ELF 064D6A1B..064D6ACA; handoff-census-p2.md block B', 'closed',
        'Preserve zero/span arm, allocation failure diagnostic 064D8DA9, and TLS-dependent publication to 0BF1F6A8. This does not mark the indirect target resolved.')
    add(rows, '0637E3B8', 'C15 inline trailmap render-cell publication', 'native', 'attach_ps5_effect_params.py:51',
        'on stock miss and FXDB ready, use native CPU effect (plus stock-shaped +0 parameter header)',
        'original merge store to 0B422E10; native attach invokes skylinevice_effect_params_inline_lookup', 'closed',
        'This publication is not the 0637E452 wrapper. Lookup/mount uncertainty remains separately at 0637E459.')
    add(rows, '0637E43F', 'C15 inline trailmapCompute-cell publication', 'native', 'attach_ps5_effect_params.py:52',
        'on stock miss and FXDB ready, use typed native effect', 'ELF merge store to 0B422E18', 'closed',
        'Keep original stock hit/not-ready branches; compute dispatch coverage separate.')
    add(rows, '0637E459', 'C15 trailmap pass-count reader', 'owner-refusal', 'attach_ps5_effect_params.py:81-90',
        'inline owner returns stock null on not-ready or native lookup miss; reader requires 0B422E10',
        'ELF 0637E3B8, 0637E459; native stage interception at probe store only', 'open',
        'Witness ready byte 0E3F2030, inline lookup return and both 0B422E10 and 0CDE70B8; on miss record actual mounted effect names and both +CF8/+C98 tables.')
    add(rows, '00C7E78D', 'C15 native trailmapRender parameter binding', 'uncovered', 'attach_ps5_row180_p3.py (detached, not installed)',
        'exact 03948EDA <- 0637E44B and selected member (member & ~3)==3D73851C',
        'ELF 03949741 tail -> 00C7E6E0; handoff-census-p3.md', 'open',
        'Witness selected member class, receiver 0DDB0438/vptr, wrapper+0 and native parameter layout. Separate 00C7DE90 heap path needs 0E3F5360 and live side counts.')
    add(rows, '02996A72', 'Cascade classifier scalar triple', 'native', 'startup_row180_ph_g5.rs C16_TRIPLE',
        '025D3360 exact 02996A77 enclosing return; root keys by live shell and lane',
        'ELF CALL 02996A72 and G5 per-lane table; historical r17 survey 1', 'closed',
        'Only this triple; do not close whole classifier 02996430.')
    add(rows, '06508995', 'Weathering body called by C11 hazard/context wrapper', 'guarded', 'startup_row180_weathering3.rs / c2',
        '065086E0 selects context 0x3D; CALL passes FB68/70 plus FB28/30 and native-null C11 alias cells',
        'ELF 06508709,06508718,06508979..0650899A', 'open',
        'Capture exact arg registers and backing IDs; tie the scoped recorder access and subsequent weathering compute to one command generation.')
    add(rows, '061AD17C', 'C28 fourth-word billboard record GPU input', 'guarded', 'deftex and Tail A guards / native record owner missing',
        'count>0; both keyed and direct fallback entries encode legacy fourth word for 0x5000 bank',
        'ELF 061AD125..061AD19F; handoff-row180-c28rec.md', 'open',
        'Witness 0BF2AF94, selected bank 0E6B6FE8, key/root provenance, both entries, 011F5F97 and the actual native bind/lease retirement.')

    out = census / 'r25-gates-c11.tsv'
    with out.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, FIELDS, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)
    written = load(out)
    if written != rows or any(None in row for row in written):
        raise ValueError('ledger round-trip failed')
    print(len(written), Counter((r['kind'], r['fix_status']) for r in written))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('repo', type=Path)
    main(parser.parse_args().repo)
