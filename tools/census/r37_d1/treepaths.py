import csv, re, sys, json
full = {}
for t in csv.DictReader(open(r'D:/SkylineVice/target/census/menu-path-tree.tsv', encoding='utf-8-sig'), delimiter='\t'):
    m = re.search(r'row180:064E8D00=([0-9A-F;]+)', t.get('static_root_paths') or '')
    full.setdefault(t['producer_va'].upper().zfill(8), []).append((t['root'], t['path'][:200], m.group(1) if m else None))
json.dump(full, open(r'D:/SkylineVice/target/wk-r37-d1/treepaths.json', 'w'))
for s in sys.argv[1:]:
    for root, p, r180 in full.get(s, []):
        print(s, root, '| row180:', r180, '|', p)
