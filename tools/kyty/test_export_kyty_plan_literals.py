"""Focused .svtext decoder tests, no title or stage required."""
import struct
import unittest

import export_kyty_plan as plan
from installers.frame import attach_ps5_render_state_imports as state


BASE = 0x10000000
IATS = {name: BASE - 0x1000 + i * 8 for i, name in enumerate(state.EXPORTS)}
IMPORTS = [(rva, name.decode()) for name, rva in IATS.items()]
BEFORE = bytes.fromhex("e978563412")  # branch to an unverified target
AFTER = bytes.fromhex("4c8b1de9123456")  # real RIP operand containing a branch opcode
TAG = bytes.fromhex("0f0bebfc") + b"R252"


class FakePe:
    def __init__(self):
        self.patches = {}

    def add_guard(self, index, row, offset):
        plt = row["plt_va"] + plan.PE_BIAS
        self.patches[plt] = b"\xe9" + struct.pack("<i", BASE + offset - plt - 5) + b"\x90"
        return state.emit_thunk(BASE + offset, row, index, IATS)

    def read(self, rva, size):
        return self.patches.get(rva, bytes(size))


class LiteralTests(unittest.TestCase):
    def setUp(self):
        self.pe = FakePe()
        self.guards = [(i, row) for i, row in enumerate(state.load_table()) if row["owner"] == "guard"]

    def ranges(self, code):
        return plan.svtext_literals(self.pe, code, BASE, IMPORTS)

    def check_edges(self, code, ranges):
        instructions = list(plan.decode_code(code, BASE, ranges))
        first, last = instructions[0], instructions[-1]
        self.assertEqual(first.near_branch_target, BASE + len(BEFORE) + 0x12345678)
        self.assertEqual(last.ip, BASE + len(code) - len(AFTER))
        self.assertEqual(last.ip_rel_memory_address, BASE + len(code) + 0x563412e9)
        self.assertEqual(sum(ins.len for ins in instructions), len(code) - sum(b-a for _, a, b in ranges))
        self.assertEqual(plan.lower_tls_idioms(code, BASE, literals=ranges)[0], code)
        return {ins.ip - BASE: ins for ins in instructions}

    def test_adjacent_guards(self):
        code = BEFORE
        for i, row in self.guards[:2]:
            code += self.pe.add_guard(i, row, len(code))
        code += AFTER
        ranges = self.ranges(code)
        self.assertEqual(len(ranges), 2)
        decoded = self.check_edges(code, ranges)
        for (_, row), (jump, start, end) in zip(self.guards, ranges):
            self.assertEqual(code[start:end], row["name"].encode() + b"\0")
            self.assertEqual(decoded[jump].ip_rel_memory_address, row["got_va"] + plan.PE_BIAS)
            self.assertEqual(decoded[start - 19].ip_rel_memory_address, BASE + start)
            self.assertIn(end, decoded)

    def test_partial_or_mismatched_guards_do_not_exclude_bytes(self):
        i, row = self.guards[0]
        code = BEFORE + self.pe.add_guard(i, row, len(BEFORE)) + AFTER
        _, start, end = self.ranges(code)[0]
        # Bounds IAT, LEA RCX displacement, guard IAT, stock jump, GOT, name, NUL.
        for at in (len(BEFORE) + 3, start - 16, start - 10, start - 6, start - 4, start, end - 1):
            with self.subTest(offset=at):
                changed = bytearray(code)
                changed[at] ^= 1
                self.assertEqual(self.ranges(changed), [])
        self.assertEqual(self.ranges(code[:end-1]), [])
        self.pe.patches.clear()
        self.assertEqual(self.ranges(code), [])

    def test_r252_only_skips_tag(self):
        code = BEFORE + TAG + AFTER
        start = len(BEFORE)
        ranges = self.ranges(code)
        self.assertEqual(ranges, [(start + 2, start + 4, start + 8)])
        decoded = self.check_edges(code, ranges)
        self.assertEqual(decoded[start + 2].near_branch_target, BASE + start)

    def test_modified_r252_or_tag_inside_operand(self):
        for i in range(len(TAG)):
            changed = bytearray(TAG)
            changed[i] ^= 1
            self.assertEqual(self.ranges(BEFORE + changed + AFTER), [])
        # movabs rax, imm64 includes the whole marker in its immediate.
        code = b"\x48\xb8" + TAG + AFTER
        with self.assertRaisesRegex(SystemExit, "misaligned"):
            list(plan.decode_code(code, BASE, self.ranges(code)))


if __name__ == "__main__":
    unittest.main()
