"""Summarize an elfmap resolved table by where each entry came from (patch sites, repo census, names).

usage: py -3.12 -I tools/port/report.py <carrier.json> <resolved.tsv> [--expect identity|AT:PAD:TEXTEND]
                                       [--out <dir>]
Without --expect (a real update) it reports status counts; with --expect it also checks every ok VA.
Writes <out>/unresolved-hooks.tsv: every patch-site/census entry that is not `ok` (what must be fixed
by hand or re-derived before the hooks can bind on the target build).
"""
import argparse
import json
import sys
from collections import Counter
from pathlib import Path


def cls(e):
    s = e.get('src', [])
    if any(x.startswith('site:') for x in s):
        return 'patch-site'
    if any(x.startswith('census:') for x in s):
        return 'census'
    if e.get('aux'):
        return 'aux'
    return 'names'


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('carrier', type=Path)
    ap.add_argument('resolved', type=Path)
    ap.add_argument('--expect')
    ap.add_argument('--out', type=Path)
    a = ap.parse_args()
    car = json.loads(a.carrier.read_text(encoding='utf-8'))
    ents = {e['name']: e for e in car['entries']}
    lines = a.resolved.read_text(encoding='utf-8').splitlines()
    print(lines[0])
    rows = [ln.split('\t') for ln in lines[2:]]
    shift = None
    if a.expect and a.expect != 'identity':
        shift = [int(x, 16) for x in a.expect.split(':')]

    def expect(k):
        return k + shift[1] if shift and shift[0] <= k < shift[2] else k

    st, wrong, bad = Counter(), Counter(), []
    for r in rows:
        e = ents[r[0]]
        c = cls(e)
        st[(c, r[1], r[6])] += 1
        if a.expect and r[6] == 'ok' and int(r[3], 16) != expect(int(r[2], 16)):
            wrong[c] += 1
        if c in ('patch-site', 'census') and r[6] != 'ok':
            bad.append((c, e.get('src', []), r))
    for c in ('patch-site', 'census', 'names', 'aux'):
        tot = sum(v for k, v in st.items() if k[0] == c)
        ok = sum(v for k, v in st.items() if k[0] == c and k[2] == 'ok')
        detail = {f'{k[1]}:{k[2]}': v for k, v in sorted(st.items()) if k[0] == c and k[2] != 'ok'}
        print(f'{c:10} {ok}/{tot} ok ({100.0 * ok / max(tot, 1):.2f}%)  not-ok {detail}' + (f'  WRONG-VA {wrong[c]}' if a.expect else ''))
    conf = Counter(r[8] for r in rows if r[6] == 'ok' and cls(ents[r[0]]) in ('patch-site', 'census'))
    low = sum(v for k, v in conf.items() if float(k) < 0.95)
    print(f'hook entries ok with confidence < 0.95: {low}')
    if a.out:
        a.out.mkdir(parents=True, exist_ok=True)
        with (a.out / 'unresolved-hooks.tsv').open('w', encoding='utf-8', newline='\n') as f:
            print('class\tname\tkind\tkey\tstatus\tevidence\tsources', file=f)
            for c, src, r in bad:
                print(f'{c}\t{r[0]}\t{r[1]}\t{r[2]}\t{r[6]}\t{r[9]}\t{",".join(src)}', file=f)
        print(f'unresolved hook entries: {len(bad)} -> {a.out / "unresolved-hooks.tsv"}')
    return 1 if sum(wrong.values()) else 0


if __name__ == '__main__':
    sys.exit(main())
