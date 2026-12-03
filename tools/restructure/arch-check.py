#!/usr/bin/env python3
"""Validate the arena workspace DAG, local source seams and optional PE exports.

Python 3.11+ (use `py -3.12`). For Rust seam checks: tree-sitter==0.27.0,
tree-sitter-rust==0.24.2. For --dll: pefile==2024.8.26. Cargo runs offline.

Usage (from the repo root):
  py -3.12 -B tools/restructure/arch-check.py [--root .] [--policy P] [--dll D]

Policy JSON: {"packages": {name: [allowed path deps]}} (a flat {name: [...]}
map is accepted too). `arch-policy-w1.json` (default) covers the crates that
exist after Wave 1a; `arch-policy.json` is the full target DAG. The export
baseline `arch-exports.tsv` is refreshed with `arch_exports_refresh.py`.
`include*!(concat!(env!("OUT_DIR"), "/literal"))` resolves inside the
package's own build output and is accepted when the literal has no `..`.
"""
import argparse
import csv
import graphlib
import json
from pathlib import Path
import re
import subprocess
import sys

DEFAULT = Path(__file__).resolve().parent
REPO = DEFAULT.parents[1]
OUT_DIR_INCLUDE = re.compile(r'^\s*(?:\w+::)*(?:include|include_bytes|include_str)\s*!\s*\(\s*concat\s*!\s*\(\s*env\s*!\s*\(\s*"OUT_DIR"\s*\)\s*,\s*"(/[^"\\]+)"\s*,?\s*\)\s*,?\s*\)\s*$', re.S)


def policy_errors(policy, packages):
    errors = []
    graphlib.TopologicalSorter(policy).prepare()
    known = set(policy)
    for key, values in policy.items():
        if set(values) - known:
            errors.append(f"{key}: unknown provider(s) in policy: {sorted(set(values)-known)}")
    member_names = [p['name'] for p in packages]
    if len(set(member_names)) != len(member_names):
        errors.append('duplicate workspace package names')
    if known != set(member_names):
        errors.append(f"member mismatch: missing={sorted(known-set(member_names))}, unexpected={sorted(set(member_names)-known)}")
    by_path = {Path(p['manifest_path']).parent.resolve(): p['name'] for p in packages}
    for p in packages:
        name = p['name']
        for dep in p['dependencies']:
            if dep.get('path') is not None:
                where = Path(dep['path']).resolve()
                intended = by_path.get(where)
                if intended != dep['name'] or intended not in policy.get(name, []):
                    errors.append(f"{name} -> {dep['name']} [{dep.get('kind') or 'normal'}, {dep.get('target') or 'all'}, optional={dep.get('optional')}]: forbidden path {where}")
            elif dep['name'] in known:
                errors.append(f"{name}: {dep['name']} resolves outside its workspace path")
    return errors


def source_errors(packages):
    from tree_sitter import Language, Parser
    import tree_sitter_rust
    parse = Parser(Language(tree_sitter_rust.language()))
    errors = []
    roots = {Path(p['manifest_path']).parent.resolve() for p in packages}
    def owner(path):
        path = path.resolve()
        return next((d for d in path.parents if d in roots), None)
    for p in packages:
        package = Path(p['manifest_path']).parent.resolve()
        target_roots = {Path(t['src_path']).resolve() for t in p['targets']}
        targets = set(target_roots)
        for base in ('src', 'tests', 'examples', 'benches'):
            targets.update((package/base).rglob('*.rs'))
        for f in sorted(targets):
            if owner(f) != package:
                errors.append(f"{p['name']}: Cargo target or source escapes package: {f}")
                continue
            if not f.is_file():
                errors.append(f"{p['name']}: missing Rust source: {f}")
                continue
            tree = parse.parse(f.read_bytes())
            nodes = [(tree.root_node, f.parent)]
            while nodes:
                node, moddir = nodes.pop()
                # Explicit #[path] within an inline module uses the inline module's directory.
                if node.type == 'mod_item':
                    name = node.child_by_field_name('name')
                    body = node.child_by_field_name('body')
                    if body and name:
                        if node.parent == tree.root_node and f not in target_roots and f.name != 'mod.rs':
                            moddir = f.with_suffix('')
                        moddir = moddir/name.text.decode()
                kind = node.type
                text = node.text.decode('utf-8','replace') if kind in ('attribute_item','macro_invocation') else ''
                where = f'{f}:{node.start_point.row+1}'
                rel = None
                if kind == 'attribute_item' and re.search(r'\bpath\s*=', text):
                    hit = re.fullmatch(r'#\[\s*path\s*=\s*"([^"\\]+)"\s*\]',text)
                    if not hit:
                        errors.append(f'{where}: nonliteral/cfg_attr path needs a local explicit form')
                    else:
                        rel = (moddir/hit[1]).resolve()
                if kind == 'macro_invocation' and re.match(r'^\s*(?:\w+::)*(include|include_bytes|include_str)\s*!',text):
                    hit = re.match(r'^\s*(?:\w+::)*(include|include_bytes|include_str)\s*!\s*[({\[]\s*"([^"\\]+)"\s*[,)}\]]',text)
                    generated = OUT_DIR_INCLUDE.match(text)
                    if generated and '..' not in generated[1].split('/'):
                        pass  # package-local build-script output
                    elif not hit:
                        errors.append(f'{where}: generated or nonliteral include needs an explicit reviewed policy')
                    else:
                        rel = (f.parent/hit[2]).resolve()
                if rel is not None and owner(rel) != package:
                    errors.append(f'{where}: cross-package splice {rel}')
                nodes.extend((c, moddir) for c in node.named_children)
    return errors


def export_errors(dll, baseline):
    import pefile
    with baseline.open(encoding='utf-8', newline='') as f:
        data = {r['symbol']:r['abi'] for r in csv.DictReader(f, delimiter='\t') if r['declared']=='True'}
    errors = []
    with pefile.PE(str(dll)) as pe:
        exports = getattr(pe,'DIRECTORY_ENTRY_EXPORT',None)
        named = {e.name.decode('ascii'):e for e in exports.symbols if e.name} if exports else {}
        if set(named) != set(data):
            errors.append(f"PE missing={sorted(set(data)-set(named))}, extra={sorted(set(named)-set(data))}")
        for name in sorted(named.keys() & data.keys()):
            sym = named[name]
            section = pe.get_section_by_rva(sym.address)
            if sym.forwarder or section is None:
                errors.append(f'{name}: unexpectedly forwarded or unmapped')
            elif bool(section.Characteristics & 0x20000000) == (data[name]=='DATA'):
                errors.append(f'{name}: wrong PE section execution bit for {data[name]}')
    return errors


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--root',type=Path,default=REPO)
    ap.add_argument('--policy',type=Path,default=DEFAULT/'arch-policy-w1.json')
    ap.add_argument('--exports',type=Path,default=DEFAULT/'arch-exports.tsv')
    ap.add_argument('--dll',type=Path)
    args=ap.parse_args()
    meta=json.loads(subprocess.check_output(['cargo','metadata','--format-version','1','--no-deps','--locked','--offline','--manifest-path',str(args.root.resolve()/'Cargo.toml')], cwd=args.root, encoding='utf-8', timeout=60))
    packages=[p for p in meta['packages'] if p['id'] in set(meta['workspace_members'])]
    policy=json.loads(args.policy.read_text(encoding='utf-8'))
    policy=policy.get('packages',policy)
    errors=policy_errors(policy,packages)
    errors.extend(source_errors(packages))
    if args.dll:
        errors.extend(export_errors(args.dll,args.exports))
    if errors:
        sys.exit('\n'.join(errors))
    print(f'PASS: {len(packages)} workspace packages ({", ".join(sorted(p["name"] for p in packages))}), policy {args.policy.name}, closed source seams'+(', PE export/section parity' if args.dll else ''))


if __name__ == '__main__':
    main()
