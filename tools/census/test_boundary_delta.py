"""Compare staged boundary snapshots without depending on local PE files."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
try:
    import boundary_delta
finally:
    del sys.path[0]


def edge(site, status="UNCOVERED", target="011F7180", caller="00136AA0", kind="call"):
    return f"{caller}\t{site:08X}\t{target}\t{kind}\t{status}\n"


class BoundaryDeltaTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.before = Path(directory.name) / "before.tsv"
        self.after = Path(directory.name) / "after.tsv"

    def snapshots(self, before, after):
        header = "caller\tsite\ttarget\tkind\tstatus\n"
        for path, rows in [(self.before, before), (self.after, after)]:
            path.write_text(header + "".join(rows), encoding="utf-8")
        return [str(self.before), str(self.after)]

    def test_unchanged_reordered_rows_and_top_limit(self):
        rows = [edge(0x136AB3, target="0386BC10"), edge(0x136AB8), edge(0x136ABD),
                edge(0x136AC2, "callee-entry-cut")]
        args = self.snapshots(rows, reversed(rows))
        out = StringIO()
        with redirect_stdout(out):
            boundary_delta.main([*args, "--top", "1"])
        lines = out.getvalue().splitlines()
        self.assertIn("before 1/4 (25.00%) uncovered=3", lines)
        self.assertIn("after 1/4 (25.00%) uncovered=3", lines)
        self.assertEqual([s for s in lines if s.startswith("still-uncovered ")],
                         ["still-uncovered 011F7180 count=2"])
        self.assertFalse(any(s.startswith("transition ") for s in lines))

    def test_gains_and_losses_group_by_target_and_status(self):
        sites = [0x136AB3, 0x136AB8, 0x136ABD, 0x136AC2]
        self.snapshots([edge(s) for s in sites],
                       [edge(s, "site-arm") for s in sites[:2]]
                       + [edge(sites[2], "callee-covered-inside"), edge(sites[3])])
        gains = boundary_delta.compare(self.before, self.after)
        self.assertIn("delta +3 (+75.00 pp)", gains)
        self.assertIn("transition 011F7180 UNCOVERED -> site-arm count=2", gains)
        self.assertIn("transition 011F7180 UNCOVERED -> callee-covered-inside count=1", gains)
        losses = boundary_delta.compare(self.after, self.before)
        self.assertIn("delta -3 (-75.00 pp)", losses)
        self.assertIn("transition 011F7180 site-arm -> UNCOVERED count=2", losses)
        self.assertIn("still-uncovered 011F7180 count=1", losses.splitlines())

    def test_offsetting_changes_and_covered_reclassification(self):
        self.snapshots([edge(0x136AB3), edge(0x136AB8, "site-arm", target="0386BC10"),
                        edge(0x136ABD, "callee-entry-cut")],
                       [edge(0x136AB3, "site-arm"), edge(0x136AB8, target="0386BC10"),
                        edge(0x136ABD, "site-arm")])
        report = boundary_delta.compare(self.before, self.after)
        self.assertIn("after 2/3 (66.67%) uncovered=1", report)
        self.assertIn("delta +0 (+0.00 pp)", report)
        self.assertIn("transition 011F7180 UNCOVERED -> site-arm count=1", report)
        self.assertIn("transition 0386BC10 site-arm -> UNCOVERED count=1", report)
        self.assertIn("transition 011F7180 callee-entry-cut -> site-arm count=1", report)
        self.assertNotIn("still-uncovered ", report)

    def test_duplicate_or_stale_site_rejected_before_output(self):
        original = edge(0x136AB3)
        cases = [[original, original], [edge(0x136AB8)], [edge(0x136AB3, kind="jmp")],
                 [edge(0x136AB3, caller="00136A90")], [edge(0x136AB3, target="0386BC10")],
                 [original, edge(0x136AB8)], [edge(0x136AB3, "unknown")]]
        for rows in cases:
            for before, after in (([original], rows), (rows, [original])):
                with self.subTest(before=before, after=after):
                    args = self.snapshots(before, after)
                    out, err = StringIO(), StringIO()
                    with redirect_stdout(out), redirect_stderr(err), self.assertRaises(SystemExit) as ex:
                        boundary_delta.main(args)
                    self.assertEqual(ex.exception.code, 2)
                    self.assertEqual(out.getvalue(), "")
                    self.assertIn("error:", err.getvalue())


if __name__ == "__main__":
    unittest.main()
