#!/usr/bin/env python3
"""Offline audit of the tail of the regular PS5 startup registration function.

This never launches either image. ELF text is pinned by digest; PE cuts are
mapped through the section table and checked against the staged r49 PE.
"""

import argparse
import hashlib
import mmap
import struct
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG, X86_REG_RIP

ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
DIRECT = 0x0283DB90  # (scheduler, hash, callable struct on stack)
WRAPPED = 0x03796C10  # (hash, optional dependency, callable struct on stack)


def dis(elf, va, count):
    cs = Cs(CS_ARCH_X86, CS_MODE_64)
    cs.detail = True
    return list(cs.disasm(elf[va + 0x4000:va + 0x4000 + count], va))


def target(ins):
    if ins.operands and ins.operands[0].type == X86_OP_IMM:
        return ins.operands[0].imm
    return None


def registrar_code(elf, start):
    code = []
    for ins in dis(elf, start, 0x3000 if start in (0x041C7F40, 0x041E0D60) else 0x350):
        if ins.mnemonic == 'int3':
            break
        code.append(ins)
    return code


def row_gates(code):
    """Explicit tag lookups and scheduler-category settings (not a runtime evaluation)."""
    lookup, settings, prereqs = [], [], []
    regs = {}
    for j, ins in enumerate(code):
        ops = ins.operands
        if ins.mnemonic in ('xor', 'mov') and len(ops) == 2 and ops[0].type == X86_OP_REG:
            reg = ins.reg_name(ops[0].reg)
            if ins.mnemonic == 'mov' and ops[1].type == X86_OP_IMM:
                regs[reg] = ops[1].imm & 0xFFFFFFFF
            elif ins.mnemonic == 'xor' and ops[1].type == X86_OP_REG and ops[0].reg == ops[1].reg:
                regs[reg] = 0
            else:
                regs.pop(reg, None)
        if ins.mnemonic == 'call':
            to = target(ins)
            if to == 0x03798070:
                lookup.append(f'{regs["edx"]:08X}@{ins.address:08X}')
            elif to == 0x03797920:
                settings.append(f'category={regs["edi"]:#x}/{regs["esi"]:#x}/{regs["edx"]:#x}@{ins.address:08X}')
            elif to == 0x0283EA80:
                settings.append(f'index-row-hash@{ins.address:08X}')
            regs.clear()
        if ins.mnemonic == 'and' and len(ops) == 2 and ops[1].type == X86_OP_IMM:
            key = ops[1].imm & 0xFFFFFFFF
            if key > 0xFFFF and any(x.mnemonic == 'cmp' and len(x.operands) == 2
                    and x.operands[0].type == X86_OP_MEM and x.operands[1].type == X86_OP_IMM
                    and x.operands[1].imm & 0xFFFFFFFF == key for x in code[j + 1:j + 5]):
                prereqs.append(f'{key:08X}@{ins.address:08X}')
    return ';'.join(lookup + prereqs), ';'.join(settings)


def identify(elf, start):
    """Recover stack-callable worker and hash from each registrar's sole row append."""
    code = registrar_code(elf, start)
    rows = []
    for j, ins in enumerate(code):
        to = target(ins)
        if ins.mnemonic != 'call' or to not in (DIRECT, WRAPPED):
            continue
        arg = 'esi' if to == DIRECT else 'edi'
        preceding = code[max(0, j - 30):j]
        hash_ins = next(x for x in reversed(preceding) if x.mnemonic == 'mov'
                        and len(x.operands) == 2 and x.operands[0].type == X86_OP_REG
                        and x.reg_name(x.operands[0].reg) == arg and x.operands[1].type == X86_OP_IMM)
        # Stock std::function-like stack aggregate is {closure, callback, copy, destroy}.
        # Copy/destroy are often the exact same plain stock return (0x12d0).
        lea = [(x.address, x.address + x.size + x.operands[1].mem.disp) for x in preceding
               if x.mnemonic == 'lea' and x.operands[1].type == X86_OP_MEM
               and x.operands[1].mem.base == X86_REG_RIP]
        rows.append((ins.address, hash_ins.operands[1].imm & 0xFFFFFFFF, lea))
    return rows


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('elf', type=Path)
    p.add_argument('--pe', type=Path)
    p.add_argument('--stock-pe', type=Path)
    args = p.parse_args()
    with args.elf.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        if hashlib.sha256(elf).hexdigest() != ELF_SHA:
            raise ValueError('unexpected stock ELF digest')
        sequence = [ins for ins in dis(elf, 0x03799DB2, 0xE3)
                    if ins.mnemonic in ('call', 'jmp')]
        if len(sequence) < 32 or sequence[-1].address != 0x03799E90 or target(sequence[-1]) != 0x041E0D60:
            raise ValueError('lost the known row-252 tail registrar')
        print('row\thash\tcallback_elf\tcaller_elf\tregistrar_elf\tappend_elf\tdependency_hash_sites\tregistration_settings')
        for row, ins in enumerate(sequence[-32:], 221):
            registrar = target(ins)
            [(append, h, refs)] = identify(elf, registrar)
            [(lea, callback)] = [item for item in refs if item[1] != 0x12D0]
            if row == 252 and (h, callback) != (0xA3EB99CC, 0x0449D8C0):
                raise ValueError('row 252 anchor mismatch')
            deps, settings = row_gates(registrar_code(elf, registrar))
            print(f'{row}\t{h:08X}\t{callback:08X}\t{ins.address:08X}\t{registrar:08X}\t{append:08X}\t{deps}\t{settings}')
        stock = {
            0x0449D8C0: '803d9168ee0900',
            0x0472CCF1: 'e81a31e003',
            0x0852FE10: '554889e54157',
            0x0852FE83: '0f844c0d0000',
            0x0852FEF2: 'e8290d0000',
            0x08530BEA: 'c6056735e50501',
            0x0852FABE: '48833d6224ea0500',
            0x0852FAC6: 'c6058b46e50500',
            0x0852FDC2: 'e849000000',
        }
        for va, head in stock.items():
            assert elf[va + 0x4000:va + 0x4000 + len(head) // 2].hex() == head, hex(va)
        for image, patched in ((args.stock_pe, False), (args.pe, True)):
            if image is None:
                continue
            import pefile
            pe = pefile.PE(str(image), fast_load=True)
            cuts = {0x0852FE10, 0x0852FEF2, 0x08530BEA, 0x0852FABE, 0x0852FAC6}
            for va, head in stock.items():
                rva = va + 0x10000
                data = pe.get_data(rva, len(head) // 2)
                if patched and va in cuts:
                    assert data[0] == 0xE9, hex(va)
                    dest = rva + 5 + struct.unpack_from('<i', data, 1)[0]
                    sec = pe.get_section_by_rva(dest)
                    assert sec is not None and sec.Name.rstrip(b'\0') == b'.svtext', (hex(va), hex(dest))
                    print(f'{va:08X} -> PE {dest:08X}')
                else:
                    assert data.hex() == head, (hex(va), data.hex(), head)
            print(f'{image}: checked {len(stock)} drain/reset sites')


if __name__ == '__main__':
    main()
