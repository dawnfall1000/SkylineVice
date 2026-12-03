"""Reconcile c5 against verified E8 windows; write c5-only evidence, never r24 inputs.

Usage: py -3.12 tools/census/r25_c5_keyedtarget.py D:/SkylineVice D:/path/to/attached.exe
Requires capstone; reads only the ELF, staged PE, Rust owner, and retained reports.
"""

import argparse
import collections
import csv
import itertools
import json
import mmap
import re
import struct
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64

GATES = ('pkg root site_elf function kind owner condition stock_evidence '
         'observed_or_static fix_status note').split()
CALLS = {0x0386A690: 'TEXTURE_RETURNS', 0x0386BC10: 'BUFFER_RETURNS'}
BANK = (0x040C3B2F, 0x040C3B6C, 0x040C3BCD, 0x040C3C82,
        0x040C3D37, 0x040C3DEC, 0x040C3E9E)
ALIASES = (0x040C3C27, 0x040C3CDC, 0x040C3D91, 0x040C3E46, 0x040C3EEF)
OWNER = 'prim/startup_prim_keyedtarget.rs'
BANK_OWNER = 'post/startup_transient_a9_aa.rs / 040C3EF8'


def load_tsv(path):
    with path.open(encoding='utf-8-sig', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def write_tsv(path, fields, rows):
    with path.open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=fields, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)


def elf_reader(data):
    phoff, = struct.unpack_from('<Q', data, 32)
    width, count = struct.unpack_from('<HH', data, 54)
    segments = [struct.unpack_from('<II6Q', data, phoff + width * i) for i in range(count)]

    def read(va, size):
        for kind, _, offset, address, _, file_size, *_ in segments:
            if kind == 1 and address <= va and va + size <= address + file_size:
                start = offset + va - address
                return data[start:start + size]
        raise ValueError(f'not a file-backed ELF address: {va:08X}')
    return read


def pe_reader(data):
    pe, = struct.unpack_from('<I', data, 0x3c)
    count, = struct.unpack_from('<H', data, pe + 6)
    opt, = struct.unpack_from('<H', data, pe + 20)
    sections = [struct.unpack_from('<IIII', data, pe + 24 + opt + 40 * i + 8) for i in range(count)]

    def read(va, size):
        rva = va + 0x10000
        for _, address, file_size, offset in sections:
            if address <= rva and rva + size <= address + file_size:
                start = offset + rva - address
                return data[start:start + size]
        return b''
    return read


def runner(root, pe_path, elf_data, pe_data):
    target = root / 'target'
    repo = Path(__file__).resolve().parents[2]
    src = (repo / 'crates/skylinevice-arena-host/src' / OWNER).read_text(encoding='utf-8')
    tables = {}
    for name in CALLS.values():
        body = re.search(rf'const {name}: &\[u32\] = &\[(.*?)\];', src, re.S)
        if body is None:
            raise ValueError(f'missing {name}')
        tables[name] = {int(word, 16) for word in re.findall(r'0x[\da-f_]+',
                        re.sub(r'//[^\n]*', '', body[1]))}
    r24_rows = load_tsv(target / 'census/r24-gates-g7.tsv')
    old = [r for r in r24_rows if r['kind'] == 'owner-refusal']
    if len(old) != 215:
        raise ValueError(f'expected original g7 gate table (215 refusals), got {len(old)}')
    walk = {r['site']: r for group in json.loads(
        (target / 'wk-prim-keyedtarget/classify.json').read_text(encoding='utf-8')).values()
        for r in group}
    reports = target / 'rendermap/menu-x1/report'
    stock = {r['producer_va'].upper(): r for r in load_tsv(reports / 'producer-first-hit.tsv')}
    tree = collections.defaultdict(list)
    for n, r in enumerate(load_tsv(target / 'census/menu-path-tree.tsv'), 2):
        tree[r['producer_va'].upper()].append(n)
    read, installed = elf_reader(elf_data), pe_reader(pe_data)
    # The return classifier and Rust layout exception depend on exact original
    # encoding. Also require this to be an attached PE, not the baseline.
    if read(0x01BCC453, 11) != bytes.fromhex('4889533e48894338884b40'):
        raise ValueError('unexpected original keyed backing copy/layout window')
    for cut in (0x0386A690, 0x0386BC10, 0x040C3EF8, 0x0386B19A, 0x03FD0D0D, 0x03FD0CFE, 0x03FD1707):
        if installed(cut, 1) != b'\xe9':
            raise ValueError(f'expected attached cut at {cut:08X}')
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.skipdata = True
    recipes, gates = [], []

    def evidence(va, fallback):
        site = f'{va:08X}'
        if site in stock:
            return f"menu-x1 producer-first-hit (rank {next(iter(stock[site].values()))}); ELF {site}", 'observed'
        if site in tree:
            return f'menu-path-tree.tsv rows {tree[site]}; {fallback}', 'observed'
        return fallback, 'static'

    def emit(va, root_name, fn, kind, owner, cond, fallback, note, status='closed', native_boot=False):
        ev, obs = evidence(va, fallback)
        gates.append(dict(zip(GATES, ('c5', root_name, f'{va:08X}', fn, kind, owner, cond,
                                      fallback if native_boot else ev,
                                      'observed' if native_boot else obs, status, note), strict=True)))

    def direct_call(va, destination):
        window = read(va, 5)
        if window[0] != 0xE8 or va + 5 + struct.unpack_from('<i', window, 1)[0] != destination:
            raise ValueError(f'not a direct E8 call {va:08X} -> {destination:08X}')
        return window.hex(), installed(va, 5).hex()

    for old_row in old:
        va = int(old_row['site_elf'], 16)
        sink = int(old_row['function'].split()[0], 16)
        root_name = old_row['root']
        if va in (0x0184DDFE, 0x0184DE42):
            emit(va, root_name, old_row['function'], 'owner-refusal', 'c6 texfamily (not keyedtarget)',
                 old_row['condition'], old_row['stock_evidence'], old_row['note'], 'open')
            continue
        ret = va + 5
        table = CALLS[sink]
        mapped = ret in tables[table]
        stock_bytes, pe_bytes = direct_call(va, sink)
        prior = walk[va]
        start = prior['func']
        ops = list(md.disasm(read(start, ret + 40 - start), start))
        ix = next(i for i, op in enumerate(ops) if op.address == va)
        render = lambda o: f'{o.address:08X}:{o.mnemonic} {o.op_str}'.rstrip()
        key = prior['kind']  # Last EDI origin from the prior function walk, not a join proof.
        recipes.append({'site_elf': f'{va:08X}', 'return_elf': f'{ret:08X}', 'factory': f'{sink:08X}',
                        'containing_function': f'{start:08X} {prior["fname"]}', 'key_origin': key,
                        'admission': table if mapped else 'specialized', 'elf_bytes': stock_bytes,
                        'pe_bytes': pe_bytes,
                        'argument_window': '; '.join(map(render, ops[max(0, ix - 28):ix])),
                        'continuation': '; '.join(map(render, itertools.islice(ops, ix + 1, ix + 7)))})
        condition = f'E8 return {ret:08X}; key origin {key}; see caller argument window'
        ev = old_row['stock_evidence'] + f'; original {stock_bytes}, {pe_path.name} {pe_bytes}'
        note = 'Admission proven, not execution: checked shape/format, owner generation and device predicates still apply.'
        kind, status = 'native', 'closed'
        if mapped:
            owner = OWNER
            if key == 'zero':
                owner += ' -> texfamily/typedgrid'
                kind, status = 'guarded', 'open'
                note = ('Zero key intentionally replays. If reached, capture the downstream standalone/typed-grid '
                        'return PC, 14-byte descriptor (texture) or count/stride/format/flags (buffer), and backing/prior.')
            elif key == 'dynamic':
                kind, status = 'owner-refusal', 'open'
                note = ('Return admitted; reachability and recipe not proven. If hit, record EDI, RSI and 14 bytes '
                        'at RDX + stack flags (texture), or EDI/ESI/EDX/CL/R8D/R9B and stack prior (buffer).')
        elif start == 0x03869E00:
            owner = 'post/startup_display_context.rs / 03FD0D0D'
            note = 'Existing whole-bank publisher owns six context roots; do not double publish.'
        elif start == 0x0386AD90:
            owner = 'attach_ps5_deferred_frame_targets.py / 0386B19A'
            note = 'Existing deferred-frame bank publisher owns eight extras. Only C08 is a disjoint generic arm.'
        elif start == 0x03FCFED0:
            owner = 'r179 display_direct / display_direct_suffix / transient_postfx'
            note = 'Existing post-FX bank partition; no blanket keyed admission (duplicate producer/retirement).'
        elif va == 0x06326E95:
            owner = OWNER + ' / startup_row180_next2.rs::extra_keyed_caller'
            kind, status = 'owner-refusal', 'open'
            note = ('Effective callback admits C08, not a table hole. If reached, capture key from [RBX+28] '
                    'and indexed [RBX+R13+200], descriptor [RBX+B0] and prior [R13+R15].')
        elif va == 0x063F01D7:
            owner = 'attach_ps5_row180_ph_g1.py / C05 (not armed)'
            if pe_bytes == stock_bytes:
                kind, status = 'uncovered', 'open'
                note = ('Static key 00480029, 0x8000 × 0x20, override 0x2d, usage 0x88, prior [0BDB05D8]; '
                        'do not bypass C05 reader gating. Lower 00936213/063F5A69/063F5AF2/063F5C1F/'
                        '064057DC/06405CE6/064139A9 for alias 0BDB05E0; if reached, witness selected semantic '
                        'and alias/backing generation on those branches.')
            else:
                note = 'Static 00480029, 0x8000 × 0x20, override 0x2d, usage 0x88, prior [0BDB05D8]; C05 cut installed.'
        else:
            raise ValueError(f'unreconciled historical exclusion {va:08X}')
        emit(va, root_name, prior['fname'], kind, owner, condition, ev, note, status)

    for index, va in enumerate(BANK):
        original, patched = direct_call(va, 0x0386A690)
        flags = '28' if index < 2 else 'A8'
        extent = f'full extent >> {max(index - 1, 0)}'
        emit(va, '000E7FE0', '040C3AA0 A9–AA attachment bank', 'native', BANK_OWNER,
             f'AA00A9 / prior=0 / {extent} / 2D x1 layer x1 mip / 1A / flags {flags}',
             f'040C3600/3650 tail jump sets key; 040C3AA0 + producer call E8: {original}/{patched}',
             f'Null bank +{8*(index+1):02X} creates; 040C3EF8 validates/realizes all seven, 040C3770 retires.')
    for index, va in enumerate(ALIASES):
        direct_call(va, 0x01BC9780)
        emit(va, '000E7FE0', 'A9–AA deferred sampled alias', 'native', BANK_OWNER,
             f'root +{0x18+8*index:02X} backing, alias publication +{0x40+8*index:02X}',
             f'040C3AA0 alias build, planner records and bank cross-check',
             'CPU record preserved; bank publishes the shared sampled/storage/attachment lease, not an executed pass.')
    for va, name, owner, cond in (
        (0x0386A8FE, 'enqueue transient backing', '040D4180 + 01BCB3A0', 'key nonzero; sampled-view planner queue'),
        (0x0386A926, 'enqueue color wrapper', '08516FE0', 'color path defers descriptor until materialized'),
        (0x040D479B, 'allocate transient registry cell', 'attach_ps5_prim_texfamily.py', '0E3B51E0 null selects CPU owner'),
        (0x040C3EF8, 'realize A9–AA bank', BANK_OWNER, 'exact ELF 0C064600 bank; mode-zero only'),
        (0x040C3770, 'retire A9–AA bank', BANK_OWNER, 'exact bank before original destruction/recreation'),
    ):
        emit(va, '000E7FE0', name, 'native' if owner != '08516FE0' else 'stock-safe', owner,
             cond, f'original ELF and staged bytes {read(va, 5).hex()}/{installed(va, 5).hex()}',
             'Title CPU publication, failure/continuation, and retirement remain intact.')
    emit(0x03857754, '000E7FE0', 'A9–AA GPU consumer', 'guarded', 'attach_ps5_transient_transition.py',
         'native A9–AA flag set; original 062BBE30 suppressed by guard', 'original direct call at 03857754',
         'Witness 062BBE30 selected branch and 062B3420 technique plus sampled/storage/attachment access across A9..AA.', 'open')
    emit(0x041FDD03, '041FD000', 'keyed depth+storage root', 'owner-refusal', OWNER,
         '00550046 / prior [0BF6DFC8] / format 37 or 76 by [0B9AB678] / 2D, 1 layer/mip, flags C8',
         'r23d .err: caller 041FDD08 left stock: storage depth root not lowered; original 041FDC9D..DD08',
         'Capture extent/provider branch and actual shader load/store class, format, subresource and first use relative to depth writes.',
         'open', native_boot=True)
    for va, cell, kind in ((0x041FDD58, 0x0B9AABA8, 'sampled'), (0x041FDD95, 0x0B9AAB90, 'depth attachment'),
                            (0x041FDDCA, 0x0B9AAB98, 'selector 1'), (0x041FDDFD, 0x0B9AABA0, 'selector 2')):
        emit(va, '041FD000', f'depth alias {kind}', 'guarded', 'texfamily/textureview -> deferred drain',
             f'wrapper+8 of [0BF6DFC8]; publishes to {cell:08X}', f'original ELF at {va:08X}',
             'Witness same backing in the real selected pass; 009231B9/06333AF6 install 0B9AABA8 through semantic B3F46E8.', 'open')
    assert len(recipes) == 213 and len({r['site_elf'] for r in recipes}) == len(recipes)
    write_tsv(target / 'census/r25-gates-c5.tsv', GATES, gates)
    write_tsv(target / 'census/r25-keyed-c5-recipes.tsv', list(recipes[0]), recipes)
    print(len(gates), dict(sorted(collections.Counter((r['kind'], r['fix_status']) for r in gates).items())))
    print('historical keyed rows:', dict(collections.Counter(r['admission'] for r in recipes)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('workspace', type=Path)
    parser.add_argument('attached_pe', type=Path)
    args = parser.parse_args()
    with (args.workspace / '_decomp/ps5-retail/eboot.elf').open('rb') as exe, args.attached_pe.open('rb') as pe:
        with mmap.mmap(exe.fileno(), 0, access=mmap.ACCESS_READ) as elf_data, mmap.mmap(pe.fileno(), 0, access=mmap.ACCESS_READ) as pe_data:
            runner(args.workspace, args.attached_pe, elf_data, pe_data)


if __name__ == '__main__':
    main()
