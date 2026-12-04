"""CPU-only byte preflight for the heap slab retirement integration.

Usage: py -3.12 -B tools/census/r52_u12_slab_bytes.py ELF BASE_PE STAGED_PE [UNARMED_PE]
Never loads a PE into a process or opens a device.
"""

import argparse
import mmap
from pathlib import Path
import struct
import sys

import pefile
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86_const import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'title-startup'))
from installers.abi.attach_ps5_heap_slab_retire import ANCHORS, CUT, EXPORTS
from installers.sched.attach_ps5_row188_189 import _pe


def main(elf_path, stock_path, stage_path, optional_unarmed):
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        unwind_segment = struct.unpack_from('<II6Q', elf, struct.unpack_from('<Q', elf, 32)[0])
        kind, flags, offset, vaddr, _, size, _, _ = unwind_segment
        assert (kind, flags, vaddr) == (1, 1, 0) and CUT[0] < size
        stock = pefile.PE(str(stock_path), fast_load=True)
        for site, hexbytes in (CUT, *ANCHORS):
            expected = bytes.fromhex(hexbytes)
            assert elf[offset + site:offset + site + len(expected)] == expected, hex(site)
            assert stock.get_data(_pe(site), len(expected)) == expected, hex(site)
        for fileoff, slot, target in ((0xB59D488, 0x0A2937F0, 0x08486100),
                                         (0xB59D4A0, 0x0A2937F8, 0x08486360)):
            assert struct.unpack_from('<QQq', elf, fileoff) == (slot, 8, target)
        # Deleting destructor calls the same body, then frees the CPU shell.
        call = 0x08486373
        assert elf[offset + call] == 0xE8
        assert call + 5 + struct.unpack_from('<i', elf, offset + call + 1)[0] == CUT[0]

    stage = pefile.PE(str(stage_path), fast_load=True)
    stage.parse_data_directories(directories=[1])
    iats = [i.address - stage.OPTIONAL_HEADER.ImageBase
            for lib in stage.DIRECTORY_ENTRY_IMPORT
            if lib.dll.lower() == b'skylinevice_arena.dll'
            for i in lib.imports if i.name == EXPORTS[0]]
    assert len(iats) == 1, iats
    site = _pe(CUT[0])
    branch = stage.get_data(site, len(bytes.fromhex(CUT[1])))
    assert branch[0] == 0xE9
    thunk = site + 5 + struct.unpack_from('<i', branch, 1)[0]
    cs = Cs(CS_ARCH_X86, CS_MODE_64)
    cs.detail = True
    ins = list(cs.disasm(stage.get_data(thunk, 0x800), thunk))
    bridge = next(i for i in ins if i.mnemonic == 'call')
    op = bridge.operands[0]
    assert op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP
    assert bridge.address + bridge.size + op.mem.disp == iats[0]
    at = ins.index(bridge)
    regs = ins[at - 3:at]
    assert [(i.mnemonic, i.op_str) for i in regs[:1]] == [('mov', 'rsi, rdi')]
    assert regs[1].mnemonic == 'lea' and regs[1].operands[1].mem.base == X86_REG_RIP
    assert regs[1].address + regs[1].size + regs[1].operands[1].mem.disp == 0
    assert regs[2].mnemonic == 'vzeroupper'
    assert (ins[at+1].mnemonic, ins[at+1].op_str) == ('cmp', 'eax, 1')
    stock_branch, fatal_branch = ins[at+2:at+4]
    assert (stock_branch.mnemonic, fatal_branch.mnemonic) == ('jb', 'ja')
    start_stock = stock_branch.operands[0].imm
    start_fatal = fatal_branch.operands[0].imm
    native = [i for i in ins if fatal_branch.address < i.address < start_stock]
    stock_arm = [i for i in ins if start_stock <= i.address < start_fatal]
    assert native[-1].mnemonic == 'ret'
    assert bytes().join(bytes(i.bytes) for i in stock_arm[-4:-1]) == bytes.fromhex(CUT[1])
    assert stock_arm[-1].mnemonic == 'jmp' and stock_arm[-1].operands[0].type == X86_OP_IMM
    assert stock_arm[-1].operands[0].imm == site + len(branch)
    fatal_arm = [i for i in ins if i.address >= start_fatal]
    first_trap = next(i for i, a in enumerate(fatal_arm) if a.mnemonic == 'int')
    assert fatal_arm[first_trap].op_str == '0x41' and fatal_arm[first_trap + 1].mnemonic == 'ud2'
    if optional_unarmed:
        unarmed = pefile.PE(str(optional_unarmed), fast_load=True)
        assert unarmed.get_data(site, len(branch)) == bytes.fromhex(CUT[1])
        unarmed.parse_data_directories(directories=[1])
        assert not any(i.name == EXPORTS[0] for lib in unarmed.DIRECTORY_ENTRY_IMPORT for i in lib.imports)
    print('heap slab release: stock ELF/PE, both vtable entries, armed IAT, native return, stock replay, fatal edge, unarmed stock verified')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('elf', type=Path)
    p.add_argument('stock', type=Path)
    p.add_argument('staged', type=Path)
    p.add_argument('unarmed', type=Path, nargs='?')
    args = p.parse_args()
    main(args.elf, args.stock, args.staged, args.unarmed)
