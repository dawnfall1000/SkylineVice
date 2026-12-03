#!/usr/bin/env python3
"""Regenerate the arch-check export baseline from arena-host source declarations.

Usage (repo root): py -3.12 -B tools/restructure/arch_exports_refresh.py [--dll D] [--out P]
Rows are every `no_mangle`/`export_name` item reached from the arena-host
module tree (same tree-sitter walk as audit_w1_frame.py). With --dll the
declared symbol set must equal the DLL's named exports before the file is written.
"""
import argparse
import csv
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from audit_w1_frame import SRC, scan  # noqa: E402


def declarations(root):
    src = root / SRC
    data = {p.relative_to(src).as_posix(): p.read_bytes() for p in src.rglob('*.rs')}
    # scan() yields (symbol, abi, signature) for items in the mounted module
    # tree; locate each declaration's module/file/line for the report columns.
    mods, _edges, exports = scan(data)
    captured = []
    by_symbol = {}
    from tree_sitter import Language, Parser
    import re
    import tree_sitter_rust
    parser = Parser(Language(tree_sitter_rust.language()))
    files = {}
    for module, (f, *_rest) in mods.items():
        files.setdefault(f, module)
    for f, module in files.items():
        tree = parser.parse(data[f])
        stack = [tree.root_node]
        while stack:
            node = stack.pop()
            stack.extend(node.named_children)
            if node.type == 'attribute_item':
                continue
            name = node.child_by_field_name('name')
            if name is None:
                continue
            attrs = []
            prev = node.prev_named_sibling
            while prev is not None and prev.type in ('attribute_item', 'line_comment', 'block_comment'):
                if prev.type == 'attribute_item':
                    attrs.insert(0, prev.text.decode('utf-8', 'replace'))
                prev = prev.prev_named_sibling
            if not any(re.search(r'\b(no_mangle|export_name)\b', a) for a in attrs):
                continue
            symbol = next((v.group(1) for a in attrs if (v := re.search(r'export_name\s*=\s*"([^"]+)"', a))), name.text.decode())
            by_symbol.setdefault(symbol, (module, f, node.start_point.row + 1, ' '.join(attrs)))
    for symbol, abi, signature in sorted(exports):
        module, f, line, attrs = by_symbol.get(symbol, ('', '', 0, ''))
        captured.append({'module': module, 'file': f, 'line': line, 'symbol': symbol, 'abi': abi,
                         'signature': signature, 'attrs': attrs, 'declared': 'True'})
    return captured


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--root', type=Path, default=HERE.parents[1])
    ap.add_argument('--dll', type=Path)
    ap.add_argument('--out', type=Path, default=HERE / 'arch-exports.tsv')
    args = ap.parse_args()
    rows = declarations(args.root)
    symbols = [r['symbol'] for r in rows]
    if len(set(symbols)) != len(symbols):
        sys.exit('duplicate exported symbol declarations')
    if args.dll:
        import pefile
        with pefile.PE(str(args.dll)) as pe:
            named = {e.name.decode('ascii') for e in pe.DIRECTORY_ENTRY_EXPORT.symbols if e.name}
        if named != set(symbols):
            sys.exit(f'DLL mismatch: missing={sorted(set(symbols) - named)}, extra={sorted(named - set(symbols))}')
    with args.out.open('w', encoding='utf-8', newline='') as f:
        w = csv.DictWriter(f, fieldnames=['module', 'file', 'line', 'symbol', 'abi', 'signature', 'attrs', 'declared'],
                           delimiter='\t', lineterminator='\n')
        w.writeheader()
        w.writerows(rows)
    print(f'wrote {len(rows)} declarations to {args.out}' + (f' (= {args.dll.name} exports)' if args.dll else ''))


if __name__ == '__main__':
    main()
