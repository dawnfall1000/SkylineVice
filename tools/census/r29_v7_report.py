"""Summarize gate obligations by package (no title execution).

Usage: py -3.12 -I tools/census/r29_v7_report.py MASTER OUT_PKG_TSV
"""

import argparse
import csv
from collections import Counter, defaultdict
from pathlib import Path
from tempfile import NamedTemporaryFile


KINDS = ('uncovered', 'guarded', 'owner-refusal', 'native', 'stock-safe')
COLS = ('pkg', 'open', 'witness', 'closed', *(f'open_{kind}' for kind in KINDS),
        *(f'witness_{kind}' for kind in KINDS), 'cut_only_open', 'cut_only_witness')


def summarize(master):
    by = defaultdict(Counter)
    totals = Counter()
    with master.open(encoding='utf-8-sig', newline='') as stream:
        for row in csv.DictReader(stream, delimiter='\t'):
            scope, status = row['scope'], row['fix_status']
            totals[scope, status] += 1
            if row['reached_on_menu'] == 'no' or status == 'offmenu':
                continue
            if scope == 'gate':
                by[row['pkg']][status] += 1
                if status in ('open', 'witness'):
                    by[row['pkg']][f"{status}_{row['kind']}"] += 1
            elif scope == 'candidate' and status in ('open', 'witness'):
                by[row['pkg']][f'cut_only_{status}'] += 1
    if not totals:
        raise ValueError(f'{master}: no census rows')
    return by, totals


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('master', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    by, totals = summarize(args.master)
    staged = None
    try:
        with NamedTemporaryFile(mode='w', encoding='utf-8', newline='', delete=False,
                                dir=args.out.parent, prefix=args.out.name + '.', suffix='.tmp') as stream:
            staged = Path(stream.name)
            writer = csv.writer(stream, delimiter='\t', lineterminator='\n')
            writer.writerow(COLS)
            for pkg in sorted(by, key=lambda p: (-by[p]['open'], -by[p]['witness'], p)):
                writer.writerow([pkg, *(by[pkg][c] for c in COLS[1:])])
        staged.replace(args.out)
    finally:
        if staged is not None:
            staged.unlink(missing_ok=True)
    print(len(by), 'packages;', sum(v['open'] for v in by.values()), 'open;',
          sum(v['witness'] for v in by.values()), 'witness')
    print('scope/status:', dict(sorted(totals.items())))


if __name__ == '__main__':
    main()
