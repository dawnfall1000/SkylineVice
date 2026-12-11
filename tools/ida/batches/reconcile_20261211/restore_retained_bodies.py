"""Retain authentic old Hex-Rays bodies after fresh timeouts; metadata tokens only.
This explicit step follows refresh_pseudoc.py for this already-published batch.
"""
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import zipfile

ROOT=Path(__file__).resolve().parents[4]
DOC=ROOT/'docs/engine/metadata-reconciliation-2026-12-11'
D=ROOT/'target/metadata-reconciliation-t_772cce38'
lexer=re.compile(r'//[^\n]*|/\*[\s\S]*?\*/|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|[A-Za-z_][A-Za-z0-9_]*')
old=json.loads((DOC/'trial-before.json').read_text())
new=json.loads((DOC/'apply-result.json').read_text())
rebind={a['name']:b['name'] for a,b in zip(old,new) if a['name'] and a['name']!=b['name']}
rebind['sub_6389180']='j_DestroyAlternateProxyBody'
receipts=json.loads((DOC/'retained-pseudoc-bodies.json').read_text())
with zipfile.ZipFile(D/'pseudoc-original.zip') as archive:
    for r in receipts:
        va=r['va']
        raw=archive.read(va[:2]+'/'+va+'.c')
        assert hashlib.sha256(raw).hexdigest()==r['original_file_sha256']
        lines=raw.decode('utf-8').splitlines(keepends=True)
        index=0
        while index<len(lines) and (lines[index].startswith('//') or not lines[index].strip()):index+=1
        body=''.join(lines[index:])
        assert hashlib.sha256(body.encode()).hexdigest()==r['original_body_sha256']
        counts=Counter()
        def replace(match):
            token=match.group(0)
            if token in rebind:counts[token]+=1;return rebind[token]
            return token
        body=lexer.sub(replace,body)
        assert dict(counts)==r['identifier_replacements']
        assert hashlib.sha256(body.encode()).hexdigest()==r['rebound_body_sha256']
        path=ROOT/'target/pseudoc'/va[:2]/(va+'.c')
        header=path.read_text().split('// retained body:',1)[0]
        assert '// decompile failed:' in header
        text=header+'// retained body: authentic pre-batch Hex-Rays body; identifier-only rebinding against verified IDA name changes. NOT a fresh decompilation.\n'+body
        assert hashlib.sha256(text.encode()).hexdigest()==r['new_file_sha256']
        path.write_text(text,encoding='utf-8',newline='\n')
        assert hashlib.sha256(path.read_bytes()).hexdigest()==r['new_file_sha256']
        print(va,dict(counts),'authentic retained body verified')
