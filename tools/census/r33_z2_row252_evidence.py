"""Offline evidence for z2: original drain bytes, emitted bridge, and first stock drain.

Does not start the title, a fixture or a debugger. The stock report contains
texture-bind exits, not a complete list of native-build scratch rows/views.
"""

import argparse
import collections
import csv
import json
from pathlib import Path
import struct
import sys

import pefile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools' / 'title-startup'))
from installers.sched import attach_ps5_row252_placement as placement
from installers.sched.attach_ps5_row188_189 import _RESTORE, _SAVE


SITES = {
    0x0449D8F5: ('QueueRetailTransientPlacementJob', 'Posts 0472CCC0; not synchronous execution of the drain.'),
    0x0472CCF1: ('CallRetailTransientSlotDrain', 'After the 05309A00 renderer handoff, stock CPU scope and 3->0 completion stay intact.'),
    0x0852FE83: ('SkipEmptyRetailTransientPhysicalSlot', 'Tests physical count; empty slots skip all three stock lists.'),
    0x0852FEF2: ('CallRetailTransientSlotPlacement', 'Original planner call. Native receives slot/scratch/count; status 1 rejoins 08530BC3 without guest descriptor writes.'),
    0x08530656: ('SelectRetailVolumeSampledViewLayerCount', 'Backing dimension 3 uses one view array layer; backing +3C remains volume depth.'),
    0x08530A58: ('SelectRetailVolumeList10ViewLayerCount', 'List10 twin of 08530656; array count not volume depth.'),
    0x08530B8E: ('BuildRetailDeferredDepthAttachment', 'Ordinary F18 recipe: mip/layer/count plus depth/stencil read-only flags; bit-7 compound path is separate.'),
    0x08530B9E: ('BuildRetailDeferredColorAttachment', 'F18 color recipe: mip, base layer, count; format 0 keeps the backing route.'),
    0x08530BB4: ('BuildRetailDeferredCompoundDepth', 'F18 bit 7 selects 01BC9F70 with a nonnull existing record; its 08531810 branch is not ordinary F18.'),
    0x08530BEA: ('PublishRetailTransientPlacementMode', 'Stock ready byte set only after all accepted slots and native view-list finish.'),
    0x085311BE: ('BindRetailTransientTextureBacking', 'menu-x1 first planner bind at producer-first-hit row 247. Bind exits expose initialized backing shape, not original scratch membership for the native run.'),
}


def elf_reader(data):
    phoff, = struct.unpack_from('<Q', data, 0x20)
    phsize, phcount = struct.unpack_from('<HH', data, 0x36)
    loads = []
    for i in range(phcount):
        kind, _, offset, va, _, length = struct.unpack_from('<IIQQQQ', data, phoff + i * phsize)
        if kind == 1:
            loads.append((va, offset, length))

    def read(va, length):
        for start, offset, size in loads:
            if start <= va and va + length <= start + size:
                at = offset + va - start
                return data[at:at + length]
        raise ValueError(f'not a file-backed ELF address: {va:08X}')
    return read


def rel32(code, disp):
    return disp + 4 + struct.unpack_from('<i', code, disp)[0]


def check_bytes(repo, out, pe_path):
    from capstone import Cs, CS_ARCH_X86, CS_MODE_64

    read_elf = elf_reader((repo / '_decomp/ps5-retail/eboot.elf').read_bytes())
    pe = pefile.PE(str(pe_path), fast_load=True)
    if pe.get_data(0x0853fef2, 1) == b'\xe9':
        # A previous staged PE is still useful if the stock baseline was
        # pruned. Verify its live placement jump/marshal/continuation, then
        # emit current code independently using the original ELF windows.
        thunk_site = 0x0853fef2 + rel32(pe.get_data(0x0853fef2, 5), 1)
        live = pe.get_data(thunk_site, 0x400)
        body = len(_SAVE)
        assert live[body:body + 9] == bytes.fromhex('4889d14889f24889fe')
        assert live[body + 25:body + 30] == bytes.fromhex('83f8010f84')
        rejoin = rel32(live, body + 30) + len(_RESTORE)
        assert live[rejoin] == 0xe9 and thunk_site + rel32(live, rejoin + 1) == 0x08540bc3
        read_original = lambda rva, n: read_elf(rva - 0x10000, n)
    else:
        read_original = pe.get_data

    for va, hex_bytes in (*placement.CUTS, *placement.ANCHORS):
        stock = bytes.fromhex(hex_bytes)
        assert read_elf(va, len(stock)) == stock, f'ELF {va:08X}'
        assert read_original(va + 0x10000, len(stock)) == stock, f'baseline {va:08X}'

    code, sites = bytearray(), []
    thunk = 0x10000000
    iat = 0x10020000
    placement.install_row252_placement(code, thunk, lambda _: iat,
                                      lambda *args: sites.append(args), read_original)
    assert len(sites) == 2 and sites[0][2] == thunk
    body = len(_SAVE)
    assert body == 0xc1 and len(_RESTORE) == 0xb6  # mirrored by the CDB JS witness
    assert code[body:body + 9] == bytes.fromhex('4889d14889f24889fe')
    assert thunk + rel32(code, body + 12) == 0  # LEA rdi, mapped image base
    assert thunk + rel32(code, body + 21) == iat
    assert code[body + 25:body + 30] == bytes.fromhex('83f8010f84')
    assert code[body + 34:body + 39] == bytes.fromhex('83f8030f85')
    success = rel32(code, body + 30)
    assert code[success - 4:success] == bytes.fromhex('cd410f0b')
    rejoin = success + len(_RESTORE)
    assert code[rejoin] == 0xe9 and thunk + rel32(code, rejoin + 1) == 0x08540bc3
    reject = rel32(code, body + 39)
    assert code[reject + len(_RESTORE):reject + len(_RESTORE) + 2] == b'\x0f\x0b'
    print(f'{len(placement.CUTS) + len(placement.ANCHORS)} ELF windows; {pe_path.name} and emitted status branches/rejoin verified')

    md = Cs(CS_ARCH_X86, CS_MODE_64)
    items = []
    for va, (name, comment) in SITES.items():
        insn = next(md.disasm(read_elf(va, 15), va, count=1))
        assert insn.address == va
        items.append({'va': f'0x{va:08X}', 'name': name,
                      'expected_hex': insn.bytes.hex(), 'comment': comment})
    (out / 'ida-queue-r33-z2.json').write_text(
        json.dumps({'package': 'r33-z2', 'items': items}, indent=2) + '\n', encoding='utf-8')
    pe.close()


def stock_binds(report_rows, out):
    start = next(i for i, row in enumerate(report_rows, 2)
                 if row['elf_va'] == '08530C20' and row['phase'] == 'entry'
                 and '@0852FEF6' in row['entry_call_chain'])
    planner = report_rows[start - 2]
    stock = collections.Counter()
    count = 0
    path = out / 'census/r33-row252-stock-textures.tsv'
    with path.open('w', encoding='utf-8', newline='') as fp:
        writer = csv.writer(fp, delimiter='\t', lineterminator='\n')
        writer.writerow(['report_line', 'resource_id', 'backing_id', 'usage', 'format',
                         'width', 'height', 'third', 'dimension', 'samples', 'mips', 'alternate'])
        for i, row in enumerate(report_rows[start - 1:], start + 1):
            if row['tid'] != planner['tid']:
                continue
            if row['elf_va'] == '08530C20' or '@08530293' in row['entry_call_chain']:
                break  # Restrict to first planner invocation and its bind receipts.
            if row['phase'] != 'exit' or row['elf_va'] != '01BCC4E0' or '@085311C2' not in row['entry_call_chain']:
                continue
            b = bytes.fromhex(json.loads(row['raw_blobs'])['backing'])
            width, height, third = struct.unpack_from('<HHH', b, 0x38)
            usage, kind, backing_id = struct.unpack_from('<HHH', b, 0x0e)
            assert kind & 0x1f80 == 0x0980 and backing_id != 0
            dim, fmt, _, samples, mips = b[0x3e:0x43]
            writer.writerow([i, row['id'], f'{backing_id:04X}', f'{usage:03X}', f'{fmt:02X}',
                             width, height, third, dim, samples, mips, f'{b[0x4b]:02X}'])
            stock[dim] += 1
            count += 1
    assert count and stock[3]
    print(f'first stock planner line {start}, tid {planner["tid"]}: {count} texture bind exits, dimensions {dict(sorted(stock.items()))}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('repo', type=Path, help='retail inputs and the stock menu-x1 capture')
    parser.add_argument('--pe', type=Path, help='baseline or older staged retail.exe')
    parser.add_argument('--bytes-only', action='store_true', help='skip an archived stock report')
    args = parser.parse_args()
    out = args.repo / 'target'
    check_bytes(args.repo, out, args.pe or out / 'ps5-boot-current/retail.exe')
    if not args.bytes_only:
        report = out / 'rendermap/menu-x1/report/resource-records.tsv'
        with report.open(encoding='utf-8-sig', newline='') as fp:
            stock_binds(list(csv.DictReader(fp, delimiter='\t')), out)


if __name__ == '__main__':
    main()
