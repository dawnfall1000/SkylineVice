"""GPU-free readback of the published batch; does not open or modify IDA databases."""
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import subprocess

ROOT=Path(__file__).resolve().parents[4]
DOC=ROOT/'docs/engine/metadata-reconciliation-2026-12-11'

def sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def table(path):
    with path.open(encoding='utf-8',newline='') as f:return list(csv.DictReader(f,delimiter='\t'))

def main():
    summary=json.loads((DOC/'summary.json').read_text())
    pin=summary['pins']['post_verify']
    assert sha(ROOT/'_decomp/ps5-retail/retail.i64')==pin
    assert sha(Path(summary['pins']['backup']))==summary['pins']['pre']
    for i in range(8):assert sha(ROOT/f'target/rdecomp/db/{i}/retail-ro.i64')==pin
    sources=json.loads((DOC/'sources.json').read_text())
    for s in sources.values():
        path=ROOT/s['snapshot']
        assert sha(path)==s['sha256']
        assert path.read_bytes()==subprocess.check_output(['git','cat-file','blob',s['blob']],cwd=ROOT)
    matrix=table(DOC/'reconciliation-matrix.tsv')
    assert len(matrix)==summary['proposal_rows']
    assert dict(Counter(r['status'] for r in matrix))==summary['proposal_dispositions']
    states={r['va']:r for r in json.loads((DOC/'apply-result.json').read_text())}
    before={r['va']:r for r in json.loads((DOC/'trial-before.json').read_text())}
    for va,r in states.items():
        for field in ('repeat','regular','line_repeat','line_regular'):assert r[field].startswith(before[va][field])
    for r in matrix:
        if r['status'].startswith('applied-'):
            state=states[r['va']]
            text='\n'.join(state[k] for k in ('repeat','regular','line_repeat','line_regular'))
            assert r['name']==state['name'] or r['name'] in text
            assert r['comment'] in text
    verified=table(DOC/'verify.tsv')
    assert len(verified)==len(states)==summary['canonical_requested_records']
    assert all(r['exact_name_and_comments']=='PASS' for r in verified)
    files=table(DOC/'pseudoc-verification.tsv')
    for r in files:
        p=ROOT/'target/pseudoc'/r['va'][:2]/(r['va']+'.c')
        assert sha(p)==r['sha256'] and p.stat().st_size==int(r['bytes'])
    assert len(files)==summary['pseudoc_files']
    result=dict(source_snapshots=len(sources),proposal_rows=len(matrix),canonical_requested_records=len(states),pseudoc_files=len(files),pool_hashes=8,backup_hash='PASS',prior_comment_prefixes='PASS',matrix_to_direct_ida_outcome='PASS',source_git_blobs='PASS',pseudoc_hashes='PASS')
    print(json.dumps(result,indent=2))

if __name__=='__main__':main()
