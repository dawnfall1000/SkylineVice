import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

if __package__:
    from . import root_sources
else:
    import root_sources


class RootSources(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.batch = Path(tmp.name)
        (self.batch / "archive").mkdir()
        self.rows = {
            "boundary.tsv": [dict(side="MIXED", va="10")],
            "boundary_edges.tsv": [dict(caller="10", call_site="11", callee="20", kind="call")],
            "edges.tsv": [dict(caller="10", site="11", target="20", kind="call")],
            "frontier.tsv": [dict(site="30", target="20", kind="jmp_short")],
            "jobs.tsv": [dict(reports="1", job_fn="30"), dict(reports="1", job_fn="40")],
            "walk.tsv": [dict(image=image, root=root) for image in ("stock", "staged")
                         for root in ("10", "20", "30")],
        }

    def check(self):
        with patch.object(root_sources, "job_entries", return_value=[(1, 16, 32)]):
            return root_sources.check_roots(self.batch, self.batch, lambda path: self.rows[path.name])

    def test_tail_and_unknown(self):
        self.assertEqual(self.check(), dict(roots=3, edges=1, observed_outside_walk=1))
        output = (self.batch / "archive/root_sources.tsv").read_text()
        self.assertIn("job_tail_candidate,observed_job", output)
        self.assertIn("observed_outside_walk", output)

    def test_equal_counts_missing_thunk_both_images(self):
        for row in self.rows["walk.tsv"]:
            if row["root"] == "30":
                row["root"] = "40"
        with self.assertRaisesRegex(ValueError, "root mismatch"):
            self.check()

    def test_substituted_edge(self):
        self.rows["edges.tsv"][0]["site"] = "12"
        with self.assertRaisesRegex(ValueError, "unexpected boundary edge"):
            self.check()


if __name__ == "__main__":
    unittest.main()
