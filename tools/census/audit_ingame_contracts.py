"""Verify pinned map evidence and an optional real prepared-save receipt.

GPU-free evidence audit, not a title test, runtime coverage census, or gameplay proof.
Usage: py -3.12 -B tools/census/audit_ingame_contracts.py [--session PATH]
       [--evidence-root D:/SkylineVice/target]
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def audit(repo: Path, manifest: dict, session: Path | None, evidence: Path | None) -> dict:
    checks = []
    seen = set()
    for source in manifest['sources']:
        ident = source['id']
        if ident in seen:
            raise ValueError(f'duplicate source ID: {ident}')
        seen.add(ident)
        revision = manifest['revisions'][source['revision']]
        if len(revision) != 40 or any(c not in '0123456789abcdef' for c in revision):
            raise ValueError(f'not a pinned full revision: {revision}')
        result = subprocess.run(
            ['git', '-C', str(repo), 'show', f"{revision}:{source['path']}"],
            capture_output=True, check=False,
        )
        data = result.stdout
        text = data.decode('utf-8', errors='replace')
        missing = [token for token in source['anchors'] if token not in text]
        checks.append({
            'id': ident, 'revision': revision, 'path': source['path'],
            'ok': result.returncode == 0 and not missing,
            'missing_anchors': missing,
            'source_sha256': hashlib.sha256(data).hexdigest() if result.returncode == 0 else None,
            'error': result.stderr.decode('utf-8', errors='replace').strip() if result.returncode else None,
        })
    saved = None
    if session is not None:
        receipt = json.loads((session / 'save-launch.json').read_text(encoding='utf-8'))
        scene = manifest['scene']
        source = Path(receipt['source'])
        root = session / '_SaveData' / 'PPSA38500'
        slot = scene['slot']
        copy = root / ('SAVEDATA' + slot) / slot
        dirs = sorted(p.name for p in root.glob('SAVEDATASARC*') if p.is_dir())
        hashes = {'source': digest(source), 'copy': digest(copy)}
        expected_top = {'SAVEDATA' + slot, 'SAVEDATAPlayer', 'SAVEDATASettingsProfileSettings'}
        top = sorted(p.name for p in root.iterdir())
        no_memory = not (root / 'sce_sdmemory').exists()
        identity_ok = receipt['user'] == 1000 and Path(receipt['run_dir']).resolve() == session.resolve()
        profiles = []
        for profile in ('Player', 'SettingsProfileSettings'):
            suffix = Path('_SaveData') / 'PPSA38500' / ('SAVEDATA' + profile) / profile
            original = Path(receipt['source_run_dir']) / suffix
            prepared = session / suffix
            a, b = digest(original), digest(prepared)
            profiles.append({'profile': profile, 'source_sha256': a, 'copy_sha256': b, 'ok': a == b})
        metadata = []
        for directory in sorted(expected_top):
            meta = root / directory / 'sce_sys'
            names = sorted(p.name for p in meta.iterdir() if p.is_file())
            hashes_meta = {name: digest(meta / name) for name in names}
            metadata.append({'directory': directory, 'hashes': hashes_meta,
                             'required_present': all(name in names for name in ('param.bin', 'blocks.bin'))})
        saved = {
            'state': receipt['state'], 'slot': receipt['selected_slot'],
            'bytes': copy.stat().st_size, 'hashes': hashes,
            'story_directories': dirs, 'profiles': profiles,
            'top_level_entries': top, 'no_autosave_memory': no_memory,
            'receipt_identity_matches': identity_ok, 'metadata': metadata,
            'ok': receipt['state'] == 'prepared' and receipt['selected_slot'] == slot
                  and receipt['container_sha256'] == scene['sha256']
                  and receipt['container_bytes'] == scene['container_bytes']
                  and source.stat().st_size == scene['container_bytes']
                  and copy.stat().st_size == scene['container_bytes']
                  and all(h == scene['sha256'] for h in hashes.values())
                  and dirs == ['SAVEDATA' + slot]
                  and all(p['ok'] for p in profiles)
                  and set(top) == expected_top and no_memory and identity_ok
                  and all(m['required_present'] for m in metadata),
            'title_loaded': 'not checked', 'gameplay_observed': 'not checked',
        }
    pseudoc = None
    if evidence is not None:
        file = evidence / 'pseudoc' / '06' / '06590450.c'
        data = file.read_bytes()
        text = data.decode('utf-8', errors='replace')
        anchors = ['g_retailGameState = 9', 'sub_6573070(2)', 'sub_44A4F70(1, v18)', 'g_retailGameState = 0']
        missing = [a for a in anchors if a not in text]
        pseudoc = {'file': 'pseudoc/06/06590450.c', 'sha256': hashlib.sha256(data).hexdigest(),
                   'ok': not missing and hashlib.sha256(data).hexdigest() == manifest['load_pseudoc_sha256'],
                   'missing_anchors': missing,
                   'scope': 'existing canonical export; not a new binary disassembly'}
    passed = all(c['ok'] for c in checks) and (saved is None or saved['ok']) and (pseudoc is None or pseudoc['ok'])
    return {'schema': 1, 'task': manifest['task'], 'scope': 'static anchors and optional save-copy identity only',
            'ok': passed, 'source_count': len(checks), 'sources': checks,
            'prepared_save': saved, 'load_pseudoc': pseudoc,
            'runtime_acceptance': 'pending; no title boot, rendered-world or Vulkan-validation claim'}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument('--session', type=Path)
    parser.add_argument('--evidence-root', type=Path)
    args = parser.parse_args()
    try:
        manifest = json.loads((args.repo / 'docs/engine/gameplay-producer-contracts/manifest.json').read_text(encoding='utf-8'))
        result = audit(args.repo, manifest, args.session, args.evidence_root)
    except (OSError, ValueError, KeyError) as error:
        print(json.dumps({'ok': False, 'error': str(error)}, indent=2))
        return 1
    print(json.dumps(result, indent=2))
    return 0 if result['ok'] else 1


if __name__ == '__main__':
    sys.exit(main())
