#!/usr/bin/env python3
"""One-time retail 1.0 symbol migration (run on original hook sources).

The original ELF supplies file-backed evidence. Expected-byte tuples in the
installers are also cross-checked against the stock PE to recover the address
space; at unannotated uses, the arena's convention is PE and the children use
ELF. Names, once generated, are API: don't regenerate the registry to port a
build. Port by resolving the existing names against the new ELF instead.
"""

import argparse
import ast
import io
import json
import re
import struct
import tokenize
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIAS = 0x10000
TLS_INDEX = 0x0F621028


def pascal(name):
    return ''.join(w[0].upper() + (w[1:].lower() if w.isupper() else w[1:])
                   for w in re.findall(r'[A-Za-z0-9]+', name))


def elf_loads(data):
    phoff, = struct.unpack_from('<Q', data, 32)
    entsize, count = struct.unpack_from('<HH', data, 54)
    return [header[1:] for i in range(count) if (header := struct.unpack_from(
        '<IIQQQQQQ', data, phoff + entsize * i))[0] == 1]


def pe_loads(data):
    pe, = struct.unpack_from('<I', data, 60)
    count, = struct.unpack_from('<H', data, pe + 6)
    opt, = struct.unpack_from('<H', data, pe + 20)
    return [struct.unpack_from('<IIII', data, pe + 24 + opt + i * 40 + 8)
            for i in range(count)]


def stock_at(segments, data, rva, size):
    for _, start, raw_size, fileoff in segments:
        if start <= rva and rva + size <= start + raw_size:
            pos = fileoff + rva - start
            return data[pos:pos + size]
    return b''


def signature(node):
    if isinstance(node, ast.Call) and ast.unparse(node.func) == 'bytes.fromhex':
        node = node.args[0]
    if isinstance(node, ast.Constant):
        if isinstance(node.value, bytes):
            return node.value
        if isinstance(node.value, str) and re.fullmatch(r'[0-9a-fA-F ]{4,}', node.value):
            try:
                return bytes.fromhex(node.value)
            except ValueError:
                pass
    return b''


def python_refs(path, read_pe, segment):
    text = path.read_text(encoding='utf-8-sig')
    if 'from installers.symbols import' in text:
        raise ValueError(f'{path} is already migrated')
    lines = text.splitlines(keepends=True)
    tree = ast.parse(text)
    parent = {child: node for node in ast.walk(tree) for child in ast.iter_child_nodes(node)}
    tokens = {tok.start: tok for tok in tokenize.generate_tokens(io.StringIO(text).readline)
              if tok.type == tokenize.NUMBER}
    offsets = [0]
    for line in lines:
        offsets.append(offsets[-1] + len(line))
    arena = path.stem == 'attach_ps5_arena'
    mod = pascal(path.stem.removeprefix('attach_ps5_'))
    refs = []
    for node in ast.walk(tree):
        if not isinstance(node, ast.Constant) or type(node.value) is not int:
            continue
        col = len(lines[node.lineno-1].encode()[:node.col_offset].decode())
        tok = tokens.get((node.lineno, col))
        if tok is None or not re.fullmatch(r'0[xX][0-9A-Fa-f_]{6,}', tok.string):
            continue
        num = node.value
        start = offsets[node.lineno - 1] + col
        if num == TLS_INDEX:
            refs.append((start, len(tok.string), None, 'ANYPS5_TLS_INDEX_RVA', None))
            continue
        if num < 0x18000 or (num & (num - 1)) == 0 or num in (0xffffff, 0x3fffff, 0xfffffe):
            continue
        # Encoded branch displacements in stock windows are evidence, not VAs.
        if path.stem == 'attach_ps5_arena' and num in (0x01EAAFC5, 0x07566AEA, 0x0625168D):
            continue
        cursor, anchor, label, name, fn, rva_hint = node, b'', '', '', '', None
        while cursor in parent:
            up = parent[cursor]
            if isinstance(up, (ast.Tuple, ast.List)) and cursor is node and up.elts[0] is node:
                anchor = signature(up.elts[1]) if len(up.elts) >= 2 else b''
                for elt in up.elts[1:]:
                    if (isinstance(elt, ast.Constant) and isinstance(elt.value, str) and
                        re.fullmatch(r'[A-Za-z][A-Za-z0-9_]{3,}', elt.value) and not signature(elt)):
                        label = elt.value
                        break
            if isinstance(up, ast.Call) and cursor is node and up.args and up.args[0] is node:
                call = ast.unparse(up.func)
                if call in ('_pe', 'pe', 't.resume', 't.elf', 'elf_to_pe'):
                    rva_hint = False
                if call in ('app_retarget', 'read_instructions', 'emit_rip', 'jump'):
                    rva_hint = arena
                if len(up.args) > 1:
                    anchor = anchor or signature(up.args[1])
            if isinstance(up, (ast.Assign, ast.AnnAssign)):
                target = up.target if isinstance(up, ast.AnnAssign) else up.targets[0]
                if isinstance(target, ast.Name):
                    name = target.id
                break
            if isinstance(up, ast.FunctionDef):
                fn = up.name.removeprefix('install_')
                break
            cursor = up
        use_pe = arena if rva_hint is None else rva_hint
        if name.lower().endswith('_rva') and cursor is node:
            use_pe = True
        if anchor:
            matches = [p for p in (False, True)
                       if read_pe(num if p else num + BIAS, len(anchor)) == anchor]
            if len(matches) == 1:
                use_pe = matches[0]
        va = num - BIAS if use_pe else num
        seg = segment(va)
        if seg is None:
            continue
        kind = 'site' if seg[0] & 1 else 'global' if seg[0] & 2 else 'table'
        if 'table' in name.lower():
            kind = 'table'
        context = pascal(label or name or fn)
        plain_assign = name and cursor is node and isinstance(parent.get(node), (ast.Assign, ast.AnnAssign))
        ordinal = len(refs)
        if plain_assign:
            suggestion = mod + pascal(name)
            rank = 1
        elif label:
            suggestion = mod + pascal(label)
            rank = 2
        else:
            suggestion = mod + context + ("Anchor" if anchor else pascal(kind)) + str(ordinal + 1)
            rank = 4 if anchor else 5
        evidence = f'{path.relative_to(ROOT).as_posix()}:{node.lineno} ({tok.string} {"PE RVA" if use_pe else "ELF VA"})'
        refs.append((start, len(tok.string), va, 'pe_sym' if use_pe else 'sym',
                     (rank, suggestion, kind, evidence)))
    return text, refs


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--elf', required=True, type=Path)
    p.add_argument('--stock-pe', required=True, type=Path)
    args = p.parse_args()
    elf, pe = args.elf.read_bytes(), args.stock_pe.read_bytes()
    elf_segments, pe_segments = elf_loads(elf), pe_loads(pe)

    def segment(va):
        return next((s for s in elf_segments if s[2] <= va < s[2] + s[5]), None)

    def read_pe(rva, size):
        return stock_at(pe_segments, pe, rva, size)

    choices = defaultdict(list)
    choices[0x0E3BECD0].append((0, 'SamplerDescriptorCpuTable', 'table',
                               'crates/sv-prim/src/startup_state_registry.rs: SAMPLER_TABLE_CELL'))
    paths = sorted(ROOT.glob('tools/title-startup/installers/**/attach_ps5_*.py'))
    sources = {path: python_refs(path, read_pe, segment) for path in paths}
    for _, refs in sources.values():
        for _, _, va, _, candidate in refs:
            if va is not None:
                choices[va].append(candidate)
    fragments = sorted(ROOT.glob('tools/boot/r56-menu-*.json'))
    for path in fragments:
        for row in json.loads(path.read_text(encoding='utf-8-sig'))['reads']:
            if 'site' in row:
                choices[int(row['site'], 16)].append((2, 'MenuWitness' + pascal(row['tag']), 'site',
                                                       f'{path.relative_to(ROOT).as_posix()}: {row["tag"]}'))
    names = {}
    used = set()
    records = ['name\tkind\tva\tsize\tstock_bytes\tevidence']
    for va, refs in sorted(choices.items()):
        _, name, kind, evidence = min(refs)
        if name in used:
            original = name
            suffix = 2
            while name in used:
                name = original + str(suffix)
                suffix += 1
        used.add(name)
        names[va] = name
        _, off, begin, _, filesz, _, _ = segment(va)
        size = min(16, max(0, begin + filesz - va)) if kind == 'site' else 0
        stock = elf[off + va - begin:off + va - begin + size].hex()
        records.append(f'{name}\t{kind}\t0x{va:08x}\t{size}\t{stock}\t{evidence}')
    for path, (text, refs) in sources.items():
        if not refs:
            continue
        for start, length, va, call, _ in sorted(refs, reverse=True):
            expr = call if va is None else f'{call}("{names[va]}")'
            text = text[:start] + expr + text[start+length:]
        # Insert after the existing path bootstrap, before other installer imports.
        insert = next((i for i, line in enumerate(text.splitlines(keepends=True))
                       if line.startswith(('import argparse', 'import struct', 'from installers.',
                                           'from dataclasses ', 'import hashlib'))), None)
        calls = sorted({ref[3] for ref in refs})
        if path.stem == 'attach_ps5_arena':
            calls.append('select_cli')
        imp = 'from installers.symbols import ' + ', '.join(calls) + '\n'
        if path.stem == 'attach_ps5_arena':
            imp += 'if __name__ == "__main__":\n    select_cli()\n\n'
        lines = text.splitlines(keepends=True)
        tree = ast.parse(text)
        doc_end = tree.body[0].end_lineno if ast.get_docstring(tree) else 0
        bootstrap = next((i + 2 for i, line in enumerate(lines)
                          if line.startswith('if str(_SV_START) not in _SV_sys.path:')), 0)
        future = max((n.end_lineno for n in tree.body if isinstance(n, ast.ImportFrom)
                      and n.module == '__future__'), default=0)
        if insert is None or insert < max(doc_end, bootstrap, future):
            insert = max(doc_end, bootstrap, future)
        lines.insert(insert, imp)
        path.write_text(''.join(lines), encoding='utf-8', newline='\n')
    for path in fragments:
        text = path.read_text(encoding='utf-8-sig')
        text = re.sub(r'("site"\s*:\s*")([0-9A-F]{8})(")',
                      lambda m: m[1] + names[int(m[2], 16)] + m[3], text)
        path.write_text(text, encoding='utf-8', newline='\n')
    carrier = ROOT / 'tools/title-startup/installers/retail-1.0-symbols.tsv'
    carrier.write_text('\n'.join(records) + '\n', encoding='utf-8', newline='\n')
    print(f'{len(names)} symbols; {sum(len(refs) for _, refs in sources.values())} installer references')


if __name__ == '__main__':
    main()
