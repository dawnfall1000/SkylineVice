#!/usr/bin/env python3
"""Count distinct declared source-module edges for H4 against the Wave 0 DAG.

Usage: python tools/restructure/audit_hub_frame.py --census PATH [--base a856ee4]
Requires tree-sitter and tree-sitter-rust. Module and Rust path resolution follows
arch-rust's census.py: explicit imports, qualified paths, and macro token paths
(with comments and strings omitted); not inferred receiver or glob resolution.
"""

import argparse
import csv
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
# The module walk, scope table and owner declarations are shared with the crates/ layout audit.
from audit_w1_frame import H4_OWNERS, SCOPE, package, scan  # noqa: E402

SRC = 'tools/title-startup/arena-host/src'


def owners(census):
    with (census / 'arch-renames.tsv').open(encoding='utf-8', newline='') as handle:
        return {
            row['old_path'].removeprefix(SRC + '/'): (
                row['new_path'].split('/crates/')[1].split('/')[0]
                if '/crates/' in row['new_path'] else 'arena'
            )
            for row in csv.DictReader(handle, delimiter='\t')
            if row['old_path'].startswith(SRC + '/')
        }


def run(data, mapping, policy, *, after):
    mods, edges, exports = scan(data)
    mapping = mapping | H4_OWNERS if after else mapping

    def owner(module):
        if after and module == 'crate::startup_ui_menu_graphics':
            return 'ui'
        file = mods[module][0]
        if file not in mapping:
            # a856ee4 declares files added after the pre-integration census.
            if file.startswith('startup_row180_'):
                return 'sched'
            if file == 'startup_effect_registry.rs':
                return 'effects'
        return mapping[file]

    forbidden = set()
    for (a, b), kinds in edges.items():
        if not kinds - {'mod', 'mod-path'}:
            continue
        src, dst = owner(a), owner(b)
        if dst in SCOPE.get(src, ()) and package(dst) not in policy[package(src)]:
            forbidden.add((src, dst, a, b))
    return forbidden, exports


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--census', required=True, type=Path)
    ap.add_argument('--base', default='a856ee4')
    args = ap.parse_args()
    root = Path(__file__).resolve().parents[2]
    archive = subprocess.check_output(['git', 'archive', args.base, SRC], cwd=root)
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        old = {m.name.removeprefix(SRC + '/'): tar.extractfile(m).read()
               for m in tar if m.isfile() and m.name.endswith('.rs')}
    new = {p.relative_to(root / SRC).as_posix():p.read_bytes()
           for p in (root / SRC).rglob('*.rs')}
    mapping = owners(args.census)
    policy = json.loads((args.census / 'arch-policy.json').read_text(encoding='utf-8'))
    before, before_exports = run(old, mapping, policy, after=False)
    after, after_exports = run(new, mapping, policy, after=True)
    print('source\ttarget\tbefore\tafter')
    for a, destinations in SCOPE.items():
        for b in sorted(destinations):
            print(a, b, sum(row[:2] == (a,b) for row in before),
                  sum(row[:2] == (a,b) for row in after), sep='\t')
    print(f'Total H4 forbidden edges: {len(before)} -> {len(after)}')
    for name, rows in [('Removed', before - after), ('Added', after - before), ('Remaining', after)]:
        print(name + ':')
        for pair in sorted(rows):
            print('\t'.join(pair))
    print(f'Source ABI declarations: {len(before_exports)} -> {len(after_exports)}')
    if before_exports != after_exports:
        print('Changed ABI declarations:', before_exports ^ after_exports)
        raise SystemExit(1)


if __name__ == '__main__':
    main()
