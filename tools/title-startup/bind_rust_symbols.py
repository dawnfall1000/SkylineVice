#!/usr/bin/env python3
"""Migrate unambiguous Rust scalar title symbols to the shared runtime registry.

This codemod only touches plain usize address constants, not layouts, timestamp
IDs, hash words, or baked shader data. Rust constant contexts and pattern macros
are intentionally left to reviewed rewrites. Run on a clean migration worktree.
"""

import argparse
import csv
import re
from collections import defaultdict
from pathlib import Path

from tree_sitter import Language, Parser
import tree_sitter_rust

from bind_retail_symbols import ROOT, elf_loads, pascal

CARRIER = ROOT / 'tools/title-startup/installers/retail-1.0-symbols.tsv'
RUST = Parser(Language(tree_sitter_rust.language()))
INT = re.compile(rb'0x[0-9a-fA-F_]{7,}(?:_?usize)?\Z')
ADDRESS_ROLE = re.compile(r'(?:^|_)(?:CELL|RETURN|GETTER|SETTER|FN|TABLE|VTABLE|RVA|ELF|SITE|REJOIN)(?:_|$)')


def walk(node):
    pending = [node]
    while pending:
        node = pending.pop()
        yield node
        if node.type not in ('line_comment', 'block_comment', 'string_literal', 'raw_string_literal'):
            pending.extend(reversed(node.named_children))


def within(node, types):
    while node.parent:
        node = node.parent
        if node.type in types:
            return node
    return None


def carrier_rows():
    with CARRIER.open(encoding='ascii', newline='') as fh:
        return list(csv.DictReader(fh, delimiter='\t'))


def add_row(rows, value, name, kind, evidence, elf, segments):
    existing = next((r for r in rows if int(r['va'], 16) == value), None)
    if existing is not None:
        return existing['name']
    occupied = {r['name'] for r in rows}
    base, i = name, 2
    while name in occupied:
        name = f'{base}{i}'
        i += 1
    _, off, begin, _, filesz, _, _ = next(s for s in segments if s[2] <= value < s[2] + s[5])
    size = min(16, max(0, begin + filesz - value)) if kind == 'site' else 0
    start = off + value - begin
    rows.append(dict(name=name, kind=kind, va=f'0x{value:08x}', size=str(size),
                     stock_bytes=elf[start:start + size].hex(), evidence=evidence))
    return name


def write_carrier(rows):
    with CARRIER.open('w', encoding='ascii', newline='') as fh:
        writer = csv.DictWriter(fh, fieldnames=['name', 'kind', 'va', 'size', 'stock_bytes', 'evidence'],
                                delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(sorted(rows, key=lambda r: int(r['va'], 16)))


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument('--elf', required=True, type=Path)
    args.add_argument('--apply', action='store_true')
    a = args.parse_args()
    elf = a.elf.read_bytes()
    loads = elf_loads(elf)
    rows = carrier_rows()
    sources, tokens, candidates, edits = {}, defaultdict(list), defaultdict(list), defaultdict(list)
    for path in sorted(ROOT.glob('crates/**/*.rs')):
        if 'startup_symbols' in path.stem:
            continue
        crate = path.relative_to(ROOT / 'crates').parts[0]
        if crate not in {'skylinevice-arena-host', 'sv-core', 'sv-effects', 'sv-frame',
                         'sv-prim', 'sv-stream-bridge', 'sv-vkcore'}:
            continue
        src = path.read_bytes()
        sources[path] = src
        for node in walk(RUST.parse(src).root_node):
            if node.type == 'identifier' and node.text:
                tokens[node.text].append((path, node))
            if node.type != 'const_item' or node.parent.type != 'source_file':
                continue
            ident, ty, literal = (node.child_by_field_name(f) for f in ('name', 'type', 'value'))
            if not (ident and ty and literal and ty.text == b'usize' and literal.text and INT.fullmatch(literal.text)):
                continue
            name = ident.text.decode()
            if not ADDRESS_ROLE.search(name) or name in ('READBACK_CELL',):
                continue
            value = int(literal.text.decode().removesuffix('usize').replace('_', ''), 16)
            if value < 0x18000 or (value & (value - 1)) == 0:
                continue
            bias = 0x10000 if name.endswith('_RVA') and not name.endswith('_ELF_RVA') else 0
            segment = next((s for s in loads if s[2] <= value - bias < s[2] + s[5]), None)
            if segment is None:
                continue
            candidates[ident.text].append((path, node, ident, literal, value - bias, bias, segment))
    skipped = defaultdict(list)
    used = []
    for ident, definitions in candidates.items():
        if len(definitions) != 1:
            skipped['same identifier has multiple address declarations'].append(ident.decode())
            continue
        path, item, name_node, literal, value, bias, segment = definitions[0]
        uses = []
        for use_path, token in tokens[ident]:
            if token == name_node and path == use_path:
                continue
            region = within(token, ('use_declaration', 'match_pattern', 'const_item', 'static_item',
                                    'function_item', 'token_tree', 'let_declaration'))
            if region is not None and region.type == 'use_declaration':
                continue
            if region is not None and region.type == 'token_tree':
                macro = within(token, ('macro_invocation',))
                macro_name = macro.child_by_field_name('macro') if macro else None
                if macro_name is None or macro_name.text not in {
                    b'assert', b'assert_eq', b'assert_ne', b'debug_assert', b'debug_assert_eq',
                    b'ensure', b'bail', b'format', b'println', b'eprintln', b'vec', b'offset_of',
                }:
                    skipped[region.type].append(ident.decode())
                    break
            if region is not None and region.type in ('match_pattern', 'const_item', 'static_item'):
                skipped[region.type].append(ident.decode())
                break
            if token.parent.type == 'scoped_identifier' and token == token.parent.child_by_field_name('name'):
                token = token.parent
                if within(token, ('use_declaration',)):
                    continue
            function = within(token, ('function_item',))
            if function is None or re.match(rb'(?:pub(?:\([^)]*\))?\s+)?const\s+fn\b', function.text):
                skipped['non-runtime context'].append(ident.decode())
                break
            if within(token, ('match_pattern', 'or_pattern', 'array_type')):
                skipped['pattern or type'].append(ident.decode())
                break
            uses.append((use_path, token))
        else:
            kind = 'site' if segment[0] & 1 else 'global' if segment[0] & 2 else 'table'
            stem = path.stem.removeprefix('startup_')
            suggested = pascal(stem) + pascal(ident.decode())
            symbol = add_row(rows, value, suggested, kind,
                             f'{path.relative_to(ROOT).as_posix()}:{literal.start_point.row + 1} ({ident.decode()})',
                             elf, loads)
            pre = item.text.split(b'const ', 1)[0].decode()
            core = 'crate' if path.relative_to(ROOT / 'crates').parts[0] == 'sv-core' else 'sv_core'
            address = f'{core}::startup_symbols::Address'
            add_bias = ' + 0x10000' if bias else ''
            expr = f'{pre}static {ident.decode()}: {address} =\n    {address}::new(|| {core}::sym!("{symbol}"){add_bias});'
            edits[path].append((item.start_byte, item.end_byte, expr.encode()))
            for use_path, token in uses:
                edits[use_path].append((token.start_byte, token.end_byte, b'(*' + token.text + b')'))
            used.append((path.name, ident.decode(), symbol, len(uses)))
    for reason, names in sorted(skipped.items()):
        print(f'skipped {len(names)} ({reason}): {", ".join(names[:8])}')
    print(f'{len(used)} reviewed-form scalars across {len(edits)} files, {sum(x[3] for x in used)} use sites')
    for row in used:
        print('\t'.join(map(str, row)))
    if a.apply:
        for path, replacements in edits.items():
            src = sources[path]
            for start, end, expr in sorted(set(replacements), reverse=True):
                src = src[:start] + expr + src[end:]
            path.write_bytes(src)
        write_carrier(rows)


if __name__ == '__main__':
    main()
