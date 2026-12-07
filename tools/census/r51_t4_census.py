#!/usr/bin/env python3
"""CPU-only r51-t4 receipts: stock windows, NGG stage inventory, IDA queue."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct
import subprocess

# ELF VAs. Keep native cut before V#/SRT construction; AGC draw is a sink, not the cut.
SITES = (
    (0x08C818D2, '448ba9d49a0100', 'ReadRetailInteriorMapDrawItemCount',
     'Nonzero render count, then 0x40-stride ordered records from [settings+0x19ad8].',
     'Interior map producer', 'Record [rcx+0x19ad4], [rcx+0x19ad8], and selector written immediately above (BL).'),
    (0x08C81EA1, 'e8da0e6af7', 'DrawRetailInteriorMapPrimaryDrawable',
     '[map record+0] is nonnull; same stack transform for the optional second drawable.',
     'Interior map draw read', 'Record RDI drawable, RDX transform, R8D LOD, and entry caller; capture the actual selected stage pair downstream.'),
    (0x08C81ECC, 'e8af0e6af7', 'DrawRetailInteriorMapSecondaryDrawable',
     '[map record+8] is nonnull; follows first draw at 08C81EA1 if that one was enabled.',
     'Interior map draw read', 'Record RDI drawable, RDX transform, and selected geometry/material after 00322D80.'),
    (0x08C7EAFA, 'e881426af7', 'DrawRetailExteriorMapDrawableCandidate',
     'Exterior selector load 08C7E1C9 and branch gates precede model draw; exact pass not witnessed.',
     'Exterior map draw read', 'Record RDI drawable, RDX transform, R8D LOD plus selector at 08C7E1C9/CTX+0x125d2.'),
    (0x00312AA2, '488b4640', 'ReadRetailGeometryMeshletWrapper',
     'Draw variant 4/5, [geom+0x40] nonnull, selected effect layout byte != FF.',
     'Geometry meshlet dispatch setup', '00312AA2 RSI=geometry, RCX=selector; [geom+0x40] carries wrapper with +8&0x7fff; TLS-0x10d3 splits dispatch and sizing. Need native selection/culling and indirect retirement before arming.'),
    (0x00313128, '4c8b6028', 'ReadRetailMeshletIndexBindingForPreparedDispatch',
     'Reached only after dispatch setup and binding the source vertex span at 003130ED.',
     'Meshlet index descriptor boundary', 'RAX=index object, [rax+0x28] legacy binding; use mounted geometry identity upstream, not this console binding.'),
    (0x0031CD7E, 'e88d5cffff', 'PrepareRetailModelMeshletDrawSelection',
     'Mode 4 renderer path; optional TLS chooser can supply mode or veto; result 0x10 suppresses following draw.',
     'Model-to-meshlet candidate cut', 'RDI effect/material owner and RSI geometry still carry engine meaning. Preserve selector and criteria, callback failure and 0x10 branch.'),
    (0x0009D62D, 'e81ebbec08', 'RecordRetailSelectedModelIndirectDraw',
     'context+0x49068 & 0xE0000000; branch from 0009D622 skips command otherwise.',
     'AGC indirect draw sink', '0009D602 sets indirect base from owner+0x18. ESI=ordered arg ordinal*32; stock sink is after culling publication and descriptor binding.'),
)


def rows(path):
    with path.open(encoding='utf-8-sig', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def write(path, fields, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=fields, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(data)


def elf_text(data):
    assert data[:6] == b'\x7fELF\x02\x01'
    phoff = struct.unpack_from('<Q', data, 32)[0]
    stride, count = struct.unpack_from('<HH', data, 54)
    for i in range(count):
        kind, flags, offset, va, _, size, _, _ = struct.unpack_from('<IIQQQQQQ', data, phoff + i * stride)
        if kind == 1 and flags & 1 and va == 0:
            return memoryview(data)[offset:offset+size]
    raise ValueError('no ELF text')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--root', type=Path, default=Path('D:/SkylineVice'))
    p.add_argument('--validator', type=Path, required=True)
    a = p.parse_args()
    root = a.root
    dst, work = root/'target', root/'target/wk-r51-t4'
    by = lambda r: (r['key'], r['ordinal'])
    topo = {by(r): r for r in rows(dst/'wk-r49-p5/topology-stages.tsv')}
    abi = {by(r): r for r in rows(work/'output-abi.tsv')}
    tested = {by(r): r for r in rows(work/'lower-report.tsv')}
    old = {by(r): r for r in rows(dst/'shader-cache/r49/lower-report.tsv') if by(r) in topo}
    assert topo.keys() == abi.keys() == tested.keys() == old.keys() and len(topo) == 78
    ledger, validated = [], 0
    for k, r in topo.items():
        assert tested[k]['lower'] == old[k]['lower'] and tested[k]['decode'] == old[k]['decode']
        result, msg = abi[k]['output_abi'], abi[k]['data']
        if result == 'output-only':
            subprocess.run([a.validator.resolve(), '--target-env', 'vulkan1.2', work/'output-abi'/f'{k[0]}.spv'], check=True)
            validated += 1
        body = 'open'
        if r['ordinal'] in {'28', '31'}:
            subprocess.run([a.validator.resolve(), '--target-env', 'vulkan1.2', work/'cascade'/f"cascade-{r['ordinal']}.spv"], check=True)
            body = 'position-transform-only'
        ledger.append(r | {'output_abi': result, 'detail': msg, 'material_body': body, 'native_draw': 'open'})
    write(work/'stage-disposition.tsv', ledger[0].keys(), ledger)

    import pefile
    ps = [pefile.PE(str(dst / x / 'retail.exe'), fast_load=True) for x in ('ps5-boot-current', 'wk-integ-r21')]
    elf = (root/'_decomp/ps5-retail/eboot.elf').read_bytes()
    text = elf_text(elf)
    gates, queue = [], []
    for addr, code, name, condition, function, note in SITES:
        expect = bytes.fromhex(code)
        n = len(expect)
        assert text[addr:addr+n] == expect, (name, addr)
        pe = [p.get_data(addr + 0x10000, n).hex() for p in ps]
        receipt = f'ELF {code}; baseline PE {pe[0]}; staged r21 PE {pe[1]}'
        gates.append(dict(pkg='t4', root='retail model meshlet path', site_elf=f'{addr:08X}',
                          function=function, kind='uncovered', owner='meshlet draw (not installed)',
                          condition=condition, stock_evidence=receipt, observed_or_static='static',
                          fix_status='open', note=f'{note} Menu reachability not established.'))
        queue.append(dict(elf_va=f'0x{addr:08X}', name=name, expected_elf_head_hex=code,
                          comment=f'Static r51-t4. {description(condition, note)} {receipt}. No title draw observed.'))
    write(dst/'census/r51-gates-t4.tsv', gates[0].keys(), gates)
    h = hashlib.sha256(elf).hexdigest()
    (dst/'ida-queue-r51-t4.json').write_text(json.dumps({'package':'r51-t4','note':f'PS5 retail ELF sha256 {h}', 'items':queue}, indent=2)+'\n', encoding='utf-8')
    print(f'{len(ledger)} scoped stages compared to r49; {validated} output ABIs and 2 cascade bodies validated; {len(gates)} ELF/PE windows checked')


def description(condition, note):
    return ' '.join((condition, note))


if __name__ == '__main__':
    main()
