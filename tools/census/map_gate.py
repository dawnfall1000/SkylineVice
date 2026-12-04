"""Report unresolved menu gate rows from a merged census."""

import argparse
from collections import Counter
from pathlib import Path

from merge_gates import CENSUS, read_rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('master', type=Path, nargs='?', default=CENSUS / 'r24-gates-master.tsv')
    args = parser.parse_args()
    if not args.master.is_file():
        print(f'MAP GATE: {args.master} missing; regenerate the master census')
        return 1
    rows = [r for _, r in read_rows(args.master)]
    if not rows:
        print('MAP GATE: master gate table is empty')
        return 1
    menu = [r for r in rows if r.get('scope') not in ('probe', 'forecast')
            and not (r['pkg'] == 'w1' and not r.get('scope'))
            and r['fix_status'] != 'offmenu' and r.get('reached_on_menu') != 'no']
    if not menu:
        print('MAP GATE: master gate table contains no menu-path rows')
        return 1
    blockers = [r for r in menu if r['fix_status'] not in ('closed', 'witness')
                or (r['fix_status'] == 'witness' and not r['note'])]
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
