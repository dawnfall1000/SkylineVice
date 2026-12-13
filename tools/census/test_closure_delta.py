"""Stock and staged inventories must agree with the receipt independently."""
import csv
import gzip
import unittest
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory

if __package__:
    from .closure_delta import write_delta
else:
    from closure_delta import write_delta


class ClosureDeltaTests(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.batch = Path(tmp.name)
        self.output = self.batch / "archive" / "closure_delta.tsv"

    def graph(self, lines, header="image\tsite\tkind\ttarget"):
        with gzip.open(self.batch / "direct_closure.tsv.gz", "wt", encoding="ascii") as f:
            f.write(header + "\n")
            for line in lines:
                f.write(line.replace(" ", "\t") + "\n")

    def test_union_retains_persistent_frontiers_and_changed_targets(self):
        lines = [
            "stock 00000000 call 00000001", "stock 00000001 indirect_call -",
            "stock 00000002 invalid -", "stock 00000003 special -",
            "stock 00000004 return -", "stock 00000005 indirect_jump -",
            "stock 00000006 conditional 00000000", "stock 00000007 return -",
            "staged FFFFFFFFFFFFFFFF outside -", "staged 00000007 return -",
            "staged 00000006 jump 00000000", "staged 00000004 special -",
            "staged 00000003 return -", "staged 00000002 indirect_jump -",
            "staged 00000001 indirect_call -", "staged 00000000 call 00000000",
        ]
        self.graph(lines)
        expected = {image: dict(Counter(line.split()[2] for line in lines if line.startswith(image)))
                    for image in ("stock", "staged")}
        report = write_delta(self.batch, expected)
        self.assertEqual(report, {
            "union_sites": 9, "rows": 8, "changed_sites": 7,
            "unresolved": {"stock": 4, "staged": 4},
            "statuses": {"persistent_unresolved": 2, "changed": 2, "stock_only": 1,
                         "staged_only": 1, "was_unresolved": 1, "became_unresolved": 1},
        })
        with self.output.open(encoding="ascii") as f:
            rows = list(csv.reader(f, delimiter="\t"))
        self.assertEqual(rows[0], ["site", "stock_kind", "stock_target", "staged_kind", "staged_target", "status"])
        self.assertEqual(rows[1], ["00000000", "call", "00000001", "call", "00000000", "changed"])
        self.assertEqual(rows[2][-1], "persistent_unresolved")
        self.assertEqual(rows[3][-1], "persistent_unresolved")
        self.assertEqual(rows[6], ["00000005", "indirect_jump", "-", "-", "-", "stock_only"])
        self.assertEqual(rows[-1], ["FFFFFFFFFFFFFFFF", "-", "-", "outside", "-", "staged_only"])
        self.assertEqual(len(rows), 9)
        self.graph(reversed(lines))
        original = self.output.read_bytes()
        self.assertEqual(write_delta(self.batch, expected), report)
        self.assertEqual(self.output.read_bytes(), original)

    def test_bad_rows_and_receipts_are_rejected_before_publication(self):
        good = ["stock 00000000 return -", "staged 00000000 call 00000000"]
        counts = {"stock": {"return": 1}, "staged": {"call": 1}}
        self.graph(good, header="image\tsite\ttarget\tkind")
        with self.assertRaisesRegex(ValueError, "header"):
            write_delta(self.batch, counts)
        for line, reason in [
            ("stock 00000000 return -", "duplicate"), ("new 00000001 return -", "invalid image"),
            ("staged XYZ call 00000001", "site"), ("stock 00000001 branch -", "kind"),
            ("staged 00000001 call -", "target"), ("staged 00000001 jump 1", "target"),
            ("stock 00000001 conditional XYZ", "target"), ("stock 00000001 return 00000002", "target"),
            ("stock 00000001 return", "four fields"), ("stock 00000001 return - extra", "four fields"),
        ]:
            with self.subTest(line=line), self.assertRaisesRegex(ValueError, reason):
                self.graph([*good, line])
                write_delta(self.batch, counts)
        self.graph(good)
        for expected in [
            {"stock": {"return": 1}}, {**counts, "staged": {}},
            {**counts, "stock": {"return": True}}, {**counts, "staged": {"call": 2}},
            {"stock": {"call": 1}, "staged": {"return": 1}},
        ]:
            with self.subTest(expected=expected), self.assertRaises(ValueError):
                write_delta(self.batch, expected)
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
