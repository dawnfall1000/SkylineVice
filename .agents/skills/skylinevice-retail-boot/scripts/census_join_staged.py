"""Join a ps5_producer_census walk against a staged PE and the native owner sources.

Usage: py -3.12 -B census_join_staged.py <tag>
  reads  D:/SkylineVice/target/census/walk-r62-<tag>/static_producers.json
  writes $JOIN_OUT (default D:/SkylineVice/target/census/join-r62-<tag>)/row<tag>-join.tsv
Environment overrides (join against the tree you will actually boot, not an older stage):
  JOIN_WT   source worktree whose crates/ + installers/ name admitted returns
  JOIN_PE   staged retail.exe built from that worktree
  JOIN_OUT  output dir
Classes per boundary row:
  site-patched   staged bytes at the call site differ from stock
  upstream-cut   a call on the root->site path is patched
  owner-named    sink is hooked and the site's return VA is a constant in owner sources
  owner-unnamed  sink is hooked but this return is not named (gate OR a caller-agnostic owner)
  stock          nothing patched on the path or at the sink (gate OR proven unreachable)
The join cannot see caller-agnostic admission or unreachability; overlay worker dispositions.
"""
import collections, csv, json, os, re, struct, sys
from pathlib import Path
import pefile

ROOT = Path('D:/SkylineVice')
WT = Path(os.environ.get('JOIN_WT', 'D:/SkylineVice-wt/r57-menu'))
TAG = sys.argv[1] if len(sys.argv) > 1 else '189'
WALK = ROOT / f'target/census/walk-r62-{TAG}'
OUT = Path(os.environ.get('JOIN_OUT') or ROOT / f'target/census/join-r62-{TAG}')
OUT.mkdir(parents=True, exist_ok=True)
PE = Path(os.environ.get('JOIN_PE', str(ROOT / 'target/wk-integ-r57/retail.exe')))
SHIFT = 0x10000

pe = pefile.PE(str(PE), fast_load=True)
staged = lambda va, n: pe.get_data(va + SHIFT, n)

named = set()
for base in (WT / 'crates', WT / 'tools/title-startup/installers'):
    for p in list(base.rglob('*.rs')) + list(base.rglob('*.py')):
        for m in re.finditer(r'0x([0-9A-Fa-f]{4})_?([0-9A-Fa-f]{4})\b', p.read_text(encoding='utf-8', errors='replace')):
            named.add(int(m.group(1) + m.group(2), 16))

elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
phoff, phnum = struct.unpack_from('<Q', elf, 0x20)[0], struct.unpack_from('<H', elf, 0x38)[0]
segs = []
for i in range(phnum):
    t, fl, off, va, pa, fsz, msz, al = struct.unpack_from('<IIQQQQQQ', elf, phoff + i * 56)
    if t == 1:
        segs.append((va, off, fsz))
def elfb(va, n):
    for s, o, z in segs:
        if s <= va < s + z:
            return elf[o + va - s:o + va - s + n]
    return b''

hooked = {}
def sink_hooked(sink):
    if sink not in hooked:
        va = int(sink, 16)
        hooked[sink] = elfb(va, 32) != staged(va, 32)
    return hooked[sink]

out = []
for r in json.load(open(WALK / 'static_producers.json')):
    va = int(r['site'], 16)
    raw = bytes.fromhex(r['stock_bytes']) if r.get('stock_bytes') else b''
    ret = va + len(raw) if raw else None
    why = ''
    if raw and staged(va, len(raw)) != raw:
        cls = 'site-patched'
    else:
        up = next((s[0] + ' ' + s[2] for path in r.get('paths', {}).values() for s in path
                   if elfb(int(s[0], 16), 5) and elfb(int(s[0], 16), 5) != staged(int(s[0], 16), 5)), None)
        if up:
            cls, why = 'upstream-cut', up
        elif sink_hooked(r['sink']):
            cls = 'owner-named' if ret in named else 'owner-unnamed'
            why = f'return {ret:08X}' if ret else ''
        else:
            cls = 'stock'
    path = next(iter(r.get('paths', {}).values()), [])
    out.append({'class': cls, 'site': r['site'], 'return': f'{ret:08X}' if ret else '', 'sink': r['sink'],
                'sink_name': r.get('sink_name', ''), 'function': r['function'],
                'function_name': r.get('function_name', ''), 'site_kind': r.get('site_kind', ''),
                'stage': next((s[1] + ' ' + s[2] for s in path[1:2]), ''), 'depth': len(path), 'why': why,
                'path': ' > '.join(s[1] for s in path)})

order = {'owner-unnamed': 0, 'stock': 1, 'upstream-cut': 2, 'owner-named': 3, 'site-patched': 4}
out.sort(key=lambda o: (order[o['class']], o['stage'], o['depth'], o['site']))
with open(OUT / f'row{TAG}-join.tsv', 'w', newline='', encoding='utf-8') as f:
    w = csv.DictWriter(f, fieldnames=list(out[0]), delimiter='\t')
    w.writeheader(); w.writerows(out)
lines = ['rows %d %s' % (len(out), dict(collections.Counter(o['class'] for o in out)))]
for cls in ('owner-unnamed', 'stock'):
    by = collections.Counter((o['stage'], o['sink'] + ' ' + o['sink_name']) for o in out if o['class'] == cls)
    lines.append(f'== {cls} by (stage, sink)')
    lines += [f'{n:4d}  {st:60s} {sk}' for (st, sk), n in by.most_common(60)]
(OUT / 'summary.txt').write_text('\n'.join(lines), encoding='utf-8')
try:
    print('\n'.join(lines))
except OSError:  # stdout closed early (e.g. piped into head); the TSV and summary are already written
    pass
