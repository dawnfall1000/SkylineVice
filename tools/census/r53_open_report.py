"""Publish the r53-x3 open title gate snapshot and the r53 dispatch ownership gap."""

import argparse
from collections import Counter
from pathlib import Path

from map_gate import on_menu, unresolved
from merge_gates import CENSUS, COLS, read_rows, site, verify_history, write_table

EXPECTED = {
    50: ('q1', *(f'r{i}' for i in range(1, 5))),
    51: (*(f's{i}' for i in range(1, 14)), *(f't{i}' for i in range(1, 7))),
    52: (*(f'u{i}' for i in range(1, 14)), *(f'v{i}' for i in range(1, 8))),
}
NO_TITLE_INPUT = {'r51-gates-t5.tsv', 'r52-gates-v4.tsv', 'r52-gates-v6.tsv'}
EXPECTED_EMPTY = {'r51-gates-s4.tsv', 'r51-gates-s13.tsv', 'r51-gates-t6.tsv', 'r52-gates-v3.tsv'}
G3 = {'o2', 'h1', 'k2', 'm1', 'm3', 'n3', 'p4', 'r2', 'r4'}


def route(r):
    """Owner area is not a claim that a runtime owner exists. Assign only briefed work."""
    pkg, pc, root, source = r['pkg'], site(r['site_elf']), r['root'].lower(), r['source']
    role, owner = r['function'].lower(), r['owner'].lower()
    ancestry = r['history']
    cross = 'startup/menu shared'
    startup = 'startup group'
    menu = 'menu path'
    if pkg == 'x2':
        weather = 'weathering' in root
        return 'Weathering tiled draws' if weather else 'Shadow/depth and shared readers', menu, 'g1' if weather else 'g2'
    if 'r43-gates-j4.tsv:' in ancestry or pkg in {'s6', 'u3'}:
        return 'Command spans and typed deferred content', cross, 'g4'
    if (pkg in {'r4', 'u11'} or 'audio' in root or 'r50-gates-r4.tsv:' in ancestry):
        return 'Audio/cue and startup movie', cross, 'g3' if 'r50-gates-r4.tsv:' in ancestry else ''
    if pkg in {'o2', 'r1'}:
        return 'Water simulation and consumers', cross, 'g3'
    if pkg == 'u6':
        return 'Scaleform texture producers and reads', menu, 'x1'
    if pkg == 'u1' and pc == '01A21276':
        # The declaration is x1; typed draw input / matrix/dither publication
        # does not follow from the declaration fix or from the three u6 cuts.
        return 'Scaleform typed draw inputs', menu, ''
    if source == 'r51-gates-s9.tsv' and 'startup_reader_pipelines' in role:
        return 'Reader pipeline integration', menu, 'x1'
    if pkg == 'u1' and 'sampler table' in role:
        return 'Host sampler/pipeline binding', menu, ''  # no exact-selected g7 pass joined
    if 'alternate deferred jobs' in root:
        return 'Alternate deferred jobs', menu, ''
    if (pkg in {'u2', 'u10'} or '062f6d30' in root or '062fcd80' in role
            or 'deferred tiled' in owner):
        assigned = 'g3' if pkg in G3 else 'g6'
        return 'Deferred tiled and light proxy', menu, assigned
    if pc == '0148C511' or 'accelerationbucket' in role:
        return 'Acceleration bucket and legacy pools', cross, 'g3' if 'r41-gates-h1.tsv:30' in ancestry else ''
    if ('terrain' in root or 'terrain' in role or 'terrain' in owner
            or pc.startswith(('0354', '03745', '03746', '03DEB'))):
        assigned = 'g5' if pkg in {'s2', 's7', 'r2'} else 'g3' if pkg in G3 else ''
        return 'Terrain raster, feedback and compression', cross, assigned
    if 'colorpicker' in role or pc in {'064D7DDD', '01317D61', '0386B3CB', '0025B260'}:
        return 'ColorPicker/G4', cross, 'g3' if pkg in G3 else ''
    if pc.startswith(('0260', '0120E17A', '02530FA8')) or 'firevolume' in role:
        return 'FireVolumes and vertex-record consumer', menu, 'g3' if pkg in G3 else ''
    if pkg in G3:
        return 'Startup factories, pools and scene bindings', startup, 'g3'
    if pkg == 'f3' or pc == '0699BEA0':
        return 'Row 181 lifecycle and mirror tail', startup, ''
    if pkg == 's3':
        return 'Texture compression alternate callers', cross, ''
    return 'Other startup/menu integration', cross, ''


def coverage(census, history):
    loaded = Counter(r['source'] for r in history)
    missing_title = []
    for round_no, packages in EXPECTED.items():
        for pkg in packages:
            name = f'r{round_no}-gates-{pkg}.tsv'
            if loaded[name] == 0:
                state = 'header only' if (census / name).is_file() else 'missing shard'
                if name in EXPECTED_EMPTY and state == 'header only':
                    state += '; expected bookkeeping/audit'
                elif name in NO_TITLE_INPUT:
                    state += '; shader assignment, no title ledger assumed'
                else:
                    missing_title.append(name)
                print(f'  INPUT {name}: {state}')
    return missing_title


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--census', type=Path, default=CENSUS)
    parser.add_argument('--master', type=Path, required=True)
    parser.add_argument('--history', type=Path, required=True)
    parser.add_argument('--previous', type=Path, required=True)
    parser.add_argument('--open', type=Path, required=True)
    parser.add_argument('--unowned', type=Path, required=True)
    args = parser.parse_args()
    paths = [p.resolve() for p in (args.master, args.history, args.previous, args.open, args.unowned)]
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
            open_rows.append({**row, 'owner_area': area, 'path': path, 'assigned_r53': assigned})
    open_rows.sort(key=lambda r: (r['owner_area'], r['assigned_r53'], r['path'], r['pkg'],
                                  site(r['site_elf']), r['function'], r['condition']))
    unowned = [r for r in open_rows if not r['assigned_r53']]
    columns = [*COLS, 'owner_area', 'path', 'assigned_r53']
    write_table(args.open, columns, open_rows)
    write_table(args.unowned, columns, unowned)
    status = Counter(r['fix_status'] for r in menu if not unresolved(r))
    cut_only = sum(r['scope'] == 'candidate' for r in open_rows)
    print(f'MAP GATE: {len(menu)} menu gate rows; {len(open_rows)} open ({cut_only} cut-only candidates); '
          f'{status["witness"]} witness-only; {len(master) - len(menu)} off-menu/audit rows excluded')
    print(f'{len(history)} source records; all {len(prior_refs)} previous-master references retained; '
          f'{status["closed"]} closed title rows')
    print(f'{len(open_rows) - len(unowned)} assigned in r53; {len(unowned)} no r53 owner')
    counts = Counter(r['owner_area'] for r in open_rows)
    gaps = Counter(r['owner_area'] for r in unowned)
    for area, count in sorted(counts.items()):
        print(f'  {area}: {count} open, {gaps[area]} no owner')
    print('Assigned: ' + ', '.join(f'{pkg}={n}' for pkg, n in sorted(Counter(
        r['assigned_r53'] for r in open_rows if r['assigned_r53']).items())))
    print('Audit source classes: ' + ', '.join(f'{kind}={n}' for kind, n in sorted(Counter(
        r['source_class'] for r in master if r['source_class'] != 'title').items())))
    missing_title = coverage(args.census, history)
    for n in (3, 4):
        name = f'r30-gates-w{n}.tsv'
        if not (args.census / name).is_file():
            print(f'  INPUT {name}: historical shard missing (also absent before r52)')
    if missing_title:
        print('PARTIAL: missing/empty expected r50–52 title gate data: ' + ', '.join(missing_title))
    print('Coverage: through r52 only; static menu-path reachability is not execution. '
          'Post-group lifecycle/services and unresolved indirect targets still need r53-w3/w4/w1 evidence.')
    print('Owner gaps: ' + args.unowned.name + ' (blank assigned_r53; runtime owner column unchanged).')
    return int(bool(open_rows or missing_title))


if __name__ == '__main__':
    raise SystemExit(main())
