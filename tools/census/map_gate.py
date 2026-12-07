"""Report unresolved menu gate rows from a merged census."""

import argparse
from collections import Counter
from pathlib import Path

from merge_gates import (AUDIT_SCOPES, CENSUS, COLS, TABLE, classify_source, gate_key,
                         read_rows, site, write_table)


def source_class(row):
    """Recorded class, or the class merge_gates assigns to the row's source table.

    Masters written before r53-x3 have no source_class column; their shader
    coverage (r51-t3), overlay (r52-u13) and RAX review rows carry scope 'gate'
    and were counted as title gates (the 670-open report).
    """
    if 'source_class' in row:
        return row['source_class'] or 'title'
    match = TABLE.fullmatch(row.get('source', ''))
    if match is None:
        return 'title'
    return classify_source(match[0], int(match[1]), match[2], {**row, 'source_class': ''})[0]


def on_menu(row):
    scope = row.get('scope', '')
    return (scope not in AUDIT_SCOPES and (bool(scope) or row['pkg'] != 'w1')
            and source_class(row) == 'title'
            and row['fix_status'] != 'offmenu' and row.get('reached_on_menu') != 'no')


def unresolved(row):
    return (row['fix_status'] not in ('closed', 'witness', 'offmenu')
            or (row['fix_status'] == 'witness' and not row['note']))


def write_open_rows(path, rows):
    ordered = sorted((r for r in rows if unresolved(r)), key=lambda r: (
        not on_menu(r), r['pkg'], r.get('owner', ''), site(r['site_elf']),
        r.get('source', ''), r.get('history', '')))
    write_table(path, ['menu_blocker', *COLS], (
        {'menu_blocker': 'yes' if on_menu(r) else 'no', **{key: r.get(key, '') for key in COLS}}
        for r in ordered))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('master', type=Path, nargs='?', default=CENSUS / 'r24-gates-master.tsv')
    parser.add_argument('--open-rows', type=Path,
                        help='write all unresolved rows grouped by package, including audit rows')
    args = parser.parse_args()
    if args.open_rows and args.open_rows.resolve() == args.master.resolve():
        parser.error('--open-rows must not overwrite the master')
    if not args.master.is_file():
        print(f'MAP GATE: {args.master} missing; regenerate the master census')
        return 1
    rows = [r for _, r in read_rows(args.master)]
    if not rows:
        print('MAP GATE: master gate table is empty')
        return 1
    if args.open_rows:
        write_open_rows(args.open_rows, rows)
    if 'source_class' not in rows[0]:
        print('MAP GATE: warning: master predates source classification; '
              'non-title rows reclassified from their source table (regenerate with merge_gates.py)')
    menu = [r for r in rows if on_menu(r)]
    if not menu:
        print('MAP GATE: master gate table contains no menu-path rows')
        return 1
    blockers = [r for r in menu if unresolved(r)]
    identities = Counter(gate_key(r) for r in menu)
    duplicate = {key: n for key, n in identities.items() if n > 1}
    if duplicate:
        # One gate identity is one gate; a master that repeats it double-counts.
        print(f'MAP GATE: warning: {sum(duplicate.values()) - len(duplicate)} duplicate menu rows '
              f'over {len(duplicate)} identities; counting unique identities')
        seen = set()
        blockers = [r for r in blockers if not (gate_key(r) in seen or seen.add(gate_key(r)))]
    witness = [r for r in menu if r['fix_status'] == 'witness' and r['note']]
    cut_only = sum(r.get('scope') == 'candidate' for r in blockers)
    print(f'MAP GATE: {len(menu)} menu gate rows; {len(blockers)} open '
          f'({cut_only} cut-only candidates); {len(witness)} witness-only; '
          f'{len(rows) - len(menu)} off-menu/audit rows excluded')
    for pkg, count in sorted(Counter(r['pkg'] for r in blockers).items()):
        print(f'  {pkg}: {count} open')
    for r in (blockers or witness)[:40]:
        label = 'OPEN' if blockers else 'WITNESS'
        if r.get('scope') == 'candidate':
            label += ' (cut-only)'
        print(f"  {label} {r['pkg']} {r['site_elf']} {r['kind']} "
              f"{(r['condition'] if blockers else r['note'])[:100]}")
    if blockers:
        print('MAP GATE: close open gates or record the exact value each witness still needs')
    return int(bool(blockers))


if __name__ == '__main__':
    raise SystemExit(main())
