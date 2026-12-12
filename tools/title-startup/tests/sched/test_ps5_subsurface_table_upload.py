"""Check the row 180 table upload thunk with synthetic producer inputs."""
import struct
import sys
import unittest
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EFLAGS, UC_X86_REG_R14, UC_X86_REG_RAX,
                               UC_X86_REG_RDI, UC_X86_REG_RDX, UC_X86_REG_RIP,
                               UC_X86_REG_RSI, UC_X86_REG_RSP)

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.sched import attach_ps5_row180_subsurface_buffers as sss
from installers.prim.attach_ps5_txd_views import _vectors


class TableUpload(unittest.TestCase):
    def test_upload_retains_stock_and_failure_continuations(self):
        for result in (0, 1, 2):
            with self.subTest(result=result):
                self.run_thunk(result)

    def run_thunk(self, result):
        base, iat, stub, sp = 0x10000, 0x11000, 0x12000, 0x14000
        site, original = sss._UPLOAD
        self.assertNotIn(site, dict(sss._GUARDS))
        self.assertEqual(len(sss._GUARDS), 11)
        thunk = sss._Thunk(base, sss._pe(site), original, {"upload": iat})
        sss._upload_table(thunk)
        code = bytes(thunk.finish())
        # Unicorn does not implement these YMM spills. Retain all GPR/flag saves.
        for sequence in (_vectors(0x7f), _vectors(0x6f), bytes.fromhex("c5f877")):
            code = code.replace(sequence, bytes([0x90]) * len(sequence))
        slot = sss._pe(sss.sym("Row180SubsurfaceBuffersAddress0BF1FEA0"))
        machine = Uc(UC_ARCH_X86, UC_MODE_64)
        machine.mem_map(base, 0x7000)
        machine.mem_map(thunk.site & ~0xfff, 0x1000)
        machine.mem_map(slot & ~0xfff, 0x1000)
        machine.mem_write(base, code)
        machine.mem_write(iat, struct.pack("<Q", stub))
        machine.mem_write(stub, bytes([0xc3]))
        machine.mem_write(slot, struct.pack("<Q", 0x9988))
        regs = {UC_X86_REG_R14: sp + 0x40, UC_X86_REG_RSP: sp, UC_X86_REG_RAX: 0x3333,
                UC_X86_REG_RDI: 0x1111, UC_X86_REG_RSI: 0x2222, UC_X86_REG_RDX: 0x4444,
                UC_X86_REG_EFLAGS: 0x247}
        for reg, value in regs.items():
            machine.reg_write(reg, value)
        stops = [thunk.site + 7, sss._pe(sss._DIRTY_CLEAR), base + len(code) - 2]
        calls = []

        def observe(uc, address, size, data):
            if address == stub:
                calls.append((uc.reg_read(UC_X86_REG_RDI), uc.reg_read(UC_X86_REG_RSI)))
                uc.reg_write(UC_X86_REG_RAX, result)
                uc.reg_write(UC_X86_REG_RDX, 0)
            if address in stops:
                uc.emu_stop()

        machine.hook_add(UC_HOOK_CODE, observe)
        machine.emu_start(base, 0, count=500)
        self.assertEqual(calls, [(0, sp + 0x40)])
        self.assertEqual(machine.reg_read(UC_X86_REG_RIP), stops[result])
        if result == 0:
            regs[UC_X86_REG_RDX] = 0x9988
        for reg, value in regs.items():
            self.assertEqual(machine.reg_read(reg), value)


if __name__ == "__main__":
    unittest.main()
