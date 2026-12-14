"""Join an AnyKyty call-site trace (<run>.calls.sites) with SkylineVice's static maps.

Output TSV per live import call site in the title executable:
  calls  import  nid  call_site_elf  function_entry  function_name  module  patched_today  r54_uncovered_callers
Usage: py -3.12 -I live_agc_sites.py <sites file> <out tsv>
"""
import bisect, collections, csv, sys
from pathlib import Path

REPO = Path('D:/SkylineVice')
PE_RVA_TO_ELF = 0x10000


def load_funcs():
    starts, rows = [], []
    for line in open(REPO / 'target/rmap/modules/dump/funcs.tsv', encoding='utf-8', errors='replace'):
        p = line.rstrip('\r\n').split('\t')
        if len(p) < 5:
            continue
        s, e = int(p[0], 16), int(p[1], 16)
        starts.append(s)
        rows.append((s, e, p[4]))
    return starts, rows


def load_names():
    names = {}
    for r in csv.DictReader(open(REPO / '_decomp-text/ps5-retail/names.tsv', encoding='utf-8'), delimiter='\t'):
        if r.get('kind') == 'function':
            names[int(r['va'], 16)] = r['name']
    return names


def load_modules():
    out = []
    for r in csv.DictReader(open(REPO / 'target/rmap/modules/ranges.tsv', encoding='utf-8'), delimiter='\t'):
        out.append((int(r['start'], 16), int(r['end'], 16), r['module']))
    out.sort()
    return out


def main(sites_path, out_path):
    agc = {}
    for r in csv.DictReader(open(REPO / 'target/rdecomp/agc-callsites.tsv', encoding='utf-8'), delimiter='\t'):
        agc[int(r['site'], 16)] = r
    uncovered = collections.defaultdict(list)
    for r in csv.DictReader(open(REPO / 'docs/engine/boundary-coverage/r54wide-sites.tsv', encoding='utf-8'), delimiter='\t'):
        if r.get('census') == 'UNCOVERED':
            uncovered[int(r['callee'], 16)].append(r['site'])
    starts, frows = load_funcs()
    names = load_names()
    mods = load_modules()
    mstarts = [m[0] for m in mods]
    rows = []
    for line in open(sites_path, encoding='utf-8', errors='replace'):
        p = line.split()
        if len(p) < 6 or p[3] != 'app.exe':
            continue
        calls, lib, nid, ret = int(p[0]), p[1], p[2], int(p[4], 16) - PE_RVA_TO_ELF
        hit = next((s for s in (ret - 5, ret - 6, ret - 2, ret - 3) if s in agc), None)
        site = hit if hit is not None else ret - 5
        name = agc[hit]['import'] if hit is not None else nid
        i = bisect.bisect_right(starts, site) - 1
        fs, fe, fname = frows[i] if i >= 0 and frows[i][0] <= site < frows[i][1] else (0, 0, '?')
        fname = names.get(fs, fname)
        j = bisect.bisect_right(mstarts, site) - 1
        module = mods[j][2] if j >= 0 and mods[j][0] <= site < mods[j][1] else '?'
        patched = agc[hit].get('patched_today', '') if hit is not None else 'not-in-static-map'
        unc = ','.join(uncovered.get(fs, [])[:4])
        rows.append((calls, name, nid, f'{site:08X}', f'{fs:08X}', fname, module, patched, unc))
    rows.sort(key=lambda r: -r[0])
    with open(out_path, 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(['calls', 'import', 'nid', 'call_site_elf', 'function_entry', 'function_name', 'module', 'patched_today', 'r54_uncovered_callers'])
        w.writerows(rows)
    static_sites = len(agc)
    live = [r for r in rows if r[7] != 'not-in-static-map']
    print(f'live import sites {len(rows)}; in static AGC map {len(live)} of {static_sites}; '
          f'not in static map {len(rows) - len(live)}; live functions {len({r[4] for r in rows})}; '
          f'live sites in functions with uncovered r54 callers {sum(1 for r in rows if r[8])}')
    print('by module:', collections.Counter(r[6] for r in rows).most_common(12))

    graph = collections.defaultdict(set)
    for line in open(REPO / 'target/rmap/modules/dump/calls.tsv', encoding='utf-8', errors='replace'):
        p = line.rstrip('\r\n').split('\t')
        if len(p) >= 2:
            graph[int(p[0], 16)].add(int(p[1], 16))
    live_calls = collections.Counter()
    for r in rows:
        live_calls[int(r[4], 16)] += r[0]
    entries = []
    for entry, callers in uncovered.items():
        seen, frontier, depth = {entry}, [entry], 0
        while frontier and depth < 10:
            nxt = []
            for f in frontier:
                for c in graph.get(f, ()):
                    if c not in seen:
                        seen.add(c)
                        nxt.append(c)
            frontier, depth = nxt, depth + 1
        reached = [f for f in seen if f in live_calls]
        if reached:
            entries.append((sum(live_calls[f] for f in reached), entry, names.get(entry, ''), len(callers), len(reached)))
    entries.sort(reverse=True)
    with open(str(out_path).replace('.tsv', '-entries.tsv'), 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(['live_import_calls_below', 'uncovered_entry', 'name', 'uncovered_sites', 'live_functions_below'])
        for e in entries:
            w.writerow([e[0], f'{e[1]:08X}', e[2], e[3], e[4]])
    print(f'uncovered entries {len(uncovered)}; reaching a live console call within 10 calls: {len(entries)} '
          f'covering {sum(e[3] for e in entries)} of {sum(len(v) for v in uncovered.values())} uncovered sites')


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
