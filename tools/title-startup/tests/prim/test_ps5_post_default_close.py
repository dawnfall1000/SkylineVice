"""Exercise stock and native post-default close continuations with Unicorn."""
import struct
import sys
import unittest
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EFLAGS, UC_X86_REG_RAX, UC_X86_REG_RDI,
                               UC_X86_REG_RDX, UC_X86_REG_RIP, UC_X86_REG_RSI, UC_X86_REG_RSP)

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.prim import attach_ps5_prim_misc as misc


class PostDefaultClose(unittest.TestCase):
    def test_selected_child_and_original_stack(self):
        windows = (
            (0x01333A9B, 0x560, 0x01333AB3),
            (0x01333C9C, 0x560, 0x01333CB4),
            (0x0133454F, 0x5A0, 0x01334567),
            (0x013212B1, 0x5A0, 0x013212C9),
            (0x0132110E, 0x5A0, 0x01321126),
        )
        self.assertEqual(misc._POST_DEFAULT_CHECK, "4885d27413")
        for (elf, cell), (va, expected, null_join) in zip(misc._POST_DEFAULT_CLOSES, windows, strict=True):
            self.assertEqual((elf, cell), (va, expected))
            for child, status in [(0, None), (0x5678, 0), (0x5678, 1), (0x5678, 2)]:
                with self.subTest(elf=hex(elf), status=status):
                    site = misc._pe(elf)
                    thunk = misc._Thunk(0x10000, site, misc._POST_DEFAULT_CHECK, {"slot_refresh": 0x11000})
                    misc._post_default_close(cell)(thunk)
                    code = bytes(thunk.finish())
                    # AVX spills are not supported by Unicorn. Keep GPR/flag saves.
                    for op in (0x7f, 0x6f):
                        for prefix in (0xfe, 0x7e):
                            for reg in range(8):
                                head = bytes((0xc5, prefix, op, 0x84 + 8 * reg, 0x24))
                                while (i := code.find(head)) >= 0:
                                    code = code[:i] + bytes([0x90])*9 + code[i+9:]
                    code = code.replace(bytes.fromhex("c5f877"), bytes([0x90])*3)
                    uc = Uc(UC_ARCH_X86, UC_MODE_64)
                    uc.mem_map(0x10000, 0x6000)
                    uc.mem_map(site & ~0xfff, 0x2000)
                    uc.mem_write(0x10000, code)
                    uc.mem_write(0x11000, struct.pack("<Q", 0x12000))
                    uc.mem_write(0x12000, bytes([0xc3]))
                    sp = 0x14000
                    uc.mem_write(sp + expected, struct.pack("<Q", 0x4321))
                    uc.reg_write(UC_X86_REG_RSP, sp)
                    uc.reg_write(UC_X86_REG_RDX, child)
                    calls = []

                    def hook(machine, address, size, data):
                        if address == 0x12000:
                            calls.append(tuple(machine.reg_read(r) for r in
                                               (UC_X86_REG_RDI, UC_X86_REG_RSI, UC_X86_REG_RDX)))
                            machine.reg_write(UC_X86_REG_RAX, status)
                        if address in (site + 5, misc._pe(null_join), 0x10000 + len(code) - 2):
                            machine.emu_stop()

                    uc.hook_add(UC_HOOK_CODE, hook)
                    uc.emu_start(0x10000, 0, count=500)
                    self.assertEqual(calls, [(0, child, 0x4321)] if child else [])
                    target = (0x10000 + len(code) - 2 if status == 2 else site + 5 if child else misc._pe(null_join))
                    self.assertEqual(uc.reg_read(UC_X86_REG_RIP), target)
                    self.assertEqual(uc.reg_read(UC_X86_REG_RSP), sp)
                    self.assertEqual(uc.reg_read(UC_X86_REG_RDX), child)
                    if status != 2:
                        self.assertEqual(bool(uc.reg_read(UC_X86_REG_EFLAGS) & 0x40), not child)


if __name__ == "__main__":
    unittest.main()
