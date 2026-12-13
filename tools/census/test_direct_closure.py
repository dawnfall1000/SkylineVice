"""Synthetic x86-64 control-flow fixtures for the transitive boundary scan."""
import unittest

if __package__:
    from .direct_closure import scan
else:
    from direct_closure import scan


class DirectClosureTests(unittest.TestCase):
    def check_flow(self, code, roots, expected):
        base = 0x401000
        transfers = scan(bytes.fromhex(code), base, {base + r for r in roots})
        # Ignore traversal order but catch a repeated transfer at a shared site.
        self.assertCountEqual(
            transfers,
            [(base + site, kind, None if target is None else base + target)
             for site, kind, target in expected],
        )

    def test_two_roots_share_mutually_recursive_callees(self):
        self.check_flow(
            "e8 07 00 00 00 c3 "  #  0 calls 12
            "e8 01 00 00 00 c3 "  #  6 calls 12
            "e8 01 00 00 00 c3 "  # 12 calls 18
            "e8 f5 ff ff ff c3",  # 18 calls 12
            {0, 6},
            [(0, "call", 12), (5, "return", None),
             (6, "call", 12), (11, "return", None),
             (12, "call", 18), (17, "return", None),
             (18, "call", 12), (23, "return", None)],
        )

    def test_conditional_arms_rejoin_and_jump_skips_padding(self):
        self.check_flow(
            "75 06 e9 03 00 00 00 cc ff d0 c3",
            {0},
            [(0, "conditional", 8), (2, "jump", 10),
             (8, "indirect_call", None), (10, "return", None)],
        )

    def test_indirect_call_resumes_but_indirect_jump_ends_path(self):
        self.check_flow("ff d0 ff e0 c3", {0},
                        [(0, "indirect_call", None), (2, "indirect_jump", None)])

    def test_external_call_preserves_return_and_external_jump_stops(self):
        self.check_flow(
            "e8 fa ff ff ff e9 00 00 00 00",
            {0},
            [(0, "call", -1), (-1, "outside", None),
             (5, "jump", 10), (10, "outside", None)],
        )

    def test_trap_and_truncated_instruction_are_distinct_exits(self):
        self.check_flow("75 02 cc c3 e8 00", {0},
                        [(0, "conditional", 4), (2, "special", None),
                         (4, "invalid", None)])


if __name__ == "__main__":
    unittest.main()
