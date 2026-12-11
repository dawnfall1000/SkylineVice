"""Bounded local artifact metadata inventory; never executes inspected tools."""
import collections
import hashlib
import json
import os
from pathlib import Path
from typing import Any
import subprocess

OUT = Path(__file__).resolve().parent
ROOT = Path('D:/SkylineVice')
ROOTS = ['_SDK', '_ref/KytyPS5', '_ref/kyty', '_ref/kytyVI',
         '_ref/GTAVI-Recomp', '_ref/Darner', 'external/AnyPS5']
EXTS = {'.exe', '.dll', '.lib', '.a', '.so', '.sprx', '.prx', '.pdb',
        '.zip', '.7z', '.msi', '.cab', '.nupkg', '.tar', '.gz', '.zst',
        '.jar', '.vsix', '.appx', '.sys'}
TOKENS = ('shader', 'compiler', 'disasm', 'agc', 'gnm', 'dxil', 'xbsc',
          'newbe', 'prospero', 'orbis', 'sce', 'sp3')
SKIP = {'.git', 'node_modules'}
LIMIT = 200000

def sha(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()

def main():
    roots = []
    artifacts = []
    for rel in ROOTS:
        root = ROOT / rel
        row: dict[str, Any] = dict(root=root.as_posix(), exists=root.exists(), files_checked=0,
                   extension_counts={}, pruned=[], errors=[], limit=LIMIT, complete=True)
        counts = collections.Counter()
        for base, ds, fs in os.walk(root, followlinks=False, onerror=lambda e: row['errors'].append(str(e))):
            kept = []
            for d in ds:
                p = Path(base) / d
                if d in SKIP or p.is_symlink() or os.path.isjunction(p):
                    row['pruned'].append(p.as_posix())
                else:
                    kept.append(d)
            ds[:] = sorted(kept)
            for f in sorted(fs):
                row['files_checked'] += 1
                if row['files_checked'] > LIMIT:
                    row['complete'] = False
                    break
                p = Path(base) / f
                ext = p.suffix.lower()
                counts[ext] += 1
                if ext in EXTS:
                    try:
                        artifacts.append(dict(root=rel, path=p.as_posix(), bytes=p.stat().st_size,
                            selected_name=any(t in f.lower() for t in TOKENS)))
                    except OSError as e:
                        row['errors'].append(str(e))
            if not row['complete']:
                break
        row['extension_counts'] = dict(sorted(counts.items()))
        row['complete'] = row['complete'] and not row['errors']
        roots.append(row)
    blobs = {}
    for name in ['README.md', 'provenance.json', 'primary-xml-audit.json']:
        ref = '7e9e7b931de5099160537e1f0b61fc58fedc67d0:crates/sv-shader/evidence/ps27-derivative/' + name
        data = subprocess.check_output(['git', 'show', ref], cwd=OUT)
        blobs[ref] = dict(sha256=hashlib.sha256(data).hexdigest(), bytes=len(data))
    result = dict(schema_version=1, inventory_scope='Filename/extension and filesystem metadata, not content completeness; no archive expansion.',
                  excluded_directory_names=sorted(SKIP), artifact_extensions=sorted(EXTS),
                  selected_name_tokens=list(TOKENS), filename_matching='lowercase basename substring',
                  baseline_dependency='Git object7e9e7b93 must remain reachable/available; it is not an ancestor of this worktree HEAD. Preserve the parent branch or import its evidence commits.',
                  follow_reparse_points=False,
                  roots=roots, artifacts=artifacts, baseline_blobs=blobs)
    (OUT / 'inventory.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8', newline='\n')
    print(json.dumps(dict(roots=[{k: r[k] for k in ['root','files_checked','complete','errors']} for r in roots],
                         artifacts=len(artifacts), selected=sum(bool(a['selected_name']) for a in artifacts)), indent=2))

if __name__ == '__main__':
    main()
