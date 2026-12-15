"""Verify the new stock export against every changed IDA annotation before publishing it."""
import csv
import json
from pathlib import Path
import shutil
import subprocess

from publish_canonical import ROOT, D, DB, sha

FIELDS = {
    'repeat': 'func_rpt', 'regular':'func', 'line_repeat':'line_rpt', 'line_regular':'line',
}
FILES = {'names.tsv', 'comments.tsv', 'prototypes.tsv', 'types.h', 'export.done'}

def esc(s):
    return s.replace('\\','\\\\').replace('\t','\\t').replace('\r','').replace('\n','\\n')


def main():
    pin = json.loads((D/'pins.json').read_text(encoding='utf-8'))['post_verify']
    assert sha(DB) == pin
    before = json.loads((D/'trial-before.json').read_text(encoding='utf-8'))
    after = json.loads((D/'apply-result.json').read_text(encoding='utf-8'))
    expect_names = {a['va']:a['name'] for b,a in zip(before,after) if b['name'] != a['name']}
    expect_comments = {}
    for b,a in zip(before,after):
        for field, export_kind in FIELDS.items():
            if a['kind'] == 'item' and field in ('repeat','regular'):
                continue
            if b[field] != a[field]:
                k = (f"{a['head']:08X}",export_kind)
                expect_comments[k] = esc(a[field])
    staged = D/'export-staged'
    assert {p.name for p in staged.iterdir()} == FILES
    assert (staged/'export.done').read_text() == 'ok'
    with (staged/'names.tsv').open(encoding='utf-8') as f:
        names = {r['va']:r['name'] for r in csv.DictReader(f, delimiter='\t', quoting=csv.QUOTE_NONE)}
    assert all(names.get(k) == v for k,v in expect_names.items()), [(k,names.get(k),v) for k,v in expect_names.items() if names.get(k) != v]
    with (staged/'comments.tsv').open(encoding='utf-8') as f:
        comments = {(r['va'],r['kind']):r['text'] for r in csv.DictReader(f, delimiter='\t', quoting=csv.QUOTE_NONE) if (r['va'],r['kind']) in expect_comments}
    assert comments == expect_comments, list(expect_comments.keys()-comments.keys())
    audit = json.loads((D/'prototype-audit.json').read_text(encoding='utf-8'))
    with (staged/'prototypes.tsv').open(encoding='utf-8') as f:
        protos = {r['va']:r['type'] for r in csv.DictReader(f, delimiter='\t', quoting=csv.QUOTE_NONE)}
    assert protos == {va:esc(t) for va,t,_ in audit['entries'] if t}, 'prototype audit/export differ'
    report = dict(renames_verified=len(expect_names),comments_verified=len(expect_comments),prototypes=len(protos),pin=pin)
    (D/'export-check.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    rel = '_decomp-text/ps5-retail'
    stale = subprocess.check_output(['git','status','--porcelain','--',rel],cwd=ROOT,text=True)
    if stale.strip():
        # This integrated batch follows the verified world72z export in the same commit.
        prior = ROOT/'target/ida-r54carry'
        assert json.loads((prior/'export-check.json').read_text())['pin'] == json.loads((D/'pins.json').read_text())['pre']
        assert all(line in (' M '+rel+'/comments.tsv',' M '+rel+'/names.tsv') for line in stale.splitlines()), stale
        assert all(sha(ROOT/rel/p) == sha(prior/'export-staged'/p) for p in FILES)
    for p in sorted(FILES):
        dest = ROOT/rel/p
        shutil.copyfile(staged/p,dest)
        assert sha(dest) == sha(staged/p)
    print(json.dumps(report,indent=2))

if __name__ == '__main__':
    main()

