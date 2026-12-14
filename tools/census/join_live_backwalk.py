"""Join the live backwalk chunk outputs into one producer table.

Inputs: target/rdecomp/out/live/<chunk>.tsv (schema in target/rdecomp/live/BRIEF.md).
Outputs (in the given directory): live-backwalk.tsv (all rows + source chunk),
producers.tsv (one row per engine producer: targets, plans, coverage), names.tsv (merged by VA).
Usage: py -3.12 -I join_live_backwalk.py <out dir>
"""
import collections, csv, glob, os, re, sys

SRC = 'D:/SkylineVice/target/rdecomp/out/live'
COLS = ['func', 'name', 'module', 'operation', 'console_calls', 'live_chain', 'engine_producer', 'producer_name',
        'engine_inputs', 'outputs_consumer', 'coverage_today', 'native_plan', 'confidence', 'evidence']


def plan_kind(text):
    t = text.strip().lower()
    for k in ('native', 'extend', 'stock-cpu', 'open'):
        if t.startswith(k):
            return k
    return 'other'


def main(out):
    os.makedirs(out, exist_ok=True)
    rows = []
    for path in sorted(glob.glob(f'{SRC}/*.tsv')):
        chunk = os.path.basename(path)[:-4]
        if chunk.endswith('-names'):
            continue
        with open(path, encoding='utf-8', errors='replace') as f:
            for r in csv.reader(f, delimiter='\t'):
                if not r or r[0] == 'func':
                    continue
                r = (r + [''] * len(COLS))[:len(COLS)]
                rows.append([chunk] + r)
    with open(f'{out}/live-backwalk.tsv', 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(['chunk'] + COLS)
        w.writerows(rows)
    prod = collections.OrderedDict()
    for r in rows:
        d = dict(zip(['chunk'] + COLS, r))
        m = re.search(r'[0-9A-Fa-f]{8}', d['engine_producer'])
        key = m.group(0).upper() if m else d['engine_producer'][:40] or '?'
        p = prod.setdefault(key, {'name': d['producer_name'], 'targets': [], 'plans': collections.Counter(), 'coverage': set(), 'chunks': set()})
        p['targets'].append(d['func'])
        p['plans'][plan_kind(d['native_plan'])] += 1
        p['coverage'].add(d['coverage_today'][:80])
        p['chunks'].add(d['chunk'])
        if not p['name']:
            p['name'] = d['producer_name']
    with open(f'{out}/producers.tsv', 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(['producer', 'name', 'targets', 'plans', 'chunks', 'coverage_samples', 'target_funcs'])
        for k, p in sorted(prod.items(), key=lambda kv: -len(kv[1]['targets'])):
            w.writerow([k, p['name'], len(p['targets']), ' '.join(f'{a}:{b}' for a, b in p['plans'].most_common()),
                        ','.join(sorted(p['chunks'])), ' | '.join(sorted(p['coverage']))[:300], ','.join(p['targets'])])
    names = {}
    for path in sorted(glob.glob(f'{SRC}/*-names.tsv')):
        with open(path, encoding='utf-8', errors='replace') as f:
            for r in csv.reader(f, delimiter='\t'):
                if len(r) < 2 or r[0] == 'va':
                    continue
                va = r[0].upper().replace('0X', '').zfill(8)
                if va in names and names[va][0] != r[1]:
                    names[va][2] = (names[va][2] + f' | alt name {r[1]} ({os.path.basename(path)})')[:1000]
                elif va not in names:
                    names[va] = [r[1], r[2] if len(r) > 2 else '', r[3] if len(r) > 3 else '']
    with open(f'{out}/names.tsv', 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(['va', 'name', 'kind', 'comment'])
        for va in sorted(names):
            w.writerow([va] + names[va])
    kinds = collections.Counter(plan_kind(dict(zip(['chunk'] + COLS, r))['native_plan']) for r in rows)
    print(f'{len(rows)} rows from {len({r[0] for r in rows})} chunks; {len(prod)} producers; plans {dict(kinds)}; {len(names)} names')


if __name__ == '__main__':
    main(sys.argv[1])
