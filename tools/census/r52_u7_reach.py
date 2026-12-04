"""r52-u7: per-callback sink reach over r36_c1_row181_walk.py TSVs (title-free).

Reads <walkdir>/walk-<CB>.tsv and rows.tsv; prints per row: functions, unowned direct sinks
(AGC 08F68D80..08F69300, direct memory 08F669F0/08F66A10, legacy descriptor pool
0011FFF0/025D1FC0/025D21D0), unhooked indirect frontiers, depth-capped unknowns, hooked sites.
Writes <walkdir>/reach.json for the gate table generator.
"""
import csv, json, sys
from collections import defaultdict, deque
wd = sys.argv[1]
AGC = (0x08F68D80, 0x08F69300)
MEM = {0x08F669F0, 0x08F66A10}
POOL = {0x0011FFF0, 0x025D1FC0, 0x025D21D0}
def sink(t):
    return 'agc' if AGC[0] <= t < AGC[1] else 'mem' if t in MEM else 'pool' if t in POOL else None
rows = list(csv.DictReader(open(f'{wd}/rows.tsv'), delimiter='\t'))
out = {}
for r in rows:
    cb = r['callback']; tr = int(r['true_row'])
    if not 181 <= tr <= 220: continue
    try: w = list(csv.DictReader(open(f'{wd}/walk-{cb}.tsv'), delimiter='\t'))
    except FileNotFoundError: continue
    expanded = {}; edges = defaultdict(list); fronts = defaultdict(list)
    for x in w:
        if x['row'] == 'fn': expanded[x['function']] = x
        elif x['row'] in ('call', 'tail'): edges[x['function']].append((x['site'], x['target_or_kind'], x['windows']))
        elif x['row'] == 'frontier': fronts[x['function']].append((x['site'], x['target_or_kind'], x['detail'], x['windows']))
    depth = {cb.zfill(8): 0}; par = {}
    q = deque([cb.zfill(8)])
    while q:
        f = q.popleft()
        for site, t, win in edges.get(f, []):
            if win or t in depth: continue
            if sink(int(t, 16)): continue
            if t in expanded:
                depth[t] = depth[f] + 1; par[t] = (f, site); q.append(t)
    reach = sorted(depth)
    sinks = []; hooked = 0; unknown = set(); indirect = []
    for f in reach:
        for site, t, win in edges.get(f, []):
            if win: hooked += 1; continue
            s = sink(int(t, 16))
            if s: sinks.append((f, site, t, s))
            elif t not in expanded and int(t, 16) < 0x08F67000: unknown.add(t)
        for site, kind, detail, win in fronts.get(f, []):
            if not win: indirect.append((f, site, kind, detail))
    def path(f):
        p = []
        while f in par: p.append(f); f = par[f][0]
        p.append(f); return list(reversed(p))
    out[tr] = dict(callback=cb, hash=r['hash'], functions=len(reach), sinks=[dict(fn=f, site=s, target=t, kind=k, path=path(f)) for f, s, t, k in sinks],
                   hooked_sites=hooked, unknown=sorted(unknown), indirect=[dict(fn=f, site=s, kind=k, detail=d) for f, s, k, d in indirect], reach=reach)
    print(tr, cb, 'fns', len(reach), 'sinks', len(sinks), 'sink-fns', len({s[0] for s in sinks}), 'hooked', hooked, 'unknown', len(unknown), 'indirect', len(indirect), flush=True)
json.dump(out, open(f'{wd}/reach.json', 'w'))
