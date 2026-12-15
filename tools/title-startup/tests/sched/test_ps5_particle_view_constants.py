"""Verify the job 82 viewport CPU adapter against retail and the converted PE."""
from contextlib import ExitStack
import mmap
from pathlib import Path
import struct
import sys
import unittest

import capstone

START = Path(__file__).resolve().parents[2]
if str(START) not in sys.path:
    sys.path.insert(0, str(START))

from installers.sched import particle_view_constants as cpu
from tests.sched.test_ps5_row180_nested_subsurface import readers


class ParticleViewConstants(unittest.TestCase):
    bias = 0x10000
    base = 0x10010000

    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)

        def mapped(path):
            f = stack.enter_context((START.parents[1] / path).open("rb"))
            return stack.enter_context(mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ))

        self.elf, self.pe = readers(mapped("_decomp/ps5-retail/eboot.elf"),
                                    mapped("target/ps5-boot-current/retail.exe"))

    def test_graph_and_row_copy(self):
        code = cpu.build(self.pe, self.bias, self.base)
        self.assertEqual(code, cpu.build(self.elf, self.bias, self.base))
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        md.detail = True
        stream = md.disasm(code[:-24], self.base)
        table = self.base + len(code) - 24
        source = cpu.blocks(self.elf, self.bias)
        self.assertEqual(len(source), 1545)
        pairs = {}
        for va, ins in source.items():
            copy = next(stream)
            pairs[va] = ins, copy
            if va == cpu.STACK:
                self.assertEqual(copy.op_str, "rsp, 0x340")
                self.assertEqual([next(stream).op_str for _ in range(3)], [
                    "qword ptr [rsp + 0x320], rcx",
                    "qword ptr [rsp + 0x328], r9",
                    "qword ptr [rsp + 0x330], rdi",
                ])
                self.assertEqual(next(stream).op_str, "rdi, [rsp + 0x140]")
                self.assertEqual(next(stream).mnemonic, "xor")
                self.assertEqual(next(stream).op_str, "ecx, 0x30")
                self.assertEqual(next(stream).mnemonic, "rep stosq")
                self.assertEqual(next(stream).op_str, "rdi, qword ptr [rsp + 0x330]")
                self.assertEqual(next(stream).op_str, "rcx, qword ptr [rbp + 0x10]")
            if va + ins.size == cpu.END:
                self.assertEqual(next(stream).op_str, "rdi, qword ptr [rsp + 0x30]")
                self.assertEqual(next(stream).op_str, "rsi, [rsp + 0x140]")
                self.assertEqual(next(stream).op_str, "ecx, 0x30")
                self.assertEqual(next(stream).mnemonic, "rep movsq")
                self.assertEqual(next(stream).mnemonic, "vzeroupper")
                self.assertEqual(next(stream).op_str, "rsp, [rbp - 0x28]")
                for reg in ("rbx", "r12", "r13", "r14", "r15", "rbp"):
                    pop = next(stream)
                    self.assertEqual((pop.mnemonic, pop.op_str), ("pop", reg))
                self.assertEqual(next(stream).mnemonic, "ret")
        self.assertEqual(list(stream), [])
        self.assertNotIn(cpu.END, pairs)
        for va, (i, j) in pairs.items():
            if va == cpu.STACK:
                continue
            if "fs:[0]" in i.op_str or i.disp == -0x20:
                slot = 0x320 if "fs:[0]" in i.op_str else 0x328
                self.assertEqual(j.op_str, f"{i.op_str[:3]}, qword ptr [rsp + {slot:#x}]")
                continue
            self.assertEqual(i.mnemonic, j.mnemonic, hex(va))
            if "rip" in i.op_str:
                origin = va + i.size + i.disp
                expected = table if origin == cpu.TABLE else origin + self.bias
                self.assertEqual(j.address + j.size + j.disp, expected, hex(va))
            elif i.mnemonic.startswith("j") and va != cpu.SWITCH:
                self.assertEqual(j.operands[0].imm, pairs[i.operands[0].imm][1].address)
            elif i.mnemonic == "call" and i.imm_size:
                self.assertEqual(j.operands[0].imm, i.operands[0].imm + self.bias)
            else:
                self.assertEqual(i.bytes, j.bytes, hex(va))
        self.assertEqual([table + d for d in struct.unpack("<6i", code[-24:])],
                         [pairs[v][1].address for v in cpu.CASES])

    def test_refuse_changed_instruction_or_switch(self):
        for va in (cpu.START, cpu.TABLE):
            def changed(addr, n):
                b = self.pe(addr, n)
                return bytes([b[0] ^ 1]) + b[1:] if addr == va + self.bias else b

            with self.subTest(va=hex(va)), self.assertRaises(ValueError):
                cpu.build(changed, self.bias, self.base)


if __name__ == "__main__":
    unittest.main()
