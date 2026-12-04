"""Report unresolved menu gate rows from a merged census."""

import argparse
from collections import Counter
from pathlib import Path

from merge_gates import AUDIT_SCOPES, CENSUS, COLS, read_rows, site, write_table


def on_menu(row):
    scope = row.get('scope', '')
    return (scope not in AUDIT_SCOPES and (bool(scope) or row['pkg'] != 'w1')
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
    menu = [r for r in rows if on_menu(r)]
    if not menu:
        print('MAP GATE: master gate table contains no menu-path rows')
        return 1
    blockers = [r for r in menu if unresolved(r)]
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
