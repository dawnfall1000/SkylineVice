"""Print the shortest root->function chains recorded by p3_closure.py (closure.tsv + sites.tsv).

py -3 tools/census/p3_paths.py <closure-dir> <function-hex> [...]   or   --sinks N   (first N sink functions)
"""
import csv
import re
import sys
from pathlib import Path

d = Path(sys.argv[1])
cl = {r['function']: r for r in csv.DictReader(open(d / 'closure.tsv', encoding='utf8'), delimiter='\t')}
site_fn = {r['site']: r['function'] for r in csv.DictReader(open(d / 'sites.tsv', encoding='utf8'), delimiter='\t')}


def chain(f):
    out = []
    while True:
        r = cl[f]
        out.append((f, r['name'][:36], r['via'][:90]))
        v = r['via']
        if v == 'root':
            return out
        if v.startswith('indirect'):
            f = site_fn[v.split()[1]]
        else:
            f = re.search(r'([0-9A-F]{8})$', v).group(1)


args = sys.argv[2:]
if args and args[0] == '--sinks':
    sinks = sorted((r for r in cl.values() if r['sink']), key=lambda r: int(r['hops']))
    args = [r['function'] for r in sinks[:int(args[1])]]
for a in args:
    print('PATH', a, cl[a]['name'], cl[a]['sink'])
    for x in chain(a):
        print('   ', *x)
