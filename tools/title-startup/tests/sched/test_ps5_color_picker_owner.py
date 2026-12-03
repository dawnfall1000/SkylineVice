"""Original-byte/ABI checks for the ColorPicker native owner cuts (no title execution).

Covers: ELF anchors and gate branches (an empty queue never reaches a cut), installer
output (thunk shape, resume targets, mutation rejects), the pass-table COLOR guard now
asking ``skylinevice_color_picker_admit``, and x64 execution of both thunks through the
stock and native continuations.
"""
import ctypes as C
import struct
import sys
import unittest
from pathlib import Path

from test_ps5_row180_p4_census import ELF, ROOT, elf_reader

sys.path.insert(0, str(ROOT / 'tools/title-startup'))
import installers.sched.attach_ps5_color_picker as cut  # noqa: E402
import installers.sched.attach_ps5_row180_passtables as passtables  # noqa: E402

SCENE, IAT, ENTRY, RESULT = 0x4010000, 0x4020000, 0x4030000, 0x4040000


@unittest.skipUnless(ELF.is_file(), 'retail ELF not mounted')
class ColorPickerOwner(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.read = staticmethod(elf_reader(ELF.read_bytes()))

    def run_install(self, read=None):
        code, patches = bytearray(), []
        iat = lambda name: IAT  # noqa: E731
        n = cut.install_color_picker(code, SCENE, iat, lambda *p: patches.append(p), read or self.read)
        return n, code, patches

    def test_anchors_and_windows_match_the_original_elf(self):
        for va, raw in (*tuple(w[:2] for w in cut.WINDOWS), *cut.ANCHORS):
            expected = bytes.fromhex(raw)
            self.assertEqual(self.read(va + 0x10000, len(expected)), expected, hex(va))

    def test_stock_gates_branch_past_each_cut(self):
        # An empty queue takes the stock gate to the join (never into the cut): that is
        # exactly the stock behaviour, with no native code involved.
        def target(va):
            raw = self.read(va + 0x10000, 6)
            self.assertEqual(raw[:2], b'\x0f\x84', hex(va))
            return va + 6 + struct.unpack('<i', raw[2:])[0]
        self.assertEqual(target(0x013182E1), 0x01318766)  # u8 +39A8 == 0
        self.assertEqual(target(0x013182EF), 0x01318766)  # BED1A38 == 0
        self.assertEqual(target(0x01317609), 0x01317B27)  # u16 +49AC == 0
        self.assertEqual(target(0x01317617), 0x01317B27)  # BED1A40 == 0
        # The 0x24 clamp stub rejoins at the cut so the cut always sees 1..35.
        stub = self.read(0x01318FA7 + 0x10000, 12)
        self.assertEqual(0x01318FA7 + 12 + struct.unpack('<i', stub[8:])[0], cut.REDUCTION[0])

    def test_g4_folded_fences_are_in_superseded_console_arms(self):
        from installers.sched.attach_ps5_row180_ph_g4 import _C17_FOLDED
        for va, hex_bytes in _C17_FOLDED:
            with self.subTest(va=hex(va)):
                expected = bytes.fromhex(hex_bytes)
                self.assertEqual(self.read(va + 0x10000, len(expected)), expected)
                owners = [site for site, _, _, join in cut.WINDOWS if site < va < join]
                self.assertEqual(owners, [cut.SET_PICKED[0] if va < 0x01317B27 else cut.REDUCTION[0]])

    def test_installer_thunks(self):
        n, code, patches = self.run_install()
        self.assertEqual(n, 2)
        self.assertEqual([(p[0], p[1], p[3]) for p in patches],
                         [(0x013182FD + 0x10000, '48833dbb190d0900', b'\xe9'),
                          (0x0131761D + 0x10000, '48833d9b260d0900', b'\xe9')])
        import capstone
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        md.detail = True
        for (rva, raw, base, _), (site, _, mode, join) in zip(patches, cut.WINDOWS, strict=True):
            blob = bytes(code[base - SCENE:(patches[1][2] if base == patches[0][2] else SCENE + len(code)) - SCENE])
            ins = list(md.disasm(blob, base))
            text = [f'{i.mnemonic} {i.op_str}' for i in ins]
            self.assertIn('mov rsi, rdi', text)
            self.assertIn(f'mov edx, {mode}', text)
            calls = [i for i in ins if i.mnemonic == 'call']
            self.assertEqual(len(calls), 1)
            self.assertEqual(calls[0].address + calls[0].size + calls[0].disp, IAT)
            jumps = [i.operands[0].imm for i in ins if i.mnemonic == 'jmp']
            self.assertIn(join + 0x10000, jumps)
            self.assertIn(site + 0x10000 + len(bytes.fromhex(raw)), jumps)  # stock resume
            self.assertEqual(blob[-2:], b'\x0f\x0b')
            self.assertEqual(sum(i.mnemonic == 'cmp' and 'qword ptr [rip' in i.op_str for i in ins), 1)

    def test_every_byte_check_rejects_mutation(self):
        for va, _ in (*tuple(w[:2] for w in cut.WINDOWS), *cut.ANCHORS):
            def corrupt(rva, n, damaged=va + 0x10000):
                good = self.read(rva, n)
                bad = bytearray(good)
                if rva <= damaged < rva + n:
                    bad[damaged - rva] ^= 1
                return bytes(bad)
            code, writes = bytearray(), []
            with self.assertRaises(ValueError):
                cut.install_color_picker(code, SCENE, lambda _: IAT, lambda *p: writes.append(p), corrupt)
            self.assertFalse(writes)
            self.assertFalse(code)

    def test_pass_table_color_guard_asks_the_owner(self):
        class Slots(dict):
            def __missing__(self, name):
                self[name] = 0x5000000 + 0x100 * len(self)
                return self[name]
        slots = Slots()
        code, patches = bytearray(), []
        passtables.install_row180_passtables(code, SCENE, slots.__getitem__, lambda *p: patches.append(p), self.read)
        self.assertIn(passtables.COLOR_ADMIT, slots)
        site = passtables.COLOR + 0x10000
        patch = next(p for p in patches if p[0] == site)
        base = patch[2] - SCENE
        import capstone
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        md.detail = True
        ins = list(md.disasm(bytes(code[base:base + 0x180]), patch[2]))
        calls = [i.address + i.size + i.disp for i in ins if i.mnemonic == 'call' and 'rip' in i.op_str]
        self.assertEqual(calls[:1], [slots[passtables.COLOR_ADMIT]])
        self.assertNotIn(slots[passtables.EXPORTS[3]], calls[:1])  # is_effect no longer decides ColorPicker

    def test_thunks_execute_stock_and_native_continuations(self):
        k = C.WinDLL('kernel32', use_last_error=True)
        alloc, free = k.VirtualAlloc, k.VirtualFree
        alloc.argtypes, alloc.restype = (C.c_void_p, C.c_size_t, C.c_uint, C.c_uint), C.c_void_p
        free.argtypes, free.restype = (C.c_void_p, C.c_size_t, C.c_uint), C.c_int
        base = alloc(None, 0x0C38_0000, 0x2000, 0x40)
        self.assertTrue(base)

        def put(rva, data):
            for page in range(rva & -0x1000, (rva + len(data) + 0xfff) & -0x1000, 0x1000):
                self.assertTrue(alloc(base + page, 0x1000, 0x1000, 0x40))
            C.memmove(base + rva, bytes(data), len(data))

        def rip(op, at, target):
            op = bytes.fromhex(op)
            return op + struct.pack('<i', target - at - len(op) - 4)

        try:
            n, code, patches = self.run_install()
            put(SCENE, bytes(code))
            bridge = ENTRY + 0x100
            put(IAT, struct.pack('<Q', base + bridge))
            capture = bytearray()
            for i, op in enumerate(('48893d', '488935', '488915')):  # rdi, rsi, rdx
                capture.extend(rip(op, bridge + len(capture), RESULT + 8 * i))
            put(bridge, capture + rip('8b05', bridge + len(capture), RESULT + 24) + b'\xc3')
            prefix = bytes.fromhex('57564883ec084889cf')  # push rdi; push rsi; sub rsp,8; mov rdi,rcx
            finish = bytes.fromhex('4883c4085e5fc3')
            routine = C.CFUNCTYPE(C.c_uint64, C.c_uint64)(base + ENTRY)
            for (at, raw, target, _), (site, _, mode, join) in zip(patches, cut.WINDOWS, strict=True):
                size = len(bytes.fromhex(raw))
                put(at, rip('e9', at, target) + b'\x90' * (size - 5))
                put(ENTRY, prefix + rip('e9', ENTRY + len(prefix), at))
                put(at + size, bytes.fromhex('b8e5ffffff') + finish)        # stock continuation
                put(join + 0x10000, bytes.fromhex('b8e4ffffff') + finish)   # native join
                cell = at + size + struct.unpack('<i', bytes.fromhex(raw)[3:7])[0]
                put(cell, bytes(8))
                for status, expect in ((0, 0xFFFFFFE5), (1, 0xFFFFFFE4)):
                    put(RESULT, bytes(24) + struct.pack('<I', status))
                    got = routine(0x1122334455667788)
                    self.assertEqual(got & 0xFFFFFFFF, expect, (hex(site), status))
                    args = struct.unpack('<3Q', C.string_at(base + RESULT, 24))
                    self.assertEqual(args, (base, 0x1122334455667788, mode))
            self.assertEqual(bytes(code)[-2:], b'\x0f\x0b')
        finally:
            self.assertTrue(free(base, 0, 0x8000))


if __name__ == '__main__':
    unittest.main()
