"""Read-only ELF/FXDB checks for x6; publish local gate ledger and IDA proposals."""
import argparse
import csv
import json
import mmap
import re
import struct
from collections import Counter
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from r30_w4_programs import Cursor, fnv, parse


def elf_bytes(data):
    p = struct.unpack_from('<Q', data, 32)[0]
    size, count = struct.unpack_from('<HH', data, 54)
    loads = []
    for i in range(count):
        kind, _, off, va, _, length = struct.unpack_from('<IIQQQQ', data, p + i*size)
        if kind == 1:
            loads.append((va, va+length, off))

    def read(va, length):
        for start, end, offset in loads:
            if start <= va and va + length <= end:
                start = offset + va - start
                return data[start:start+length]
        raise ValueError(f'not file-backed: {va:x}')
    return read


def reset_code(data):
    r = Cursor(data, 0x40000)
    assert r.get(4) == b'SGD5'
    r.get(8)
    for _ in range(r.u32()):
        r.sized()
    r.sized()
    for family in range(6):
        for ordinal in range(r.u32()):
            r.name()
            r.get(1)
            n = r.u32()
            start = r.at
            r.at += n
            key, = struct.unpack('<Q', r.get(8))
            r.get(0x90)
            r.sized()
            if (family, ordinal) != (5, 3148):
                continue
            assert key == 0xc5de27e38a8afc27 and data[start:start+8] == b'sgaProg\0'
            header_len, code_len = struct.unpack_from('<II', data, start + 8)
            code = data[start+16+header_len:start+n]
            assert len(code) == code_len and fnv(code) == 'aac186305eb9c60d'
            return code
    raise ValueError('3148 absent')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('workspace', type=Path)
    p.add_argument('archive', type=Path)
    ns = p.parse_args()
    top = ns.workspace
    repo = Path(__file__).resolve().parents[2]
    target = top / 'target'
    cs = Cs(CS_ARCH_X86, CS_MODE_64)
    findings = {
        0x041EAFFC: ('PublishWeatheringTileGridWidth', 'Publishes tile width from the C09 factory; 0315DEB0 and 0633CA42 read the same cell.'),
        0x041EB003: ('PublishWeatheringTileGridHeight', 'Publishes tile height from the C09 factory; 0315DEB6 and 0633CA48 read the same cell.'),
        0x0633D9A1: ('SelectWeatheringBankHalfAndBin', 'Recipe index = ECX + EDX + (SIL & 1)*64, but the argument buffer uses 16*(ECX+EDX). Stock calls are interleaved after bin 15.'),
    }
    with (top / '_decomp/ps5-retail/eboot.elf').open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        read = elf_bytes(data)
        def inst(va, n):
            return list(cs.disasm(read(va, n), va))
        def call(va, expected):
            i, = inst(va, 5)
            assert i.mnemonic == 'call' and int(i.op_str, 16) == expected, hex(va)
        for va, to in [(0x0315DED9,0x920B80),(0x0633B0F3,0x920B80),(0x0633C15A,0x920B80),
                       (0x0633CA6A,0x920B80),(0x0633C595,0x6E830),(0x0633D9D9,0x197A7F0),
                       (0x0633D9EF,0x6B7D0),(0x041EB161,0x25D58D0)]:
            call(va, to)
        bins = []
        ret_sites = []
        values = {}
        for i in inst(0x0633CCB2, 0x0633D7E2 - 0x0633CCB2):
            dst, _, val = i.op_str.partition(', ')
            if dst in ('ecx', 'edx'):
                if i.mnemonic == 'xor' and val == dst:
                    values[dst] = 0
                elif i.mnemonic == 'mov' and (val.isdigit() or val.startswith('0x')):
                    values[dst] = int(val, 0)
            if i.mnemonic == 'call':
                if int(i.op_str, 16) == 0x0633D990:
                    bins.append(values['ecx'] + values['edx'])
                    ret_sites.append(f'{i.address + i.size - 1:08X}')
                values.clear()
        assert len(bins) == 64 and sorted(bins) == list(range(64))
        code_file = repo / 'crates/skylinevice-arena-host/src/sched/startup_weathering_pass.rs'
        match = re.search(r'const TILED_ORDER[^=]*=\s*\[([^]]+)\]', code_file.read_text())
        assert match is not None
        assert [int(x) for x in re.findall(r'\d+', match.group(1))] == bins
        proposals = [dict(va=f'{va:08X}', name=name, comment=comment,
                          expected_bytes=inst(va, 15)[0].bytes.hex())
                     for va, (name, comment) in findings.items()]

    with ns.archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        links = parse(data, 0x40000, {'weathering': {'Weathering', 'TiledWeathering'}})
        tiled = [r for r in links if r[2] == 'TiledWeathering']
        assert len(tiled) == 256 and {r[4] for r in tiled} == set(range(128))
        actual = {(r[4], r[6], r[7], r[-1]) for r in links if r[2] == 'Weathering'}
        assert {(0,5,3145,'8x8x1'),(3,5,3146,'16x16x1'),(4,5,3147,'8x8x1'),
                (5,5,3148,'8x8x1'),(2,0,303,'-'),(2,1,6977,'-')} <= actual
        code = reset_code(data)
        for pc, words in {
            4:(0xd7460005,0x04050606), 12:(0xd7460004,0x04010605),
            0x44:(0xe0781000,0x80020006),0x5c:(0xf4241a84,0xfa000044),
            0x70:(0xbf070780,),0xa4:(0x7d8202f9,0x06068404),0xac:(0x7d820105,),
            0xd0:(0xf0200108,0x80020204),0xdc:(0xd5690002,0x00020807),
            0xe4:(0x34020286,),0xe8:(0xd5690002,0x00020b02),0xf0:(0xd5690000,0x00020101),
            0xf8:(0x7da20102,),0x110:(0xe0702000,0x80000002),
        }.items():
            assert struct.unpack_from('<'+'I'*len(words), code, pc) == words, hex(pc)

    report = (target / 'rendermap/menu-x1/report/boundary-hits.tsv').read_text().splitlines()
    assert all(v in report[i-1] for i,v in [(515,'0315DEDD'),(556,'0633B0F7'),(557,'0633C15E'),(558,'0633CA6E')])
    assert all(f'0633B760@{site}' in report[i-1] for i, site in enumerate(ret_sites, 560))

    with (target / 'census/r30-gates-w3.tsv').open(encoding='utf-8', newline='') as f:
        old = csv.DictReader(f, delimiter='\t')
        rows = list(old)
        cols = old.fieldnames
    assert cols is not None
    for row in rows:
        row['pkg'] = 'x6'
        site = row['site_elf'].upper()
        if site == '0315DED9':
            row['note'] += ' R31 records all three outputs; exact flags subresource, extent/constants, queue join and installation remain open.'
        elif site in {'0633AF55','0633B0F3','0633BFE2','0633C15A','0633C3E5','0633C595','0633D99A','0633D9EF'}:
            row['note'] += ' R31 has a recipe cache/recording path, not installed. Verify merged lowerer and supply the reflected bindings/state/joins.'
        elif site in {'0633C8E8','0633CA6A','0633CB02'}:
            row['note'] += ' R31 orchestrates the prebuilt generator and list/args barriers; live aliases and next binder remain unverified.'
    extra = [
        ('041EB161', 'Weathering tile list allocation', 'native', 'startup_row180_ph_g3.rs', 'C09 typed-grid bank', 'ELF factory count=tilesX*tilesY*64, stride=4', 'closed', 'Stock factory routed to the existing C09 native root; reset clears a proper subset.'),
        ('041EB18F', 'Weathering tile list raw UAV alias', 'native', 'startup_row180_ph_g3.rs', 'C09 raw alias', 'ELF alias descriptor {0,-1,0}', 'closed', 'Shared root, full subrange; live use joins at 0315DED9 and 0633CA6A remain open.'),
        ('041EAFFC', 'Weathering scalar tile grid publication', 'stock-safe', 'stock', 'active TLS branch', 'ELF 041EAFF6..041EB009; consumers 0315DEB0 and 0633CA42', 'closed', 'CPU-only tile dimensions; do not infer equality with SRT pixel extent in an unrelated frame.'),
        ('0633D9A1', 'Weathering tiling recipe/bin arithmetic', 'stock-safe', 'stock', 'bank half from SIL bit 0; bin EDX+ECX', 'ELF 0633D9A1..0633D9E5 + 64 original calls', 'closed', 'Original nonmonotone order preserved in TILED_ORDER.'),
    ]
    for site, func, kind, owner, cond, evidence, status, note in extra:
        rows.append(dict(zip(cols, ('x6','C09 / Weathering',site,func,kind,owner,cond,evidence,'static',status,note), strict=True)))
    output = target / 'census/r31-gates-x6.tsv'
    with output.open('w', encoding='utf-8', newline='') as f:
        out = csv.DictWriter(f, fieldnames=cols, delimiter='\t', lineterminator='\n')
        out.writeheader()
        out.writerows(rows)
    with output.open(encoding='utf-8', newline='') as f:
        assert list(csv.DictReader(f, delimiter='\t')) == rows
    queue = target / 'ida-queue-r31-x6.json'
    payload = {'pkg': 'x6', 'db': '_decomp/ps5-retail/retail.i64',
               'note': 'Proposals only. Preserve existing names and add repeatable comments.',
               'items': proposals}
    queue.write_text(json.dumps(payload, indent=2)+'\n', encoding='utf-8')
    assert json.loads(queue.read_text(encoding='utf-8')) == payload
    print(f'{len(links)} FXDB links, {len(bins)} matched stock bins, {len(rows)} gate rows: {Counter((r["kind"], r["fix_status"]) for r in rows)}; {len(proposals)} IDA proposals')


if __name__ == '__main__':
    main()
