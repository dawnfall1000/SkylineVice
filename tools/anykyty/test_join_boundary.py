import tempfile
import unittest
from pathlib import Path

if __package__:
    from .join_boundary import join, with_briefs
else:
    from join_boundary import join, with_briefs


class JoinBoundaryTest(unittest.TestCase):
    def test_owner_evidence_is_separate_from_trace(self):
        root = self.root / "briefs"
        root.mkdir()
        entry = dict(entry="10", evidence="executing")
        with self.assertRaises(ValueError):
            with_briefs([entry], root)
        tsv = "entry\tproducer\tstatus\tevidence\tbrief\n10\tAA\tpartial\tselector\tdraw\n"
        (root / "one.tsv").write_text(tsv, encoding="utf-8")
        row, = with_briefs([entry], root)
        self.assertEqual((row["evidence"], row["owner_evidence"]), ("executing", "selector"))
        (root / "two.tsv").write_text(tsv, encoding="utf-8")
        with self.assertRaises(ValueError):
            with_briefs([entry], root)

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "backwalk").mkdir()
        (self.root / "backwalk/producers.tsv").write_text(
            "producer\ttarget_funcs\nAA\t10,20\nindirect\t10\n", encoding="utf-8")
        (self.root / "run5final-uncovered-entries.tsv").write_text(
            "executing_samples\tstack_samples\tlive_sites\tuncovered_sites\tentry\tname\tevidence\n"
            "4\t6\t1\t2\t10\tfirst\texecuting\n"
            "1\t1\t0\t1\t20\tsecond\texecuting\n"
            "0\t9\t1\t1\t30\tthird\ton-stack\n"
            "0\t0\t0\t1\t40\tfourth\tnot-seen\n", encoding="utf-8")
        (self.root / "run5final-uncovered-sites.tsv").write_text(
            "caller\tsite\tcallee\tsite_samples\n"
            "A\tB\t10\t5\nA\tC\t10\t0\nA\tD\t20\t0\n"
            "A\tE\t30\t2\nA\tF\t40\t0\n", encoding="utf-8")
        self.current = self.root / "census.tsv"
        self.current.write_text(
            "caller\tcall_site\tcallee\tstatus\n"
            "0a\tB\t10\tUNCOVERED\n9\tC\t10\tUNCOVERED\n"
            "A\tD\t10\tUNCOVERED\nA\tE\t30\tUNCOVERED\n", encoding="utf-8")

    def test_exact_join_and_leads(self):
        first, second = join(self.current, self.root)
        self.assertEqual(first["executing_samples"], "4")
        self.assertEqual(first["stack_samples"], "6")
        self.assertEqual(first["remaining_sites"], 1)
        self.assertEqual(first["new_sites"], 2)
        self.assertEqual(first["remaining_live_sites"], 1)
        self.assertEqual(first["remaining_site_samples"], 5)
        self.assertEqual(first["producer_leads"], "AA | indirect")
        self.assertEqual(second["entry"], "20")
        self.assertEqual(second["remaining_sites"], 0)
        self.assertEqual(second["new_sites"], 0)

    def test_duplicate_edge(self):
        with self.current.open("a", encoding="utf-8") as stream:
            stream.write("A\tb\t0010\tUNCOVERED\n")
        with self.assertRaisesRegex(ValueError, "duplicate edge"):
            list(join(self.current, self.root))

    def test_missing_header(self):
        self.current.write_text("", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "missing columns"):
            list(join(self.current, self.root))


if __name__ == "__main__":
    unittest.main()
