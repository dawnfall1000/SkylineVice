import io
import unittest

if __package__:
    from .mainview_branches import START, check, decode, edges
else:
    from mainview_branches import START, check, decode, edges


class Body(io.BytesIO):
    def seek(self, offset, whence=0):
        return super().seek(offset - START - 0x4000, whence)


def inventory(hex_bytes):
    code = bytes.fromhex(hex_bytes)
    decoded = decode(Body(code), START + len(code))
    return decoded, list(edges(*decoded))


class MainViewBranches(unittest.TestCase):
    def test_internal_back_edge_cold_indirect_and_outgoing(self):
        decoded, rows = inventory("ff d0 75 fc eb fa ff e0 75 00")
        self.assertEqual([r[2] for r in rows],
                         ["taken", "fallthrough", "jump", "jump", "taken", "fallthrough"])
        self.assertEqual([r[4] for r in rows],
                         ["internal"] * 3 + ["unresolved", "external", "external"])
        self.assertEqual(rows[3][3], "rax")
        self.assertTrue(all(r[-1] == "unknown" for r in rows))
        self.assertEqual(check(decoded, rows), dict(conditional=2, unconditional=2,
                                                    edges=6, unresolved=1, extra_cases=0))

    def test_indirect_cases_preserve_repeated_targets(self):
        decoded = ([(START, "jmp", (START, START, START, START), None)], {START}, START + 2)
        rows = list(edges(*decoded))
        self.assertEqual([r[2] for r in rows], ["case_0", "case_1", "case_2", "case_3"])
        self.assertEqual(check(decoded, rows)["extra_cases"], 3)
        with self.assertRaises(ValueError):
            check(decoded, rows[:-1])

    def test_interior_target_and_loop(self):
        decoded, rows = inventory("eb ff e2 fe")
        self.assertEqual(rows[0][4], "invalid")
        self.assertEqual(rows[1][4], "internal")
        self.assertEqual(rows[2][4], "external")
        self.assertEqual(check(decoded, rows)["unresolved"], 1)

    def test_same_destination_requires_both_arms(self):
        decoded, rows = inventory("74 00 c3")
        self.assertEqual(rows[0][3], rows[1][3])
        for broken in (rows[:1], rows[::-1], [rows[0]] * 2, rows + rows):
            with self.assertRaisesRegex(ValueError, "branch mismatch"):
                check(decoded, broken)

    def test_missing_bytes_and_incomplete_instruction(self):
        with self.assertRaisesRegex(ValueError, "truncated"):
            decode(Body(b"\x90"), START + 2)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            inventory("90 0f")
