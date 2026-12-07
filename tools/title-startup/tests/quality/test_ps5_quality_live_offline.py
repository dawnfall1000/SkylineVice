"""Pure Python retail quality checks. No process launch, title, SDL or GPU."""
import argparse
import csv
import mmap
from pathlib import Path
import struct
import sys

import capstone
import pefile

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/title-startup'))
from gen_graphics_overlay_audit import CATALOG_HEADER, LIVE_HEADER, RetailElf
from installers.quality import attach_ps5_quality_live as q


def catalog(elf, copy):
    p = ROOT / 'crates/sv-quality/src/overlay/quality-knobs-overlay.tsv'
    data = list(csv.DictReader(p.open(encoding='utf-8'), delimiter='\t'))
    assert len(data) == len({row['key'] for row in data}) == 132
    assert list(data[0]) == CATALOG_HEADER + LIVE_HEADER
    if copy:
        assert p.read_text(encoding='utf-8') == copy.read_text(encoding='utf-8')
    assert [sum(bool(row[k]) for row in data) for k in ('base_override', 'pro_override')] == [74, 78]
    for row in data:
        assert None not in row.values()
        assert int(row['parser_pe_rva'], 16) == int(row['parser_elf_va'], 16) + 0x10000
        assert int(row['app_storage'].split('+')[1], 16) == 0xC18 + int(row['storage'].split('+')[1], 16)
        addr, rva, heads = (list(filter(None, row[k].split(';'))) for k in
                            ('apply_elf_va', 'apply_pe_rva', 'apply_head_bytes'))
        for a, b, head in zip(addr, rva, heads, strict=True):
            at = elf.file_offset(int(a, 16), 8, flags=1)
            assert int(a, 16) + 0x10000 == int(b, 16) and elf.data[at:at+8].hex() == head
        for reader in filter(None, row['reader_elf_va'].split(';')):
            elf.file_offset(int(reader, 16), 1, flags=1)
    admitted = {r['key']: r['live_choices'] for r in data if r['live_admission'] == 'Admitted'}
    assert admitted == {'advancedGraphics.treeQuality': '0|1|2|3',
                        'advancedGraphics.imposterQuality': '0|1|2|3',
                        'advancedGraphics.sharpenEnabled': '0|1'}
    print('132 TSV rows; 74 Base/78 Pro explicit values; admissions', admitted)


def anchors(elf):
    for address, expected in q.ANCHORS.items():
        window = bytes.fromhex(expected)
        at = elf.file_offset(address - 0x10000, len(window), flags=1)
        assert elf.data[at:at + len(window)] == window, hex(address)
    assert elf.relative[0x0A3D8398] == 0x017519B0
    assert q.APPLY_CALL + 5 == q.UPDATE_RETURN
    assert 0x03F83560 == q.UPDATE_RETURN + int.from_bytes(bytes.fromhex(q.ANCHORS[q.APPLY_CALL])[1:], 'little', signed=True)
    bad = lambda r, n: b'\x00' * n
    try:
        q.install(bytearray(), 0x11000000, 0x10000000, bad, None)
    except ValueError as exc:
        assert f'{q.GATE:#x}' in str(exc)
    else:
        raise AssertionError('mutated stock bytes were admitted')
    print('Retail updater stock byte windows and vtable relocation match; corruption rejected')


def installed(pe):
    def data(rva, size):
        return pe.get_data(rva, size)
    def detour(rva):
        opcode, displacement = struct.unpack('<Bi', data(rva, 5))
        assert opcode in (0xE8, 0xE9), hex(rva)
        return rva + 5 + displacement
    def until(rva, end, size):
        cs = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        cs.detail = True
        window = []
        for i in cs.disasm(data(rva, size), rva):
            window.append(i)
            if end(i):
                return window
        raise AssertionError(hex(rva))
    def rip(i):
        return [i.address + i.size + x.mem.disp for x in i.operands
                if x.type == capstone.x86.X86_OP_MEM and x.mem.base == capstone.x86.X86_REG_RIP]
    def embeds(window, address):
        return any(address in rip(i) for i in window)

    assert data(q.APPLY_CALL, 5).hex() == q.ANCHORS[q.APPLY_CALL]
    for site, phase, continuation in [(q.GATE, 0, q.GATE + 7), (q.UPDATE_RETURN, 1, q.CLEAR)]:
        ins = until(detour(site), lambda i: i.mnemonic == 'jmp', 96)
        assert [x.mnemonic for x in ins[:6]] == ['push', 'sub', 'mov', 'lea', 'mov', 'call']
        assert ins[0].op_str == 'rax' and ins[2].op_str == 'rsi, rbx' and rip(ins[3]) == [0]
        assert ins[4].operands[1].imm == phase
        assert ins[-2].mnemonic == ('cmp' if phase == 0 else 'pop')
        assert ins[-1].operands[0].imm == continuation
    # These are the affected r19 listener, ratio, mode and nested SDR guards.
    for site in [0x03F83CF2, 0x03F83DF6, 0x03F83CF7, 0x03F8126C]:
        ins = until(detour(site), lambda i: i.mnemonic == 'ud2', 220)
        assert embeds(ins, q.UPDATE_RETURN) and embeds(ins, q.HOLDER) and embeds(ins, q.VTABLE)
        parents = [target for i in ins for target in rip(i) if i.op_str.startswith('r10,')]
        assert parents.index(q.UPDATE_RETURN) < parents.index(q.HOLDER) < parents.index(q.VTABLE)
        assert ins[-2].mnemonic == 'int'
    print('Staged PE retains the exact stock CALL and rejoin; all four guards contain exact-return/holder/vptr checks')


def exports(pe, dll, baseline, *, r19):
    def names(p):
        return {s.name for s in pefile.PE(str(p)).DIRECTORY_ENTRY_EXPORT.symbols if s.name}
    new = names(dll)
    expected = {q.EXPORT, *(b'sv_input_remap_' + n for n in (
        b'reload', b'save', b'reset_all', b'version', b'overlay_open', b'scale_vibration', b'lightbar'))}
    if baseline:
        old = names(baseline)
        assert not old - new and new - old == expected, (sorted(old - new), sorted(new - old))
        print(f'{len(old)} r21 baseline exports -> {len(new)} names; +{len(expected)}, no removals')
    if r19:
        old = names(r19)
        inherited_add = {b'skylinevice_color_picker_admit', b'skylinevice_color_picker_pass',
                         b'skylinevice_ph_g4_c17_fence'}
        inherited_remove = {b'skylinevice_ph_g4_c17_buffers_active'}
        added = new - old
        input_exports = {name for name in added if name.startswith(b'sv_input_') and name not in expected}
        assert len(old) == 840 and len(input_exports) == 21
        assert old - new == inherited_remove and added == inherited_add | input_exports | expected
        print(f'{len(old)} r19 exports -> {len(new)} names: 21 input, 7 remap, 1 quality, inherited r21 +3/-1')
    imports = {s.name for d in pe.DIRECTORY_ENTRY_IMPORT if d.dll.lower() == b'skylinevice_arena.dll' for s in d.imports}
    assert q.EXPORT in imports and not imports - new, imports - new
    print(f'{len(imports)} arena imports resolve')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ('elf', 'catalog-copy', 'staged', 'dll', 'r21-dll', 'r19-dll'):
        p.add_argument('--' + name, type=Path, required=name == 'elf')
    args = p.parse_args()
    with args.elf.open('rb') as binary, mmap.mmap(binary.fileno(), 0, access=mmap.ACCESS_READ) as mm:
        elf = RetailElf(mm)
        catalog(elf, args.catalog_copy)
        anchors(elf)
    if args.staged:
        pe = pefile.PE(str(args.staged))
        installed(pe)
        if args.dll:
            exports(pe, args.dll, args.r21_dll, r19=args.r19_dll)


if __name__ == '__main__':
    main()
