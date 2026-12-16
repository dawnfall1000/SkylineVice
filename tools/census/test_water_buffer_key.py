"""Reproduce the 062C7AAC nonzero buffer key through both water objects."""
import struct
import unittest

if __package__:
    from .boundary_coverage import ROOT, SHIFT, reader
    from .test_keyed_buffer_paths import predecessors
else:
    from boundary_coverage import ROOT, SHIFT, reader
    from test_keyed_buffer_paths import predecessors


IMAGES = [ROOT / "target" / folder / "retail.exe" for folder in ("ps5-boot-current", "stage")]
BOOTSTRAP = 0x06486730
RESET = 0x06489643
SETUP = 0x062C7830
OBJECTS = (0x0BF68FF0, 0x0BF69340)
KEY = 0x00430042
RDI = {"rdi", "edi", "di", "dil"}
RDX = {"rdx", "edx", "dx", "dl", "dh"}
RBX = {"rbx", "ebx", "bx", "bl", "bh"}
R12 = {"r12", "r12d", "r12w", "r12b"}


@unittest.skipUnless(all(p.is_file() for p in IMAGES), "local retail PE pair required")
class WaterBufferKey(unittest.TestCase):
    def op(self, pc):
        return next(self.decode.disasm(self.read(pc + SHIFT, 15), pc, 1))

    def constructor(self):
        # DT_INIT loads the last cell, skips nulls, stops at -1 and calls
        # every other entry before decrementing the cursor by eight.
        loop = bytes.fromhex("488d1d14d93e0a eb06 6690 4883c3f8 488b03 4885c0 74f4 "
                             "4883f8ff 7404 ffd0 ebea 5b415e5dc3")
        self.assertEqual(self.read(0x45 + SHIFT, 0x6B - 0x45), loop)
        first, last = 0x0A3EBC40, 0x0A3ED960
        self.assertEqual(0x4C + self.op(0x45).operands[1].mem.disp, last)
        entries = self.read(first + SHIFT, last + 8 - first)
        self.assertEqual(len(entries), last + 8 - first)
        pointers = struct.unpack(f"<{len(entries) // 8}Q", entries)
        self.assertNotIn(0xFFFFFFFFFFFFFFFF, pointers[1:])
        self.assertEqual(pointers[0], BOOTSTRAP + 0x400000)

    def graph(self, entry, stop):
        # Bound the walk at the consumer. Its real instruction is checked
        # separately so no control flow after the reset detour is assumed.
        def prefix(at, size):
            return b"\xc3" if at == stop + SHIFT else self.read(at, size)

        self.entry = entry
        self.seen, self.incoming = predecessors(self.decode, prefix, entry)
        self.assertIn(stop, self.seen)

    def dominates(self, definition, use, live=()):
        self.assertIn(definition, self.seen)
        self.assertIn(use, self.seen)
        todo, visited = list(self.incoming[use]), set()
        while todo:
            pc = todo.pop()
            if pc == definition or pc in visited:
                continue
            self.assertNotEqual(pc, self.entry, f"{definition:08X} bypassed before {use:08X}")
            visited.add(pc)
            if live:
                self.preserved(self.op(pc), live)
            todo.extend(self.incoming[pc])
        return visited

    def preserved(self, op, live):
        writes = {op.reg_name(reg) for reg in op.regs_access()[1]}
        self.assertFalse(writes & live, f"{op.address:08X} overwrites {live}")
        if live & (RDI | RDX):
            self.assertNotEqual(op.mnemonic, "call", f"volatile argument at {op.address:08X}")

    def object_argument(self, pc, address):
        op = self.op(pc)
        self.assertEqual(op.mnemonic, "lea")
        self.assertTrue(op.op_str.startswith("rdi, [rip + "))
        self.assertEqual(pc + op.size + op.operands[1].mem.disp, address)

    def bootstrap(self, staged):
        self.graph(BOOTSTRAP, RESET)
        self.object_argument(0x0648943A, OBJECTS[0])
        self.assertEqual(self.seen[0x06489446][:2], ("mov", f"edx, {KEY:#x}"))
        self.assertEqual(self.seen[0x0648955A], ("call", "0x40d2dd0", 5))
        self.dominates(0x0648943A, 0x0648955A, RDI)
        self.dominates(0x06489446, 0x0648955A, RDX)
        self.dominates(0x0648955A, 0x0648960C)
        store = self.op(0x0648960C)
        self.assertEqual(store.mnemonic, "mov")
        self.assertTrue(store.op_str.startswith("dword ptr [rip + "))
        self.assertEqual(store.address + store.size + store.operands[0].mem.disp, OBJECTS[1] + 0xF0)
        self.assertEqual(store.operands[1].imm, KEY)
        self.dominates(0x0648960C, RESET)
        self.assertEqual(self.op(RESET).mnemonic, "jmp" if staged else "vmovups")

        # The first object's initializer saves the same nonzero low dword.
        self.graph(0x040D2DD0, 0x040D2E83)
        self.assertEqual(self.op(0x040D2E83).op_str, "dword ptr [rdi + 0xf0], edx")
        self.assertEqual(self.op(0x040D2E83).mnemonic, "mov")
        self.preserved(self.op(self.entry), RDI | RDX)
        self.dominates(self.entry, 0x040D2E83, RDI | RDX)

    def setup(self):
        # Check each local argument window up to the water setup call.
        for pc, call, obj in [(0x0650DA33, 0x0650DA4B, OBJECTS[0]),
                              (0x0650DA5C, 0x0650DA71, OBJECTS[1])]:
            self.graph(pc, call)
            self.object_argument(pc, obj)
            self.dominates(pc, call, RDI)
            self.assertEqual((self.op(call).mnemonic, self.op(call).op_str), ("call", hex(SETUP)))

        self.graph(SETUP, 0x062C7AAC)
        self.assertEqual(self.seen[0x062C784E][:2], ("mov", "rbx, rdi"))
        self.assertEqual(self.seen[0x062C79ED][:2], ("mov", "r12, qword ptr [rbx + 0xf0]"))
        self.assertEqual(self.seen[0x062C7A8D][:2], ("mov", "rdi, r12"))
        call = self.op(0x062C7AAC)
        self.assertEqual((call.mnemonic, call.op_str), ("call", "0x386bc10"))
        self.preserved(self.op(SETUP), RDI)
        self.dominates(SETUP, 0x062C784E, RDI)
        self.dominates(0x062C784E, 0x062C79ED, RBX)
        self.dominates(0x062C79ED, 0x062C7A8D, R12)
        self.dominates(0x062C7A8D, 0x062C7AAC, RDI)

    def test_water_buffer_key(self):
        import capstone
        self.decode = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        self.decode.detail = True
        for path in IMAGES:
            with self.subTest(path=path):
                self.read = reader(path.read_bytes())
                self.constructor()
                self.bootstrap(path == IMAGES[1])
                self.setup()


if __name__ == "__main__":
    unittest.main()
