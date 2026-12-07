"""Publish the r56-a2 open title gate snapshot grouped by owner (no title execution).

Reads a master and history written by merge_gates.py and writes:
  --open      every unresolved menu-path title gate with owner_area and assigned_r56
  --by-owner  one row per (assigned_r56, owner_area); open_gates sums to the
              number of unique open menu gate identities (checked, exit 2 if not)
Owner area extends r53_open_report.route for packages added in rounds 53-55.
assigned_r56 is the briefed round-55/56 package scope (r56-packages.md,
2026-12-04 plan), never a claim that a runtime owner exists. Blank = no owner.
"""

import argparse
from collections import Counter, defaultdict
from pathlib import Path

from map_gate import on_menu, unresolved
from merge_gates import CENSUS, COLS, gate_key, read_rows, site, verify_history, write_table
from r53_open_report import route as r53_route

# Round 53-56 tables expected when the round is complete. Header-only means the
# package published no title gate; a missing file is reported as partial input.
EXPECTED = {
    53: ('g1', 'g2', 'g3', 'g4', 'g5', 'g6', 'g7', 'g8', 'w1', 'w3', 'w4',
         'x1', 'x2', 'x3', 'x4', 'z1'),
    54: (*(f'p{i}' for i in range(1, 13)), 'q1'),
    55: tuple(f'n{i}' for i in range(1, 7)),
    56: tuple(f'a{i}' for i in range(1, 11)),
}
EXPECTED_EMPTY = {'r53-gates-g8.tsv', 'r53-gates-x4.tsv', 'r56-gates-a2.tsv'}

WATER_CTX = ('0195D', '0851F', '028465', '0284686')
BINDER = ('0009B5AA', '08514DC0', 'startup_reader_draws', 'startup_water_draws',
          'startup_sv_binder')


def route(row):
    """(owner_area, path, assigned_r56) for one open menu-path row."""
    area, path, _ = r53_route(row)
    pkg, pc = row['pkg'], site(row['site_elf'])
    text = ' '.join((row['root'], row['function'], row['condition'])).lower()
    if area == 'Other startup/menu integration':
        if pkg == 'n5':
            area, path = 'Main-menu movie and UI layers', 'menu path'
        elif pc.startswith(WATER_CTX) or 'shallowwater' in text or 'ctx interface' in text:
            area, path = 'Water ctx interface and compute', 'startup/menu shared'
        elif pkg in {'n1', 'p5', 'p7'} or pc.startswith(BINDER) or 'binder' in text:
            area, path = 'Pass slots, binder and reader draws', 'menu path'
        elif pkg in {'w4', 'p4', 'n4'}:
            area, path = 'Post-group system services', 'startup group'
    if area == 'FireVolumes and vertex-record consumer' and 'deferred_tiled' in text:
        area = 'Deferred tiled and light proxy'
    assigned = {
        'Command spans and typed deferred content': 'a4',
        'Deferred tiled and light proxy': 'a5',
        'FireVolumes and vertex-record consumer': 'a6',
        'Audio/cue and startup movie': 'a8',
        'Scaleform typed draw inputs': 'a10',
        'Scaleform texture producers and reads': 'a10',
        'Main-menu movie and UI layers': 'n5',
        'Weathering tiled draws': 'n3',
        'Water ctx interface and compute': 'n2',
        'Water simulation and consumers': 'n6',
        'Host sampler/pipeline binding': 'n6',
        'Pass slots, binder and reader draws': 'n1' if pkg == 'n1' else 'n6',
    }.get(area, '')
    if area == 'Water simulation and consumers' and 'compute stage select' in row['kind']:
        assigned = 'n2'
    if area == 'Shadow/depth and shared readers' and pc == '01A21276':
        area, path, assigned = 'Scaleform typed draw inputs', 'menu path', 'a10'
    return area, path, assigned


def coverage(census, history):
    loaded = Counter(r['source'] for r in history)
    partial = []
    for round_no, packages in EXPECTED.items():
        for pkg in packages:
            name = f'r{round_no}-gates-{pkg}.tsv'
            if loaded[name]:
                continue
            state = 'header only' if (census / name).is_file() else 'missing shard'
            if name in EXPECTED_EMPTY and state == 'header only':
                state += '; expected (no title gate)'
            else:
                partial.append(name)
            print(f'  INPUT {name}: {state}')
    return partial


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--census', type=Path, default=CENSUS)
    parser.add_argument('--master', type=Path, required=True)
    parser.add_argument('--history', type=Path, required=True)
    parser.add_argument('--previous', type=Path, required=True,
                        help='previous master; every one of its source references must survive')
    parser.add_argument('--open', type=Path, required=True)
    parser.add_argument('--by-owner', type=Path, required=True)
    parser.add_argument('--skip-coverage', action='store_true', help='fixture use: no round inputs')
    args = parser.parse_args()
    paths = [p.resolve() for p in (args.master, args.history, args.previous, args.open, args.by_owner)]
    if len(set(paths)) != len(paths):
        parser.error('input and output paths must be distinct')
    master = [r for _, r in read_rows(args.master)]
    history = [r for _, r in read_rows(args.history)]
    previous = [r for _, r in read_rows(args.previous)]
    verify_history((r['history'] for r in history), master)
    prior_refs = {ref for r in previous for ref in r['history'].split('; ')}
    lost = prior_refs - {r['history'] for r in history}
    if lost:
        parser.error(f'{len(lost)} prior references missing: {sorted(lost)[:10]}')
    menu = [r for r in master if on_menu(r)]
    if not menu:
        parser.error('no title menu-path rows')
    open_rows = []
    for row in menu:
        if unresolved(row):
            area, path, assigned = route(row)
            open_rows.append({**row, 'owner_area': area, 'path': path, 'assigned_r56': assigned})
    open_rows.sort(key=lambda r: (r['assigned_r56'] or '~', r['owner_area'], r['pkg'],
                                  site(r['site_elf']), r['function'], r['condition']))
    unique = {gate_key(r) for r in open_rows}
    groups = defaultdict(list)
    for r in open_rows:
        groups[r['assigned_r56'] or 'none', r['owner_area']].append(r)
    summary = [{
        'assigned_r56': owner, 'owner_area': area, 'open_gates': len(rows),
        'cut_only': sum(r['scope'] == 'candidate' for r in rows),
        'packages': ','.join(sorted({r['pkg'] for r in rows})),
        'sites': ','.join(sorted({site(r['site_elf']) for r in rows})),
    } for (owner, area), rows in sorted(groups.items(), key=lambda kv: (kv[0][0] == 'none', kv[0]))]
    total = sum(r['open_gates'] for r in summary)
    write_table(args.open, [*COLS, 'owner_area', 'path', 'assigned_r56'], open_rows)
    write_table(args.by_owner, ['assigned_r56', 'owner_area', 'open_gates', 'cut_only',
                                'packages', 'sites'], summary)
    status = Counter(r['fix_status'] for r in menu if not unresolved(r))
    print(f'MAP GATE: {len(menu)} menu gate rows; {len(open_rows)} open; '
          f'{status["witness"]} witness-only; {status["closed"]} closed; '
          f'{len(master) - len(menu)} off-menu/audit rows excluded')
    print(f'{len(history)} source records; all {len(prior_refs)} previous-master references retained')
    by_owner = Counter()
    for r in summary:
        by_owner[r['assigned_r56']] += r['open_gates']
    print('By owner: ' + ', '.join(f'{k}={v}' for k, v in sorted(by_owner.items())))
    print(f'CHECK sum by owner {total} == unique open identities {len(unique)}: '
          f'{"ok" if total == len(unique) == len(open_rows) else "MISMATCH"}')
    if total != len(unique) or len(unique) != len(open_rows):
        return 2
    partial = [] if args.skip_coverage else coverage(args.census, history)
    if partial:
        print('PARTIAL: missing or empty round 53-56 inputs: ' + ', '.join(partial))
    return int(bool(open_rows or partial))


if __name__ == '__main__':
    raise SystemExit(main())
