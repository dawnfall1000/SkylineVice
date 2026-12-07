#!/usr/bin/env python3
"""Migrate literal image-base offsets with an explicit Rust address operand."""

import argparse
import re
from pathlib import Path

from bind_retail_symbols import ROOT, elf_loads, pascal
from bind_rust_symbols import RUST, add_row, carrier_rows, walk, within, write_carrier

CRATES = {'skylinevice-arena-host', 'sv-core', 'sv-effects', 'sv-frame',
          'sv-prim', 'sv-stream-bridge', 'sv-vkcore'}
PE_BASE = rb'(?:image|pe_base|image_base)(?:\.addr\(\))?'
PE_SHIFT = re.compile(rb'(?:PE_SHIFT|RVA_SHIFT|ELF_(?:RVA_)?SHIFT|PE_BIAS|PE_DELTA|0x(?:0+)?1_?0000|0x1_0000)\Z')
ADDRESS = re.compile(rb'0x[0-9A-Fa-f_]{7,}(?:_?usize)?\Z')


def expression_space(node):
    """Return 0 for an explicitly biased ELF operand or +64 KiB for a PE operand."""
    parent = node.parent
    if parent.type == 'parenthesized_expression':
        return expression_space(parent)
    if parent.type == 'binary_expression':
        l, r = (parent.child_by_field_name(f) for f in ('left', 'right'))
        if r == node and re.fullmatch(PE_BASE, l.text) and b'+' in parent.text[len(l.text):r.start_byte-parent.start_byte]:
            return 0x10000
        if l == node and PE_SHIFT.fullmatch(r.text) and b'+' in parent.text[len(l.text):r.start_byte-parent.start_byte]:
            space = expression_space(parent)
            if space == 0x10000:
                return 0
        return None
    if parent.type == 'arguments' and len(parent.named_children) == 1:
        call = parent.parent
        function = call.child_by_field_name('function') if call else None
        if function and re.fullmatch(PE_BASE + rb'\.(?:add|wrapping_add|checked_add)', function.text):
            return 0x10000
    return None


def is_runtime(node):
    return (within(node, ('function_item',)) is not None
            and within(node, ('const_item', 'static_item', 'match_pattern', 'array_type')) is None)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--elf', required=True, type=Path)
    cli.add_argument('--apply', action='store_true')
    args = cli.parse_args()
    elf = args.elf.read_bytes()
    segments = elf_loads(elf)
    rows = carrier_rows()
    total = files = 0
    for path in sorted(ROOT.glob('crates/*/src/**/*.rs')):
        crate = path.relative_to(ROOT / 'crates').parts[0]
        if crate not in CRATES or path.stem == 'startup_symbols':
            continue
        src = path.read_bytes()
        replacements = []
        for node in walk(RUST.parse(src).root_node):
            if node.type != 'integer_literal' or not ADDRESS.fullmatch(node.text) or not is_runtime(node):
                continue
            bias = expression_space(node)
            if bias is None:
                continue
            value = int(node.text.decode().removesuffix('usize').replace('_', ''), 16) - bias
            seg = next((s for s in segments if s[2] <= value < s[2] + s[5]), None)
            if seg is None or value < 0x18000:
                continue
            fun = within(node, ('function_item',)).child_by_field_name('name').text.decode()
            stem = path.stem.removeprefix('startup_')
            hint = f'{pascal(stem)}{pascal(fun)}ImageOperand{len(replacements) + 1}'
            kind = 'site' if seg[0] & 1 else 'global' if seg[0] & 2 else 'table'
            evidence = f'{path.relative_to(ROOT).as_posix()}:{node.start_point.row + 1} ({fun} explicit image operand)'
            sym = add_row(rows, value, hint, kind, evidence, elf, segments)
            core = 'crate' if crate == 'sv-core' else 'sv_core'
            expr = f'{core}::sym!("{sym}")'
            if bias:
                expr = f'({expr} + 0x10000)'
            replacements.append((node.start_byte, node.end_byte, expr.encode()))
            print(f'{evidence}\t{node.text.decode()}\t{expr}')
        if replacements:
            total += len(replacements)
            files += 1
            if args.apply:
                for start, end, expr in sorted(replacements, reverse=True):
                    src = src[:start] + expr + src[end:]
                path.write_bytes(src)
    print(f'{total} explicit image-base operands in {files} files')
    if args.apply:
        write_carrier(rows)


if __name__ == '__main__':
    main()
