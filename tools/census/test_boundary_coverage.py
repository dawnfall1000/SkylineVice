"""GPU-free checks for reviewed boundary coverage rules; no title execution."""
import importlib.util
from pathlib import Path
import sys
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location("boundary_coverage", Path(__file__).with_name("boundary_coverage.py"))
assert SPEC is not None and SPEC.loader is not None
bc = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = bc
SPEC.loader.exec_module(bc)


class RuleTests(unittest.TestCase):
    def rule(self, classification="covered-inside", sites=(0x10, 0x20), spans=()):
        return bc.CoverageRule(classification, "reviewed", "census row", sites, spans)

    def readers(self, stage):
        original = {0x10: b"abcde", 0x20: b"12345"}
        return (lambda rva, n: original.get(rva - bc.SHIFT, b"")[:n],
                lambda rva, n: stage.get(rva - bc.SHIFT, b"")[:n])

    def test_all_arms_required(self):
        rb, rs = self.readers({0x10: b"\xe9abcd", 0x20: b"12345"})
        self.assertIsNone(bc.rule_status(self.rule(), rb, rs))
        rb, rs = self.readers({0x10: b"\xe9abcd", 0x20: b"\xe9wxyz"})
        self.assertEqual(bc.rule_status(self.rule(), rb, rs), "callee-covered-inside")

    def test_trap_missing_or_nonjump_does_not_cover(self):
        for bad in (b"\x0f\x0bxxx", b"\xccxxxx", b"\xe9", b"", b"98765"):
            with self.subTest(bad=bad):
                rb, rs = self.readers({0x10: b"\xe9abcd", 0x20: bad})
                self.assertIsNone(bc.rule_status(self.rule(), rb, rs))

    def test_unchanged_converter_jump_does_not_cover(self):
        same = lambda rva, n: b"\xe9abcd"[:n]
        self.assertIsNone(bc.rule_status(self.rule(sites=(0x10,)), same, same))
        retargeted = lambda rva, n: b"\xe9wxyz"[:n]
        self.assertIsNone(bc.rule_status(self.rule(sites=(0x10,)), same, retargeted))

    def test_stock_guard_requires_exact_bytes_in_both_images(self):
        rule = self.rule("stock-guard", (), ((0x10, b"abcde"),))
        rb, rs = self.readers({0x10: b"abcde"})
        self.assertEqual(bc.rule_status(rule, rb, rs), "callee-stock-guard")
        rb, rs = self.readers({0x10: b"abcdX"})
        self.assertIsNone(bc.rule_status(rule, rb, rs))
        missing = lambda rva, n: b""
        self.assertIsNone(bc.rule_status(rule, missing, rs))

    def test_stock_ok_and_pending(self):
        rb, rs = self.readers({})
        self.assertEqual(bc.rule_status(self.rule("stock-ok", ()), rb, rs), "callee-stock-ok")
        self.assertIsNone(bc.rule_status(self.rule("pending", ()), rb, rs))

    def test_manifest_validation(self):
        header = "callee\tclass\treason\tevidence_site\tpatched_sites\tstock_spans\n"
        for row in (
            "00000010\tcovered-inside\treviewed\trow\t\t\n",
            "00000010\tstock-guard\treviewed\trow\t\t\n",
            "0000001Z\tstock-ok\treviewed\trow\t\t\n",
            "00000010\twrong\treviewed\trow\t\t\n",
            "00000010\tstock-ok\t\trow\t\t\n",
            "00000010\tstock-ok\treviewed\trow\t\t00000010:abc\n",
            "00000010\tstock-ok\treviewed\trow\t\t\n" * 2,
        ):
            with self.subTest(row=row), tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp) / "covered.tsv"
                path.write_text(header + row, encoding="utf-8")
                with self.assertRaises(ValueError):
                    bc.load_rules(path)

    def test_checked_in_manifest_is_conservative(self):
        rules = bc.load_rules(bc.ROOT / "docs/engine/boundary-coverage/covered.tsv")
        for callee in (0x011DE090, 0x0633D990):
            self.assertEqual(rules[callee].classification, "pending")
        self.assertIn(0x01BCBD6D, rules[0x01BCBCD0].patched_sites)
        self.assertIn(0x040D425A, rules[0x040D4180].patched_sites)
        for rule in rules.values():
            if rule.classification == "stock-guard":
                self.assertTrue(rule.stock_spans)


class EntryTests(unittest.TestCase):
    def test_only_reviewed_whole_entries_exclude_body(self):
        rb = lambda rva, n: b"abcde"[:n]
        rs = lambda rva, n: b"\xe9abcd"[:n] if rva == 0x10 + bc.SHIFT else rb(rva, n)
        for scope in ("observer", "partial", "whole", None):
            cuts = {} if scope is None else {0x10: bc.EntryCut(scope, b"abcde")}
            with self.subTest(scope=scope):
                self.assertEqual(bc.edge_status(0x10, 0x20, 0x30, rb, rs, cuts, {}, set()),
                                 "caller-entry-cut" if scope == "whole" else "UNCOVERED")
                self.assertEqual(bc.edge_status(0x30, 0x20, 0x10, rb, rs, cuts, {}, set()),
                                 "callee-entry-cut" if scope == "whole" else "UNCOVERED")

    def test_probe_at_site_is_not_a_site_arm(self):
        rb = lambda r, n: b"abcde"[:n]
        rs = lambda r, n: b"\xe9abcd"[:n]
        cuts = {0x10: bc.EntryCut("observer", b"abcde")}
        self.assertEqual(bc.edge_status(0x10, 0x10, 0x20, rb, rs, cuts, {}, set()), "UNCOVERED")

    def test_whole_entry_requires_verified_stock_and_jump(self):
        cuts = {0x10: bc.EntryCut("whole", b"abcde")}
        rb = lambda rva, n: b"abcde"[:n]
        for staged in (b"abcde", b"\x0f\x0bxxx", b"\xe9", b""):
            self.assertFalse(bc.whole_entry_installed(0x10, cuts, rb, lambda r, n: staged))
        self.assertFalse(bc.whole_entry_installed(0x10, cuts, lambda r, n: b"wrong",
                                                lambda r, n: b"\xe9abcd"))

    def test_known_probe_and_partial_manifest(self):
        cuts = bc.load_entry_cuts(bc.ROOT / "docs/engine/boundary-coverage/entry-cuts.tsv")
        self.assertEqual(cuts[0x05309A50].scope, "observer")
        self.assertEqual(cuts[0x05308C40].scope, "partial")
        self.assertEqual(cuts[0x011EBD40].scope, "whole")


if __name__ == "__main__":
    unittest.main()
