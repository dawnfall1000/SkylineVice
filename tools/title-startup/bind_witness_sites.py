#!/usr/bin/env python3
"""Bind named witness call sites and reviewed MASM address operands."""

import argparse
import ast
import re
from pathlib import Path

from bind_retail_symbols import ROOT, elf_loads, pascal
from bind_rust_symbols import add_row, carrier_rows, write_carrier

FILES = ('r25_witness_gen', 'r36_c2_witness', 'r51_s3_witness', 'r51_s11_probes',
         'r52_u7_witness', 'r53_w1_new_probes', 'r56_menu_probes')
ADDRESS = re.compile(r'0x[0-9a-fA-F]{5,8}\Z')
MASM_RVA = re.compile(r'(retail\+|-retail\s*=\s*)(0x[0-9A-Fa-f]{5,8})\b')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--elf', required=True, type=Path)
    args = p.parse_args()
    elf = args.elf.read_bytes()
    segments = elf_loads(elf)
    rows = carrier_rows()
    for stem in FILES:
        path = ROOT / f'tools/boot/{stem}.py'
        source = path.read_bytes().replace(b'\r\n', b'\n')
        tree = ast.parse(source)
        offsets = [0]
        for line in source.splitlines(keepends=True):
            offsets.append(offsets[-1] + len(line))
        replacements = {}
        for node in ast.walk(tree):
            if isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
                fn = node.func.id
                if fn not in ('W', 'life', 'p', 'G', '_ripcell', '_rip_target', 'rip_target'):
                    continue
                if fn == 'p' and stem not in ('r51_s3_witness', 'r36_c2_witness'):
                    continue
                i = 1 if fn in ('W', '_ripcell') else 0
                if len(node.args) <= i:
                    continue
                val = node.args[i]
                tag = node.args[i+1] if len(node.args)>i+1 else None
                tag = tag.value if isinstance(tag, ast.Constant) and isinstance(tag.value, str) else fn
                kind = 'global' if fn == 'G' else 'site'
            elif isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
                tag = node.targets[0].id
                if tag not in ('ROW_CALL',):
                    continue
                val, kind = node.value, 'site'
            else:
                continue
            if not isinstance(val, ast.Constant) or type(val.value) is not int:
                continue
            if not ADDRESS.fullmatch(ast.get_source_segment(source.decode(), val)):
                continue
            if not any(seg[2] <= val.value < seg[2] + seg[5] for seg in segments):
                continue
            name = add_row(rows, val.value, f'Witness{pascal(stem)}{pascal(tag)}{len(replacements) + 1}', kind,
                           f'tools/boot/{stem}.py:{val.lineno} ({tag})', elf, segments)
            start = offsets[val.lineno - 1] + val.col_offset
            replacements[start] = (offsets[val.end_lineno - 1] + val.end_col_offset, f'_symbol("{name}")'.encode())
        if not replacements:
            continue
        for start,(end,replacement) in sorted(replacements.items(), reverse=True):
            source = source[:start] + replacement + source[end:]
        tree = ast.parse(source)
        imports = [n for n in tree.body if isinstance(n, (ast.Import, ast.ImportFrom))]
        marker = next(n for n in imports if isinstance(n, ast.ImportFrom) and n.module == 'pathlib') if any(
            isinstance(n,ast.ImportFrom) and n.module == 'pathlib' for n in imports) else None
        if marker is not None:
            lines = source.splitlines(keepends=True)
            lines.insert(marker.end_lineno, b'\nimport sys as _symbols_sys\n_symbols_sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))\nfrom installers.symbols import sym as _symbol\n')
        else:
            lines = source.splitlines(keepends=True)
            marker = next((n for n in imports if isinstance(n,ast.ImportFrom) and n.module == 'r25_witness_gen'), None)
            if marker:
                lines.insert(marker.end_lineno, b'from r25_witness_gen import _symbol\n')
            else:
                first = tree.body[0].end_lineno if ast.get_docstring(tree) else 0
                lines.insert(first, b'\nfrom pathlib import Path as _SymbolsPath\nimport sys as _symbols_sys\n_symbols_sys.path.insert(0, str(_SymbolsPath(__file__).resolve().parents[1] / "title-startup"))\nfrom installers.symbols import sym as _symbol\n')
        path.write_bytes(b''.join(lines))
        print(f'{stem}: {len(replacements)}')
    for path in sorted(ROOT.glob('tools/boot/r56-menu-*.json')):
        def replace(m):
            va = int(m[2],16) - 0x10000
            segment = next((s for s in segments if s[2] <= va < s[2] + s[5]), None)
            if segment is None:
                raise ValueError(f'{path}: MASM operand {m[2]} outside ELF')
            kind = 'site' if segment[0] & 1 else 'global'
            name = add_row(rows, va, f'MenuWitness{pascal(path.stem)}Operand{va:08X}', kind,
                           f'{path.relative_to(ROOT).as_posix()}: MASM PE RVA {m[2]}', elf, segments)
            return f'{m[1]}@svsym({name})'
        source = path.read_text(encoding='utf-8-sig')
        path.write_text(MASM_RVA.sub(replace, source), encoding='utf-8', newline='\n')
    write_carrier(rows)


if __name__ == '__main__':
    main()
