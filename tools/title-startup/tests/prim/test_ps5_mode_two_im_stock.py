"""r225: the mode-2 `im` rotating texture pair runs stock; its CPU writes go through the texfamily
CPU lock at the 0133E600 texture arm.

GPU-free check of a staged PE (bytes recomputed from independent ELF literals and cross-checked
against the ELF itself):
  1. 02D601F7 (`call 03948FC0`, LookupRetailModeTwoOwnerImEffect), 0625A464 (`lea rax,[cell]`,
     SelectRetailModeTwoImWritableResources), 009331D1 and 063E9C1F (`mov rbx,[cell]`, shader bind
     and retirement reads of 0B9C7D58) are stock bytes in the staged PE;
  2. the texture arm entry 0133E6E3 (`movzx r15d, byte [r13+3Fh]`) is a JMP into a thunk that
     passes r13 (`mov rcx,r13`), selects `which 5` (`mov edx,5`), calls an IAT slot, replays the
     original five bytes and jumps back to 0133E6E8, whose bytes stay stock.

usage: py -3.12 tools/title-startup/tests/prim/test_ps5_mode_two_im_stock.py
           [--stage-pe <retail.exe>] [--elf <eboot.elf>]
"""

import argparse
import struct

FIRST_CELL = 0x0B9C7D58  # g_retailModeTwoImFirstLegacyMipShell
LOOKUP_TARGET = 0x03948FC0  # callee of the stock effect lookup at 02D601F7
TEXTURE_ARM = 0x0133E6E3
TEXTURE_ARM_WINDOW = bytes.fromhex('450fb67d3f')  # movzx r15d, byte ptr [r13+3Fh]
TEXTURE_ARM_RESUME = bytes.fromhex('48b80000100000018000')  # 0133E6E8 movabs rax, 0x80010000100000
PE_BIAS = 0x10000


def rel32(prefix, site, length, target):
    return prefix + struct.pack('<i', target - (site + length))


def stock_sites():
    return (
        (0x02D601F7, rel32(b'\xe8', 0x02D601F7, 5, LOOKUP_TARGET), 'effect lookup call'),
        (0x0625A464, rel32(b'\x48\x8d\x05', 0x0625A464, 7, FIRST_CELL), 'writer shell lea'),
        (0x009331D1, rel32(b'\x48\x8b\x1d', 0x009331D1, 7, FIRST_CELL), 'shader-bind shell load'),
        (0x063E9C1F, rel32(b'\x48\x8b\x1d', 0x063E9C1F, 7, FIRST_CELL), 'retirement shell load'),
    )


def elf_reader(path):
    data = open(path, 'rb').read()
    phoff = struct.unpack_from('<Q', data, 0x20)[0]
    phentsize, phnum = struct.unpack_from('<HH', data, 0x36)
    segments = []
    for i in range(phnum):
        p_type, _, p_offset, p_vaddr, _, p_filesz = struct.unpack_from('<IIQQQQ', data, phoff + i * phentsize)
        if p_type == 1:
            segments.append((p_vaddr, p_offset, p_filesz))

    def read(va, size):
        for vaddr, offset, filesz in segments:
            if vaddr <= va and va + size <= vaddr + filesz:
                return data[offset + va - vaddr:offset + va - vaddr + size]
        raise KeyError(f'ELF VA {va:#x} not in a loaded segment')
    return read


def pe_rva_reader(path):
    data = open(path, 'rb').read()
    pe = struct.unpack_from('<I', data, 0x3c)[0]
    count = struct.unpack_from('<H', data, pe + 6)[0]
    first = pe + 24 + struct.unpack_from('<H', data, pe + 20)[0]
    sections = []
    for i in range(count):
        at = first + 40 * i
        vsize, va, rsize, raw = struct.unpack_from('<IIII', data, at + 8)
        sections.append((va, vsize, raw, rsize))

    def read(rva, size):
        for va, vsize, raw, rsize in sections:
            if va <= rva and rva + size <= va + min(vsize, rsize):
                return data[raw + rva - va:raw + rva - va + size]
        raise KeyError(f'PE RVA {rva:#x} not in raw section data')
    return read


def check_stock(elf, pe):
    for site, expected, role in stock_sites():
        assert elf(site, len(expected)) == expected, f'ELF literal mismatch at {site:08X} ({role})'
        got = pe(site + PE_BIAS, len(expected))
        assert got == expected, f'staged PE {site:08X} ({role}): {got.hex()} != stock {expected.hex()}'
    print(f'{len(stock_sites())} mode-2 im sites are stock in the staged PE: '
          + ', '.join(f'{s:08X}' for s, _, _ in stock_sites()))


def check_lock_hook(elf, pe):
    assert elf(TEXTURE_ARM, 5) == TEXTURE_ARM_WINDOW, 'ELF texture arm window'
    assert elf(TEXTURE_ARM + 5, len(TEXTURE_ARM_RESUME)) == TEXTURE_ARM_RESUME, 'ELF texture arm resume'
    # The arm is reached by `0133E6AA je 0133E6E3` after `cmp eax, 980h`.
    assert elf(0x0133E6A5, 7) == bytes.fromhex('3d80090000') + bytes([0x74, TEXTURE_ARM - 0x0133E6AC])
    site = TEXTURE_ARM + PE_BIAS
    jmp = pe(site, 5)
    assert jmp[0] == 0xE9, f'staged PE {TEXTURE_ARM:08X} is not a JMP: {jmp.hex()}'
    assert pe(site + 5, len(TEXTURE_ARM_RESUME)) == TEXTURE_ARM_RESUME, 'resume bytes must stay stock'
    thunk = site + 5 + struct.unpack('<i', jmp[1:])[0]
    code = pe(thunk, 0x400)
    lane = code.find(bytes.fromhex('4c89e9'))  # mov rcx, r13
    which = code.find(bytes.fromhex('ba05000000'), lane)  # mov edx, 5
    call = code.find(bytes.fromhex('ff15'), which)  # call [rip+IAT]
    replay = code.find(TEXTURE_ARM_WINDOW + b'\xe9', call)
    assert 0 <= lane < which < call < replay, (lane, which, call, replay)
    back = thunk + replay + 5
    target = back + 5 + struct.unpack('<i', code[replay + 6:replay + 10])[0]
    assert target == site + 5, f'thunk resumes at {target:#x}, expected {site + 5:#x}'
    print(f'0133E6E3 texture arm hook: thunk RVA {thunk:#x} passes r13, which 5, replays the window, resumes at 0133E6E8')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--stage-pe', default='D:/SkylineVice/target/wk-r225-jobim/stage/retail.exe')
    ap.add_argument('--elf', default='D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
    args = ap.parse_args()
    elf, pe = elf_reader(args.elf), pe_rva_reader(args.stage_pe)
    check_stock(elf, pe)
    check_lock_hook(elf, pe)
    print('ok')


if __name__ == '__main__':
    main()
