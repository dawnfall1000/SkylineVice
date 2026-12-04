"""r29 v7: per-package menu-path open-gate report from a merged master (no title execution).

Usage: py -3.12 -I tools/census/r29_v7_report.py MASTER OUT_PKG_TSV
"""
import csv
import sys
from collections import Counter, defaultdict

master, out = sys.argv[1], sys.argv[2]
rows = list(csv.DictReader(open(master, encoding='utf-8'), delimiter='\t'))
gate = [r for r in rows if r['scope'] == 'gate' and r['reached_on_menu'] != 'no']
by = defaultdict(Counter)
for r in gate:
    by[r['pkg']][r['fix_status']] += 1
    if r['fix_status'] in ('open', 'witness'):
        by[r['pkg']]['open_' + r['kind']] += 1
cols = ['pkg', 'open', 'witness', 'closed', 'open_uncovered', 'open_guarded', 'open_owner-refusal',
        'open_native', 'open_stock-safe']
with open(out, 'w', encoding='utf-8', newline='') as f:
    w = csv.writer(f, delimiter='\t', lineterminator='\n')
    w.writerow(cols)
    for pkg in sorted(by, key=lambda p: -by[p]['open']):
        w.writerow([pkg] + [by[pkg][c] for c in cols[1:]])
print(len(by), 'packages;', sum(v['open'] for v in by.values()), 'open;',
      sum(v['witness'] for v in by.values()), 'witness')
