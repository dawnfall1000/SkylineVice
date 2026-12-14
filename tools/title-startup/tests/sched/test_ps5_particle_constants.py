"""Check the staged particle CPU adapter against the mounted retail image."""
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

from installers.sched import particle_constants as cpu
from tests.sched.test_ps5_row180_nested_subsurface import readers


class ParticleConstants(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)

        def mapped(path):
            f = stack.enter_context((START.parents[1] / path).open("rb"))
            return stack.enter_context(mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ))

        self.elf, self.pe = readers(mapped("_decomp/ps5-retail/eboot.elf"),
                                    mapped("target/ps5-boot-current/retail.exe"))

    def test_instruction_and_control_flow_identity(self):
        base = 0xfe00000
        bias = 0x10000
        code = cpu.build(self.pe, bias, base)
        self.assertEqual(code, cpu.build(self.elf, bias, base))
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        md.detail = True
        source = cpu.blocks(self.elf, bias)
        self.assertEqual(len(source), 1557)
        stream = md.disasm(code[:-24], base)
        for i in stream:
            if i.mnemonic == "rep stosq":
                break
        pairs = {}
        for v, original in source.items():
            copy = next(stream)
            pairs[v] = (original, copy)
            if v + original.size == cpu.END:
                exit_code = []
                for op in stream:
                    exit_code.append(op.mnemonic)
                    if op.mnemonic == "ret":
                        break
                self.assertIn("rep movsq", exit_code)
                self.assertEqual(exit_code[-1], "ret")
        self.assertEqual(list(stream), [])
        table = base + len(code) - 24
        for v, (i, j) in pairs.items():
            if "fs:[0]" in i.op_str:
                self.assertEqual(j.op_str, i.op_str[:3] + ", qword ptr [rsp + 0x360]")
                continue
            if i.disp == -0x20:
                self.assertEqual(j.op_str, i.op_str[:3] + ", qword ptr [rbp + 0x10]")
                continue
            self.assertEqual(i.mnemonic, j.mnemonic, hex(v))
            if "rip" in i.op_str:
                origin = v + i.size + i.disp
                expected = table if origin == cpu.TABLE else origin + bias
                self.assertEqual(j.address + j.size + j.disp, expected, hex(v))
            elif i.mnemonic.startswith("j") and v != cpu.SWITCH:
                self.assertEqual(j.operands[0].imm, pairs[i.operands[0].imm][1].address)
            elif i.mnemonic == "call" and i.imm_size:
                self.assertEqual(j.operands[0].imm, i.operands[0].imm + bias)
            else:
                self.assertEqual(i.bytes, j.bytes, hex(v))
        self.assertEqual([table+d for d in struct.unpack("<6i", code[-24:])],
                         [pairs[v][1].address for v in cpu.CASES])

    def test_changed_original_rejected(self):
        def changed(addr, n):
            b = self.pe(addr, n)
            return bytes([b[0] ^ 1])+b[1:] if addr == cpu.START+0x10000 else b

        with self.assertRaisesRegex(ValueError, "Changed particle CPU instruction"):
            cpu.build(changed, 0x10000, 0xfe00000)


if __name__ == "__main__":
    unittest.main()
