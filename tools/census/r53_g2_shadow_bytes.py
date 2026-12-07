"""Offline shadow gate proof: executable RIP refs, branch, PE detours and IAT.

Usage: py -3.12 tools/census/r53_g2_shadow_bytes.py D:/SkylineVice
Requires capstone, numpy and pefile. No title loading or execution.
"""
import argparse
import mmap
from pathlib import Path
import struct

from capstone import CS_AC_WRITE, CS_ARCH_X86, CS_MODE_64, Cs
from capstone.x86_const import X86_OP_MEM, X86_REG_RIP
import numpy as np
import pefile

SHIFT = 0x10000
MODE, MODE_SOURCE = 0x0BE4993E, 0x0BE49940
CUTS = {
    0x02ADF9FA: ('skylinevice_shadow_blit_reader', 0x02ADFA01),
    0x02ADF11B: ('skylinevice_shadow_depth_copy_inline', 0x02ADF122, 0x02ADF2A1),
    0x0643888C: ('skylinevice_shadow_depth_copy_job', 0x06438893, 0x0643898D),
    0x06438931: ('skylinevice_shadow_blit_reader', 0x06438938),
    0x0642EE76: ('skylinevice_shadow_blit_reader', 0x0642EE7D),
}
MD = Cs(CS_ARCH_X86, CS_MODE_64)
MD.detail = True


def loads(elf):
    phoff, = struct.unpack_from('<Q', elf, 32)
    entsize, count = struct.unpack_from('<HH', elf, 54)
    return [p for i in range(count) if (p := struct.unpack_from('<II6Q', elf, phoff + entsize*i))[0] == 1]


def bytes_at(elf, segments, va, length):
    for _, _, off, start, _, size, _, _ in segments:
        if start <= va and va + length <= start + size:
            return elf[off + va - start:off + va - start + length]
    raise ValueError(f'not file-backed: {va:08X}+{length}')


def rip_refs(elf, segments):
    # Test every displacement byte, permitting following immediate bytes and
    # overlapping stores. Re-decode candidates; do not treat a displacement
    # match alone as an instruction. Bounded chunks avoid whole-ELF Numpy arrays.
    refs = {}
    for _, flags, off, start, _, size, _, _ in segments:
        if not flags & 1:
            continue
        for chunk in range(0, size-3, 1 << 19):
            end = min(chunk + (1 << 19), size-3)
            n = end - chunk
            code = elf[off + chunk:off + end + 3]
            for align in range(4):
                k = (n - align + 3) // 4
                pos = np.arange(k, dtype=np.int64)*4 + start + chunk + align
                vals = np.frombuffer(code, dtype='<i4', count=k, offset=align).astype(np.int64)
                base = pos + vals + 4
                # imm up to 8 bytes; SIMD stores could overlap watched bytes.
                hits = np.where((base >= MODE - 71) & (base <= MODE_SOURCE))[0]
                for h in hits:
                    disp_va = int(pos[h])
                    for back in range(2, 12):
                        va = disp_va - back
                        if va < start:
                            continue
                        raw = elf[off + va - start:off + min(va - start + 15, size)]
                        ins = next(MD.disasm(raw, va, 1), None)
                        if not ins or ins.disp_offset != back or ins.disp_size != 4:
                            continue
                        for op in ins.operands:
                            if op.type != X86_OP_MEM or op.mem.base != X86_REG_RIP:
                                continue
                            address = va + ins.size + op.mem.disp
                            for target in (MODE, MODE + 1, MODE_SOURCE):
                                if address <= target < address + op.size:
                                    refs[va, target] = (ins.mnemonic, ins.op_str, bool(op.access & CS_AC_WRITE))
    return refs


def verify(root):
    file = root / '_decomp/ps5-retail/eboot.elf'
    with file.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        segments = loads(elf)
        refs = rip_refs(elf, segments)
        # 029A0ED0 is a **word** store at MODE-2. Starting at the interior
        # byte would decode it as a dword store overlapping MODE and MODE+1.
        assert bytes_at(elf, segments, 0x029A0ED0, 7).hex() == '668905658a4a09'
        refs = {key: value for key, value in refs.items() if key[0] != 0x029A0ED1}
        for (site, address), (mnem, operands, write) in sorted(refs.items()):
            print(f'{site:08X} {"W" if write else "R"} {address:08X}: {mnem} {operands}')
        expected = {(0x029A0E87, MODE+1), (0x029A0E8D, MODE),
                    (0x029A0F4D, MODE+1), (0x029A0F53, MODE),
                    (0x0625B4F9, MODE), (0x0642D18F, MODE_SOURCE)}
        writes = {key for key, info in refs.items() if info[2] and key[0] != 0x029A0ED1}
        assert writes == expected, writes ^ expected
        assert all((site, MODE_SOURCE) in refs for site in (0x029A0E77, 0x029A0F36, 0x0625B4EA))
        assert (0x0625B4F3, MODE+1) in refs
        assert any(start + size <= MODE_SOURCE < start + memsize
                   for _, _, _, start, _, size, memsize, _ in segments), 'mode source not BSS'
        anchors = {
            0x0642D140: 'b001',          # AL = 1, no clobber before the byte store
            0x0642D18F: '8805abc7a105',  # mode source <- AL
            0x0625B4EA: '803d4fe4be0501750c8a0546e4be0588053fe4be05',
            0x02ADF355: '803de2a53609000f85730a0000',
        }
        for site, data in anchors.items():
            assert bytes_at(elf, segments, site, len(data)//2).hex() == data, hex(site)

        stock = pefile.PE(str(root / 'target/ps5-boot-current/retail.exe'), fast_load=True)
        stage = pefile.PE(str(root / 'target/wk-integ-r21/retail.exe'), fast_load=True)
        stage.parse_data_directories([pefile.DIRECTORY_ENTRY['IMAGE_DIRECTORY_ENTRY_IMPORT']])
        imports = {i.name.decode(): i.address - stage.OPTIONAL_HEADER.ImageBase
                   for d in stage.DIRECTORY_ENTRY_IMPORT for i in d.imports if i.name}
        for site, data in anchors.items():
            assert all(pe.get_data(site + SHIFT, len(data)//2).hex() == data
                       for pe in (stock, stage)), hex(site)
        for start, end in ((0x064D7DE7, 0x064D7E2E), (0x0642D110, 0x0642D195),
                           (0x029A0E77, 0x029A0E93), (0x029A0F36, 0x029A0F59)):
            raw = bytes_at(elf, segments, start, end-start)
            assert all(pe.get_data(start + SHIFT, len(raw)) == raw for pe in (stock, stage)), hex(start)
        # Both stock calls in the single path through this row-180 slice.
        for site, target in ((0x064D7DE7, 0x0642D110), (0x064D7E29, 0x029A0DF0)):
            call = next(MD.disasm(bytes_at(elf, segments, site, 5), site))
            assert call.mnemonic == 'call' and call.operands[0].imm == target
        for va, (export, *returns) in CUTS.items():
            rva = va + SHIFT
            raw = bytes_at(elf, segments, va, returns[0]-va)
            assert stock.get_data(rva, len(raw)) == raw
            entry = stage.get_data(rva, len(raw))
            assert entry[0] == 0xE9
            dest = rva + 5 + struct.unpack_from('<i', entry, 1)[0]
            thunk = stage.get_data(dest, 4096)
            end = thunk.index(b'\x0f\x0b') + 2
            ins = list(MD.disasm(thunk[:end], dest))
            assert sum(i.size for i in ins) == end
            actual_iats = {i.address + i.size + i.operands[0].mem.disp for i in ins
                           if i.mnemonic == 'call' and i.operands[0].type == X86_OP_MEM
                           and i.operands[0].mem.base == X86_REG_RIP}
            assert actual_iats == {imports[export]}, (hex(va), export, actual_iats)
            actual_jmps = {i.operands[0].imm for i in ins if i.mnemonic == 'jmp'}
            assert {r + SHIFT for r in returns} <= actual_jmps, (hex(va), returns)
            print(f'{va:08X}: stock {raw.hex()} -> thunk RVA {dest:08X} {export}; continuations {returns!r}')
        for va in (0x0642E80F, 0x0642E8CB):
            rva = va + SHIFT
            raw = bytes_at(elf, segments, va, 8)
            assert stock.get_data(rva, 8) == raw == bytes.fromhex('0fb6c0b9b0000b00')
            assert stage.get_data(rva, 1) == b'\xe9'
            print(f'{va:08X}: integrated recipe detour installed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    verify(parser.parse_args().root)
