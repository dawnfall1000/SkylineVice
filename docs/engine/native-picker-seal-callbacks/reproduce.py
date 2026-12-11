"""Read-only original-ELF callback evidence collector; not a runtime test.

Run from this worktree with py -3.12. Writes only adjacent evidence.json.
No executable ingress census, title execution, IDA mutation or hook installation.
"""
from pathlib import Path
import argparse
import bisect
import csv
import hashlib
import importlib.util
import json
import struct
from typing import Any

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
BASELINE = 'bb9d7abb3da0e0c36dca7379442c62ce38d06f5b'
PROXY_VPTRS = '''0A1B81E8 0A1B8388 0A1B8540 0A1B86D8 0A1B8878
0A1B8A18 0A1B8BB8 0A1B8D58 0A1B8F18 0A1B90B8 0A1B9258 0A1B93F8
0A1B9C68 0A34C720 0A34C8C0 0A34CA60 0A34CC00 0A34D1F0 0A34D3D0
0A34D5B0 0A34D778 0A34D958 0A34DB18 0A38B988 0A38BB28 0A38BCE8
0A38BEA8 0A38C068 0A38C228 0A38C3E8 0A38C5A8 0A38C768 0A38C928'''.split()
DRAWABLE_VPTRS = '0A3DBD88 0A3DBE08 0A3DBE88 0A3DBF08 0A3DBF88'.split()
# Inherited candidate address points, NOT all RELA cells minus guessed offsets.
# Actual constructor-reference support is recorded separately in the output.
ENTITY_VPTRS = '''0A147580 0A15C0B0 0A1C3030 0A1C3370 0A1C37B0 0A1C3AC0
0A1C3DD0 0A1C41E0 0A38D858 0A38DCF8 0A38E198 0A38E638 0A38EAF8
0A38EF98 0A38F458 0A38F918 0A38FDD8 0A284FB0 0A2852C0'''.split()
CORE = '''01EB3210 01EB2ED0 0036E3F0 014A8520 0385A1C0 005D0100
003A4CA0 00365050 003651F0 00365190 0154EE00 0820A170 08217AE0
016E9A90 016E9B20 046F5890 00011550 000012D0 044960C0 0197CD80
000DB310 014563B0 014A8CF0 003DBED0 01625D30 06342050
00011450 003975A0 02D50780 03238940 00001050 00001000
0847E1B0 00E8C1F0 00C0CED0 00FE6760 00FE65A0
06457910 064579D0 01914620 01963020 06221690 06239980 0645C4D0'''.split()
CONSTRUCTORS = '''0117B9F0 01180F50 01494B80 01493920 00AA6790 00AA7C90
00AA07E0 03FB9710 0198FEC0 04688780 036DB4F0 00879890
00CFAA60 027BC2E0 00CD7EC0 00CDA560 00CDB5F0 05708BA0
00CDAFD0 01A33610 027B7710 00CD9B60 02ADC5D0 02C26D90'''.split()
SITES = '''01EB3235 01EB338C 01EB3589 01EB35A4 01EB35C9
01EB3890 01EB38A7 01EB38BF 01EB38DA 01EB35ED 01EB34D8 01EB34DD
01EB34EE 01EB3502 0036E422 0036E4AA 0036E4BA 0036E4CA 0036E4D1
0036E765 0036E7B2 0036E7E7 0036E80B 0036E84A
01EB3042 01EB307E 01EB3085 01EB30B4 01EB30F0 01EB30F7
01EB31B4 03FB9717 03FB9732 03FB9A4E 0198FEDE
011812D6 011812E4 011812EF 0117BDDE 01180DC4 00AA67B0
0145618B 014561FC 02B95184 029A40B1 02D43ADA 004F7680
0162576E 0162579A 0034734E 06342450 016260EA
0820A2FD 01494B98 01494E02 0117D5EA 0117D64E
00AA2FE3 00AA80D3 0036E56D 0036E577 0036E57D 0036E6B8
01180DBA 011812CD 02C27F72 02C27F93 036E071F 036E072B
01EB3289 0472C85A 00E8C5E9 00E8C6CC
01EB33A3 01EB384D 01EB3861 01EB3867 06457944 064579BF
062217FE 0623AAA4 0645C6DC 0196336C 042AC8CE 042C2E69'''.split()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--source-root', default='D:/SkylineVice')
    args = parser.parse_args()
    source = Path(args.source_root)
    spec = importlib.util.spec_from_file_location('picker_original', REPO/'tools/census/r52_u4/elf.py')
    assert spec is not None and spec.loader is not None
    e = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(e)
    assert hashlib.sha256(e.m).hexdigest() == SHA
    eh = next(p for p in e.PH if p[0] == 0x6474E550)
    va, off = eh[3], eh[2]
    assert e.m[off:off+4] == b'\x01\x1b\x03\x3b'
    ends = {}
    for i in range(struct.unpack_from('<I', e.m, off+8)[0]):
        pc, rel = struct.unpack_from('<ii', e.m, off+12+8*i)
        fde, start = va+rel, va+pc
        begin, size = struct.unpack('<iI', e.read(fde+8, 8))
        assert fde+8+begin == start
        ends[start] = start+size
    starts = sorted(ends)
    cache = {}

    def containing(site):
        a = starts[bisect.bisect_right(starts, site)-1]
        assert a <= site < ends[a], hex(site)
        return a

    def decoded(site):
        a = containing(site)
        if a not in cache:
            cache[a] = list(e.cs.disasm(e.read(a, ends[a]-a), a))
        return a, cache[a]

    def span(site, before=3, after=7):
        a, ins = decoded(site)
        idx = next((i for i, x in enumerate(ins) if x.address == site), None)
        assert idx is not None, f'not instruction boundary: {site:08X}'
        sel = ins[max(0, idx-before):idx+after+1]
        lo, hi = sel[0].address, sel[-1].address+sel[-1].size
        return dict(site=f'{site:08X}', fde_start=f'{a:08X}', fde_end=f'{ends[a]:08X}',
                    start=f'{lo:08X}', end=f'{hi:08X}', bytes=e.read(lo, hi-lo).hex(),
                    instructions=[e.fmt(x) for x in sel])

    def exact(site):
        _, ins = decoded(site)
        return next(x for x in ins if x.address == site)

    # Narrow semantic checks, not a proof of arbitrary indirect receiver coverage.
    assert exact(0x36E56D).op_str == 'rax, qword ptr [rcx + 0x240]'
    assert exact(0x36E577).mnemonic == 'jne' and exact(0x36E577).operands[0].imm == 0x36E804
    assert exact(0x36E57D).op_str == 'rax, qword ptr [rcx + 0x238]'
    assert exact(0x36E6B8).mnemonic == 'jne' and exact(0x36E6B8).operands[0].imm == 0x36E843
    assert exact(0x36E80B).op_str == exact(0x36E84A).op_str == 'rax'
    for site in [0x1EB3589, 0x1EB35A4, 0x1EB3890, 0x1EB38A7, 0x1EB38BF, 0x1EB38DA]:
        assert exact(site).mnemonic == 'call' and exact(site).op_str == 'qword ptr [rax + 0x48]'
    assert exact(0x1EB35C9).op_str == 'qword ptr [rax + 0x60]'
    for acquire, release in [(0x1EB3042, 0x1EB3085), (0x1EB30B4, 0x1EB30F7)]:
        assert exact(acquire).operands[0].imm == 0x8F66530
        assert exact(release).operands[0].imm == 0x8F66540
        _, ins = decoded(acquire)
        assert not any(x.mnemonic == 'call' and acquire < x.address < release for x in ins)

    # Retain exact original RELA records, not only helper-resolved qwords.
    relocations = {}
    rela_tables = []
    for kind, addr_tag, size_tag in [('dynamic', 7, 8), ('plt', 23, 2)]:
        rva, size = e._tags.get(addr_tag, 0), e._tags.get(size_tag, 0)
        if not rva or not size:
            continue
        roff = e.va2o(rva)
        rela_tables.append(dict(kind=kind, va=f'{rva:08X}', size=size,
                               sha256=hashlib.sha256(e.read(rva, size)).hexdigest()))
        for i in range(size//24):
            target, info, addend = struct.unpack_from('<QQq', e.m, roff+24*i)
            relocations.setdefault(target, []).append(dict(table=kind, index=i,
                cell=f'{target:08X}', info=f'{info:016X}', type=info & 0xFFFFFFFF,
                symbol=info >> 32, addend=f'{addend & ((1<<64)-1):08X}'))

    def cell(va):
        return dict(cell=f'{va:08X}', raw=e.read(va, 8).hex(), resolved=f'{e.q(va) or 0:08X}',
                    rela=relocations.get(va, []))

    functions = set(int(x, 16) for x in CORE)
    tables = []
    for family, values, offsets in [('drawable', DRAWABLE_VPTRS, [0, 8, 0x48]),
                                    ('proxy', PROXY_VPTRS, [0, 8, 0x60]),
                                    ('entity_bounds', ENTITY_VPTRS, [0, 8, 0x238, 0x240])]:
        for text in values:
            base = int(text, 16)
            row: dict[str, Any] = dict(family=family, address_point=text, slots=[])
            for offset in offsets:
                c = cell(base+offset)
                c['offset'] = f'{offset:X}'
                assert any(r['type'] == 8 for r in c['rela']), c
                row['slots'].append(c)
                target = e.q(base+offset)
                if offset in (0x48, 0x60, 0x238, 0x240):
                    functions.add(target)
            tables.append(row)
    guard_cells = [cell(x) for x in [0xA60CFD0, 0xA60CFD8, 0xA390900, 0xA390980,
                                    0xA390A40, 0xA390AC0, 0xA1BAE28, 0xA1BAE30]]
    assert e.q(0xA1BAE28) == e.q(0xA1BAE30) == 0x11550
    assert e.q(0xA3DBDD0) == 0x197CD80
    assert e.q(0xA3DBE50) == 0xDB310
    all_sites = sorted(set(int(x, 16) for x in SITES))
    functions.update(containing(x) for x in all_sites)
    constructor_owners = {containing(int(x, 16)) for x in CONSTRUCTORS}
    functions.update(constructor_owners)
    result: dict[str, Any] = dict(kind='static-picker-callback-checkpoint', baseline=BASELINE,
                  runtime='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542', elf_sha256=SHA,
                  runtime_observed=False, installed=False, canonical_names_applied=False,
                  completed_ingress_reentrancy_closed=False,
                  deadlock_safe_capture_schedule_closed=False,
                  all_selected_receivers_closed=False, production_borrow_issuer_exists=False,
                  reset_and_bounds_scopes_separable=True,
                  phase_query_slots_for_published_constructor_closed=True,
                  phase_queue_owner_all_lifecycle_identity_closed=False,
                  request_queue_linearization_specified=True,
                  completed_ingress_linearization_specified=False,
                  picker_camera_epoch_closed=False,
                  guard_virtual_choices_in_01EB2ED0_closed=True,
                  normalized_lf_extractor_sha256=hashlib.sha256(Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest(),
                  rela_tables=rela_tables, tables=tables, guard_cells=guard_cells,
                  diagnostic_marker=dict(va='0A3E9C98', bytes=e.read(0xA3E9C98, 8).hex(),
                                         rela=relocations.get(0xA3E9C98, [])),
                  spans=[span(x) for x in all_sites], functions=[], sources=[], missing_sources=[],
                  constructor_references=[], unresolved=[])
    camera: dict[str, Any] = dict(
        value=dict(va='0A91990C', original_bytes=e.read(0xA91990C, 4).hex()),
        phase_slots=[cell(0xA1BAE00+x) for x in [0x50, 0x58, 0xB0, 0xB8]],
        phase_metadata=dict(start='0A1BADE7', bytes=e.read(0xA1BAE00-0x19, 0x19).hex()),
        lower_bound=dict(va='09C7B794', bytes=e.read(0x9C7B794, 4).hex()),
        reset=dict(site='064579BF', exact_bits='41F00000'),
        activation_incoming=[], direct_camera_hook_edges=[],
        callback_registration_references=[span(0x42AC8CE, 5, 24), span(0x42C2E69, 5, 24)],
        limit='request count resets do not consume camera max; callback task-order/issuer exclusion remains unproved')
    result['picker_camera_epoch'] = camera
    assert e.q(0xA1BAEB8) == 0x6457910
    assert e.q(0xA1BAEB0) == 0x11550
    for label, target in [('activation_incoming', 0x1963020), ('direct_camera_hook_edges', 0x6457910)]:
        for site, call in e.calls_to(target):
            x = exact(site)
            assert x.mnemonic == ('call' if call else 'jmp') and x.operands[0].imm == target
            camera[label].append(dict(site=f'{site:08X}', call=call,
                bytes=bytes(x.bytes).hex(), owner=f'{containing(site):08X}'))
    assert [r['site'] for r in camera['activation_incoming']] == ['062217FE', '0623AAA4']
    assert camera['direct_camera_hook_edges'] == []
    assert struct.unpack('<f', e.read(0x9C7B794, 4))[0] == 30.0
    assert exact(0x196336C).op_str == 'qword ptr [rax + 0xb8]'
    assert exact(0x64579BF).op_str.endswith(', 0x41f00000')
    assert exact(0x62217CB).mnemonic == 'je' and exact(0x62217CB).operands[0].imm == 0x62219D0
    assert exact(0x623AA7C).mnemonic == 'jne' and exact(0x623AA7C).operands[0].imm == 0x623AC71
    vptr_set = {int(x, 16) for x in DRAWABLE_VPTRS+PROXY_VPTRS+ENTITY_VPTRS}
    vptr_set.update([0xA1BAE00, 0xA60CFD0, 0xA60CFD8])
    from capstone.x86_const import X86_OP_MEM, X86_REG_RIP, X86_OP_IMM
    _, snapshot_ins = decoded(0x36E3F0)
    assert not any(op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP
                   and x.address+x.size+op.mem.disp == 0xA91990C
                   for x in snapshot_ins for op in x.operands)
    for a in sorted(functions):
        _, ins = decoded(a)
        assert containing(a) == a
        raw = e.read(a, ends[a]-a)
        row = dict(va=f'{a:08X}', end=f'{ends[a]:08X}', size=len(raw),
                   sha256=hashlib.sha256(raw).hexdigest(), decoded_end=f'{ins[-1].address+ins[-1].size:08X}',
                   full_decode=ins[-1].address+ins[-1].size == ends[a])
        row['control_transfers'] = [dict(site=f'{x.address:08X}', bytes=bytes(x.bytes).hex(),
             mnemonic=x.mnemonic, operand=x.op_str,
             direct_target=f'{x.operands[0].imm:08X}' if x.operands and x.operands[0].type == X86_OP_IMM else None)
             for x in ins if x.mnemonic == 'call' or x.mnemonic == 'jmp']
        if len(raw) <= 32768:
            row.update(bytes=raw.hex(), instructions=[e.fmt(x) for x in ins])
        else:
            row['limit'] = 'large constructor/publication FDE hash and transfer list only; selected spans below'
        if a in constructor_owners:
            for i, x in enumerate(ins):
                for op in x.operands:
                    if op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP:
                        target = x.address+x.size+op.mem.disp
                        if target in vptr_set:
                            r = span(x.address, 2, 12)
                            r.update(referenced_address=f'{target:08X}',
                                     status='original reference; prove following destination store before calling constructor')
                            result['constructor_references'].append(r)
        result['functions'].append(row)
        text = f'{a:08X}'
        p = source/'target/pseudoc'/text[:2]/(text+'.c')
        if p.exists():
            data = p.read_bytes()
            result['sources'].append(dict(path=str(p.relative_to(source)),
                sha256=hashlib.sha256(data).hexdigest(), lines=len(data.splitlines())))
        else:
            result['missing_sources'].append(str(p.relative_to(source)))
    for row in result['tables']:
        refs = [r['site'] for r in result['constructor_references']
                if r['referenced_address'] == row['address_point']]
        row['constructor_reference_sites'] = refs
        row['provenance'] = 'original-reference-retained-not-final-store-proof' if refs else 'inherited-prior-map-only'
    boundary = source/'target/wk-r71-kytybound/boundary.tsv'
    raw_boundary = boundary.read_bytes()
    result['provider_census'] = dict(path=str(boundary.relative_to(source)),
        raw_sha256=hashlib.sha256(raw_boundary).hexdigest(),
        scope='existing static provider census, not observation of loaded runtime modules',
        rows=[line for line in raw_boundary.decode('utf-8').splitlines()
              if any('\t'+name+'\t' in line for name in ['__cxa_guard_acquire', '__cxa_guard_release',
                                                          'sceKernelWaitSema', 'sceKernelCreateSema'])])
    result['unresolved'] = [
        dict(id='U1', frontier='ingress entity -> actual constructor vptr -> +240; bounds-list producer -> actual constructor vptr -> +238/+240',
             reason='known nineteen entity tables are not complete selection proof for every ingress/list producer'),
        dict(id='U2', frontier='selected allocator TLS/fallback +0/+30/+D0/+10 and cxa guard provider',
             reason='0385A1C0 is post-reset; pre-reset014A8520 only has CAS fast path and diagnostic exhaustion locking; executing-base guard implementation must be joined'),
        dict(id='U3', frontier='all same-thread ingress/snapshot recursion and cross-thread source admission order',
             reason='U1/U2 prevent global non-reentry/nonblocking certificate; recursive mutex alone invalid'),
        dict(id='U4', frontier='D03D868 secondary publication/reset0472C85A versus BED1A50 constructor publication',
             reason='normal constructor aliases are proved, not all-lifecycle identity or reset exclusion'),
        dict(id='U5', frontier='A91990C ingress CAS versus phase+B8 camera read/reset, activation task registration ordering',
             reason='snapshot+90 copies/reset request queues only; no full ingress or camera epoch issuer is certified')]
    result['documents'] = []
    for name in ['README.md', 'contracts.tsv', 'names.tsv']:
        data = (HERE/name).read_bytes().replace(b'\r\n', b'\n')
        result['documents'].append(dict(path=name, normalized_lf_sha256=hashlib.sha256(data).hexdigest()))
    for name, width in [('contracts.tsv', 10), ('names.tsv', 4)]:
        with (HERE/name).open(encoding='utf-8', newline='') as f:
            rows = list(csv.reader(f, delimiter='\t'))
        assert all(len(row) == width for row in rows), name
        result['documents'].append(dict(path=name, data_rows=len(rows)-1, schema_width=width))
    assert all(row['full_decode'] for row in result['functions'])
    assert result['diagnostic_marker']['bytes'] == '0000000000000000'
    assert result['diagnostic_marker']['rela'] == []
    result['counts'] = dict(functions=len(result['functions']), sources=len(result['sources']),
        missing_sources=len(result['missing_sources']), tables=len(tables), spans=len(result['spans']),
        constructor_references=len(result['constructor_references']))
    (HERE/'evidence.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result['counts'], indent=2))
    print('static extraction verified; production/reentrancy gates remain false')


if __name__ == '__main__':
    main()
