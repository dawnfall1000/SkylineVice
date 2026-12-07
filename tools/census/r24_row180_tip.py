"""r24-g3: classify every row-180 shard row against the current tip installer set.
GPU-free: runs attach_ps5_arena in memory against target/ps5-boot-current/retail.exe.
Usage: py -3.12 -B stage_row180.py <worktree> <out.tsv>
"""
import csv, sys, json, pickle
from pathlib import Path

wt = Path(sys.argv[1]); out = Path(sys.argv[2])
sys.path.insert(0, str(wt / 'tools/title-startup'))
import census_join as cj

repo = Path('D:/SkylineVice')
stage = cj.Stage(repo)
rows = list(csv.DictReader(open(repo / 'target/census/shard-row180.tsv', encoding='utf-8'), delimiter='\t'))
res = []
for r in rows:
    known = {r['coverage'].strip().lower()} if r['coverage'] else set()
    try:
        status, ev = stage.classify(r, known)
    except Exception as e:  # noqa
        status, ev = 'error', [repr(e)]
    res.append((r, status, ev))
with open(out, 'w', newline='', encoding='utf-8') as f:
    w = csv.writer(f, delimiter='\t', lineterminator='\n')
    w.writerow(['producer_va', 'path', 'sink', 'kind', 'owner_cell', 'shard_coverage', 'tip_status', 'evidence', 'notes'])
    for r, s, ev in res:
        w.writerow([r['producer_va'], r['path'], r['sink'], r['kind'], r['owner_cell'], r['coverage'], s, ' | '.join(ev), r['notes'][:300]])
# also dump patch windows for later lookups
json.dump([[lo - cj.BIAS, hi - cj.BIAS, f, line] for lo, hi, f, line in stage.patch_windows],
          open(out.with_suffix('.windows.json'), 'w'))
print('stage sha', stage.stage_sha, 'windows', len(stage.patch_windows))
from collections import Counter
print(Counter((r['coverage'], s) for r, s, _ in res))
