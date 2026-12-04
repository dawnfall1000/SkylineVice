"""Verify row 181's post-water exits and live-outs without executing title code.

Usage: py -3.12 -B tools/census/r50_r2_row181_tail.py D:/SkylineVice
The argument is the asset workspace (original ELF and untouched PE); the PE
is attached in memory by the installer in this script's own checkout.
"""

import argparse
import mmap
from pathlib import Path
import struct
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_OP_IMM, CS_OP_MEM
from capstone.x86_const import X86_REG_RIP

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'title-startup'))
from census_join import BIAS, Stage  # noqa: E402

ELF = 0
PE = BIAS


def elf_image(image):
    start, size, count = struct.unpack_from('<Q14xHH', image, 32)
    loads = [struct.unpack_from('<II6Q', image, start + size * i) for i in range(count)]

    def read(va, length):
        for kind, _, file_off, base, _, file_size, *_ in loads:
            if kind == 1 and base <= va and va + length <= base + file_size:
                offset = file_off + va - base
                return image[offset:offset + length]
        raise ValueError(f'not file-backed: {va:08x}')

    return read


def destination(instruction):
    operand = instruction.operands[-1]
    if operand.type == CS_OP_IMM:
        return operand.imm
    assert operand.type == CS_OP_MEM and operand.mem.base == X86_REG_RIP, instruction
    return instruction.address + instruction.size + operand.mem.disp


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('workspace', type=Path)
    args = parser.parse_args()
    stage = Stage(args.workspace)
    assert stage.old_sha == 'f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4'
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True
    with (args.workspace / '_decomp/ps5-retail/eboot.elf').open('rb') as fp:
        with mmap.mmap(fp.fileno(), 0, access=mmap.ACCESS_READ) as image:
            stock = elf_image(image)

            def original(va):
                ins = next(md.disasm(stock(va, 15), va, 1))
                assert stage.old.read(va + PE, ins.size) == bytes(ins.bytes), f'{va:08x}'
                return ins

            edges = {
                0x069A1164: 0x0699BEA0, 0x0699CB89: 0x0650C910,
                0x0699CB9E: 0x03948FC0, 0x0699D06C: 0x0299DAB0,
                0x0699D076: 0x0643D700, 0x0699D07B: 0x05B98F70,
                0x0699D0C1: 0x033042A0, 0x0299DC8F: 0x01BCBCD0,
                0x0299DCA4: 0x04192660, 0x04192782: 0x062C5FB0,
                0x062C60C4: 0x0386A690, 0x062C6102: 0x01BC9780,
                0x0643DB2D: 0x025D3360, 0x0643DBAE: 0x0252DC90,
                0x05B98FA0: 0x03948FC0, 0x02992411: 0x03948FC0,
                0x02992603: 0x038670C0,
            }
            for site, callee in edges.items():
                ins = original(site)
                assert ins.mnemonic == ('jmp' if site in {0x0699D0C1, 0x02992603} else 'call')
                assert destination(ins) == callee
            assert original(0x0699CB89).address + original(0x0699CB89).size == 0x0699CB8E
            assert original(0x069A1169).op_str == 'al, 1'
            assert original(0x069A116C).mnemonic == 'ret'

            # These native branches must define the exact live-out consumed
            # after their rejoin. Check original writes and the emitted PE.
            checks = (
                (0x0699CB9E, 0x0699CC57, 0x0699CC77, b'\x8a\x15', 'dl',
                 0x0C16B5EB, 'skylinevice_prepare_startup_silhouettelayer'),
                (0x02992411, 0x02992514, 0x02992519, b'\x66\x8b\x05', 'ax',
                 0x0C37AB10, 'skylinevice_prepare_startup_ped_skin_processing'),
            )
            for site, rejoin, store, opcode, reg, cell, symbol in checks:
                stock_store = original(store)
                assert stock_store.mnemonic == 'mov' and stock_store.op_str.endswith(f', {reg}')
                assert stock_store.operands[0].mem.base == X86_REG_RIP
                assert store + stock_store.size + stock_store.operands[0].mem.disp == cell
                assert stage.new.read(store + PE, stock_store.size) == bytes(stock_store.bytes)
                detour = stage.instruction(site + PE)
                assert detour.mnemonic == 'jmp'
                start = destination(detour)
                assert stage.new.section(start) == b'.svtext'
                instructions = list(md.disasm(stage.new.read(start, 2048), start))
                call = next(ins for ins in instructions if ins.mnemonic == 'call')
                assert stage.new.imports[destination(call)][1] == symbol
                previous = instructions[instructions.index(call) - 2]
                assert previous.mnemonic == 'lea' and previous.op_str.startswith('rdi, ')
                assert destination(previous) == ELF  # PE image base, zero RVA
                end = next(i for i, ins in enumerate(instructions)
                           if ins.mnemonic == 'jmp' and destination(ins) == rejoin + PE)
                live_out = instructions[end - 1]
                assert bytes(live_out.bytes).startswith(opcode) and live_out.op_str.startswith(f'{reg}, ')
                assert destination(live_out) == cell + PE

            stock_ready = original(0x0699CF30)
            assert stock_ready.mnemonic == 'mov' and stock_ready.operands[0].mem.base == X86_REG_RIP
            assert stock_ready.address + stock_ready.size + stock_ready.operands[0].mem.disp == 0x0BF05160
    print(f'{len(edges)} stock edges; row return and both native live-outs verified; attached {stage.stage_sha}')


if __name__ == '__main__':
    main()
