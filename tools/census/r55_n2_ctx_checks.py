"""Offline ELF/PE, generated thunk ABI and mounted-FXDB checks. Never runs guest code."""

import argparse
import mmap
import struct
import sys
from pathlib import Path

import sys as _dump_sys
_dump_sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from dump_path import shader_argument

from r54_p7_water_checks import ELF, INTEG, STOCK, MD, Elf, Pe, insns
from r30_w4_programs import parse

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools/title-startup'), str(ROOT / 'tools/shader')]
from extract_inventory import stage_tables  # pyright: ignore[reportMissingImports]
from installers.prim.attach_ps5_ctx_interface import EXPORTS, WINDOWS, install_ctx_interface  # pyright: ignore[reportMissingImports]

HEX = {
    0x0195CDA8: 'ff9090000000', 0x0195D1C5: '0fb684c895030000',
    0x0195D1D4: 'ff5068', 0x0195D20B: 'ff9090000000',
    0x0195D224: 'ff9068010000', 0x0195D269: 'ff9090000000', 0x0195D296: 'ffe0',
    0x028463BF: '0f84fb050000', 0x02846510: 'ff90b8000000',
    0x02846573: 'ff90b8000000', 0x028465EE: 'e84d127206', 0x0284668A: 'ff90b0010000',
    0x028466A5: 'ff9048010000', 0x028466BC: 'ff9040010000', 0x028466D3: 'ff9040010000',
    0x0284671D: 'ff9098000000', 0x02846811: 'ff9018010000', 0x02846832: 'ff90b8000000',
    0x0284686D: '0fb684c855010000', 0x0284687C: 'ff5068', 0x02846894: 'ff9068010000',
    0x032584DF: 'ff5068', 0x03258528: 'ff9070010000', 0x0325855A: 'ff9068010000',
}


def verify_thunks(pe):
    section, iat = 0x10000000, 0x12003000
    scene = bytearray(b'prefix')
    patches = []

    def read(rva, size):
        return pe.read(rva - 0x10000, size)

    def export(name):
        assert name == EXPORTS[0]
        return iat

    assert install_ctx_interface(scene, section, export, lambda *p: patches.append(p), read) == len(WINDOWS)
    assert [rva for rva, *_ in patches] == [va + 0x10000 for va, _ in WINDOWS]
    for i, (site, original, address, opcode) in enumerate(patches):
        assert opcode == b'\xe9'
        gap = patches[i + 1][2] - section if i + 1 < len(patches) else len(scene)
        fragment = scene[address - section:gap]
        code = list(MD.disasm(fragment, address))
        assert sum(x.size for x in code) == len(fragment)
        call, = [j for j, x in enumerate(code) if x.mnemonic == 'call']
        ci = code[call]
        assert ci.address + ci.size + ci.operands[0].mem.disp == iat
        # All eight arguments. These are separate slots: especially the fourth
        # integer and the caller word, not RAX or the saved YMM prefix.
        expected = [
            ('mov', 'r11, qword ptr [rsp + 0x200]'),
            ('mov', 'rdx, qword ptr [r11 + 0x20]'),
            ('mov', 'rcx, qword ptr [r11 + 0x28]'),
            ('mov', 'r8, qword ptr [r11 + 0x30]'),
            ('mov', 'r9, qword ptr [r11 + 0x38]'),
            ('mov', f'esi, {hex(site - 0x10000)}'),
            ('lea', code[call - 7].op_str),
            ('sub', 'rsp, 0x10'),
            ('mov', 'rax, qword ptr [r11 + 0x18]'),
            ('mov', 'qword ptr [rsp], rax'),
            ('mov', 'rax, qword ptr [r11 + 0xd0]'),
            ('mov', 'qword ptr [rsp + 8], rax'),
            ('vzeroupper', ''),
        ]
        assert [(x.mnemonic, x.op_str) for x in code[call - 13:call]] == expected
        image = code[call - 7]
        assert image.op_str.startswith("rdi, [rip ")
        assert image.address + image.size + image.operands[1].mem.disp == 0
        # At entry, red zone plus ten 8-byte pushes put the untouched return
        # address at spill+0xd0. R11 is copied immediately after this block.
        assert code[0].mnemonic == 'lea' and code[0].op_str == 'rsp, [rsp - 0x80]'
        assert [x.op_str for x in code[2:11]] == ['rax', 'rcx', 'rdx', 'rsi', 'rdi', 'r8', 'r9', 'r10', 'r11']
        assert code[1].mnemonic == 'pushfq' and code[11].op_str == 'r11, rsp'
        assert code[12].op_str == 'rsp, 0xffffffffffffffe0'
        assert code[call + 1].op_str == 'rsp, 0x10'
        cmp, je, test, jne = code[call + 2:call + 6]
        assert (cmp.mnemonic, cmp.op_str, je.mnemonic, test.mnemonic, test.op_str, jne.mnemonic) == ('cmp','eax, 1','je','test','eax, eax','jne')
        stock, = [x for x in code if x.mnemonic == 'jmp']
        raw = bytes.fromhex(original)
        end = stock.address - address
        assert int(stock.op_str, 16) == site + len(raw) and fragment[end-len(raw):end] == raw
        yes, no = int(je.op_str, 16), int(jne.op_str, 16)
        assert yes == stock.address + stock.size and no > yes and fragment[no-address-1] == 0xc3
        assert code[-1].mnemonic == 'ud2'
        # Verify the same exact restore block is used on all three branches.
        restore = fragment[yes-address:no-address-1]
        assert fragment[end-len(raw)-len(restore):end-len(raw)] == restore
        assert fragment[no-address:-2] == restore

    # A mismatch at the last window must still leave the scene and retarget
    # callback untouched (preflight check on all windows).
    original_scene = bytearray(b'untouched')
    errors = []
    corrupted = WINDOWS[-1][0] + 0x10000
    try:
        install_ctx_interface(original_scene, section, export, lambda *p: errors.append(p),
                              lambda rva, n: b'\x00' * n if rva == corrupted else read(rva, n))
    except ValueError as exc:
        assert '002272e0' in str(exc)
    else:
        raise AssertionError('last corrupt window was accepted')
    assert not errors and original_scene == b'untouched'


def verify_slots(elf):
    for table, wanted in {
        0x0A3DC2C8: {0x68:0x2266F0,0x90:0x195D440,0x98:0x226C20,0x168:0x226E30},
        0x0A3DC5E8: {0x68:0x2266F0,0x90:0x195D300,0x98:0x226C20,0x168:0x2272E0},
    }.items():
        assert {k: elf.rel[table+k] for k in wanted} == wanted
    assert insns(elf, 0x226EBD, 5)[0].op_str == '0xb76890'
    assert insns(elf, 0x2272F9, 5)[0].op_str == '0x920b80'
    assert insns(elf, 0x920C3B, 5)[0].op_str == '0x2e08e0'
    assert elf.read(0x9C6613B, 14) == b'ptx_prerender\x00'


def verify_semantics(elf):
    expected = {
        0x0B17760C: (0xA96B9CF4, 3), 0x0B17760E: (0xF9AF7960, 3),
        0x0B177612: (0x5CDC63C0, 3), 0x0B177636: (0x8E0BD7CE, 0),
        0x0B177656: (0x824E8435, 0), 0x0B177658: (0xEE1059B3, 0),
        0x0B17765A: (0x97AE0023, 0), 0x0B177670: (0xFD732C1B, 1),
    }
    seen = {}
    key = cls = result = None
    for i in insns(elf, 0x0299A290, 0x0299A6A1 - 0x0299A290):
        if i.mnemonic == 'mov' and i.op_str.startswith('edi, '):
            key = i.operands[1].imm
        if i.mnemonic == 'mov' and i.op_str.startswith('esi, '):
            cls = i.operands[1].imm
        if i.mnemonic == 'xor' and i.op_str == 'esi, esi':
            cls = 0
        if i.mnemonic == 'call' and i.op_str == '0x299ade0':
            result = (key, cls)
        if i.mnemonic == 'mov' and i.op_str.startswith('word ptr [rip '):
            cell = i.address + i.size + i.operands[0].mem.disp
            if cell in expected:
                seen[cell] = result
    assert seen == expected


def verify_fxdb(archive):
    with archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        off = 0x40000
        links = parse(data, off, {'shallowwatersim':None})
        rows = [r for r in links if r[5] in (14, 38) and r[6] == 5]
        assert [(r[4], r[7], r[13]) for r in rows] == [(14, 1409, '1x1x1'),(38, 1430, '256x1x1')]
        name, key, start, end = stage_tables(data, off)[5][1409]
        assert key == 0xe64ba235c91cace4 and 'ResolveHeightLookUps' in name
        hl, = struct.unpack_from('<I', data, start + 8)
        header = data[start+16:start+16+hl]
        user = 8 + struct.unpack_from('<q', header, 8)[0]
        direct = user + struct.unpack_from('<q', header, user)[0]
        special = 0x28 + struct.unpack_from('<q', header, 0x28)[0]
        assert struct.unpack_from('<IHH', header, special+0x10) == (1, 0, 2)  # enable, user range [0,2)
        assert struct.unpack_from('<HH', header, direct) == (0xffff, 0)  # SRT root USER[0:1]
        size, = struct.unpack_from('<I', data, end + 0x98)
        ext = data[end+0x9c:end+0x9c+size]
        assert len(ext) == 8 + 8*24 + 1 and struct.unpack_from('<I',ext)[0] == 8
        hashes = [struct.unpack_from('<I', ext, 8+24*i+16)[0] for i in range(8)]
        assert hashes == [0x824e8435, 0xee1059b3, 0x8e0bd7ce, 0x97ae0023,
                          0xfd732c1b, 0xa96b9cf4, 0x5cdc63c0, 0xf9af7960]


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--elf', default=ELF, type=Path)
    p.add_argument('--stock', default=STOCK, type=Path)
    p.add_argument('--base-stage', default=INTEG, type=Path, help='stage without the n2 installer')
    p.add_argument('--archive', type=Path)
    a = p.parse_args()
    a.archive = shader_argument(p, a.archive)
    elf, stock, baseline = Elf(a.elf), Pe(a.stock), Pe(a.base_stage)
    for va, expected in (*WINDOWS, *HEX.items()):
        b = bytes.fromhex(expected)
        assert elf.read(va, len(b)) == stock.read(va, len(b)) == b, f'{va:08X}'
    for va, expected in WINDOWS:
        assert baseline.read(va, 8).hex() == expected, f'overlap at {va:08X}'
    verify_slots(elf)
    verify_semantics(elf)
    verify_thunks(stock)
    verify_thunks(baseline)
    verify_fxdb(a.archive)
    print(f'{len(WINDOWS)} x64 entry thunks (stock + baseline), {len(HEX)} call/branch anchors, two vtables and mounted FXDB recipes verified')


if __name__ == '__main__':
    main()
