"""For each path element of the open rows' full paths: containing function and its stage hook."""
import sys, json
from pathlib import Path
exec(open(r'D:/SkylineVice/target/wk-r37-d1/anc2.py').read().split('anc, calls = {}, {}')[0])
out = {}
for e in sorted(els):
    if len(e) != 8:
        continue
    f = fstart(int(e, 16))
    if f is None:
        continue
    d = full(f)
    out[e] = dict(fn=f'{f:08X}', name=names.get(f, ''), hook=d)
json.dump(out, open(D / 'pathfn.json', 'w'), indent=0)
print(len(out), sum(1 for v in out.values() if v['hook']))
for a in sys.argv[1:]:
    print(a, out.get(a))
