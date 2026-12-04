import csv, collections, json, re, os, glob
C = collections.Counter
D = r"D:/SkylineVice/target/wk-r37-d1/"
M = r"D:/SkylineVice/target/census/r24-gates-master.tsv"
rows = list(csv.DictReader(open(M, encoding='utf-8'), delimiter='\t'))
op = [r for r in rows if r['pkg'] == 'g3' and r['fix_status'].strip() not in ('closed', 'witness')]
R = json.load(open(D + 'rows.json'))
for r, x in zip(op, R):
    assert r['site_elf'] == x['site_elf']
    x['r'] = r
