"""r36-c1: which walked functions still reach console GPU/memory imports without
passing an installer patch window. Input: r36_c1_row181_walk.py TSV.

AGC range 08F68D80..08F69300 (sceAgc*/sceAgcDriver* PLT stubs named in
target/census/menu-path-tree.tsv), direct memory 08F669F0/08F66A10.
An edge whose call site lies in a patch window does not propagate reach
(the installer owns or guards that call). Unexpanded functions (depth cap)
are reported as 'unknown'.

Usage: py -3.12 -I tools/census/r36_c1_sink_reach.py walk.tsv root [root...]
"""
import csv
import sys
from collections import defaultdict

rows = list(csv.DictReader(open(sys.argv[1], encoding='utf-8'), delimiter='\t'))
roots = [r.upper().zfill(8) for r in sys.argv[2:]]
AGC = (0x08F68D80, 0x08F69300)
MEM = {0x08F669F0, 0x08F66A10}
edges = defaultdict(list)
expanded = set()
frontiers = defaultdict(list)
for r in rows:
    if r['row'] == 'fn':
        expanded.add(r['function'])
    elif r['row'] in ('call', 'tail'):
        edges[r['function']].append((r['site'], r['target_or_kind'], r['windows']))
    elif r['row'] == 'frontier':
        frontiers[r['function']].append((r['site'], r['detail'], r['windows']))


def sink(t):
    v = int(t, 16)
    return 'agc' if AGC[0] <= v < AGC[1] else 'mem' if v in MEM else None


reach = {}
for fn in expanded:
    for site, t, w in edges[fn]:
        if not w and sink(t):
            reach.setdefault(fn, set()).add(sink(t))
changed = True
while changed:
    changed = False
    for fn in expanded:
        for site, t, w in edges[fn]:
            if w or t not in reach:
                continue
            before = len(reach.setdefault(fn, set()))
            reach[fn] |= reach[t]
            changed |= len(reach[fn]) != before


def status(t):
    if sink(t):
        return 'SINK:' + sink(t)
    if t not in expanded:
        return 'unknown(depth/leaf)'
    s = reach.get(t)
    return ('reaches:' + '+'.join(sorted(s))) if s else 'cpu-or-owned'


for root in roots:
    print(f'== {root} ({status(root)})')
    for site, t, w in edges[root]:
        print(f'  {site} -> {t}  {"HOOKED " + w.split(";")[0] if w else status(t)}  '
              f'frontiers={len(frontiers.get(t, []))}')
