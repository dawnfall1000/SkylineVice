import csv
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .job_coverage import audit_jobs
else:
    from job_coverage import audit_jobs


class JobCoverage(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        graph = self.root / "crates/sv-frame/src/frame_graph"
        graph.mkdir(parents=True)
        self.table = graph / "job_table.rs"
        self.table.write_text(
            "pub static JOB_TABLE: [JobRow; 3] = [\n"
            "JobRow { job_type: 32, enqueue_fn: 0x11, job_fn: 0x011F50E0, },\n"
            "JobRow { job_type: 32, enqueue_fn: 0x12, job_fn: 0x011F50E0, },\n"
            "JobRow { job_type: 33, enqueue_fn: 0x13, job_fn: 0x011F5060, },\n];"
        )
        (graph / "jobs.rs").write_text(
            'pub static STOCK_JOBS: [(u32, &str); 1] = [(0x011F5060, "stock"),];'
        )
        self.log = self.root / "boot.err"
        self.output = self.root / "archive"

    def skip(self, kind, fn):
        return f"frame graph: unowned render job skipped (logged once): type {kind} fn {fn} arg 0x0 flags 0x0\n"

    def test_table_is_not_ownership(self):
        totals = audit_jobs(self.root, self.output, [])
        self.assertEqual(totals["stock"], 1)
        self.assertEqual(totals["ownership_unverified"], 1)
        self.assertEqual(totals["table_rows"], 3)
        self.assertEqual(totals["pairs"], 2)

    def test_unknown_pair_and_repeated_observations(self):
        self.log.write_text("first\n" + self.skip(32, "011F50E0") * 2 +
                            self.skip(65, "02E33460") + self.skip(65, "011F50E0"))
        totals = audit_jobs(self.root, self.output, [self.log])
        self.assertEqual(totals["observed_skipped_outside_table"], 2)
        self.assertEqual(totals["observed_skipped"], 1)
        self.assertEqual(totals["skip_reports"], 4)
        with (self.output / "jobs.tsv").open(encoding="utf-8") as file:
            rows = list(csv.DictReader(file, delimiter="\t"))
        self.assertEqual(len(rows), 4)
        self.assertEqual(rows[0]["first_skip"], f"{self.log}:2")
        self.assertEqual(rows[0]["skip_reports"], "2")
        self.assertEqual(rows[0]["table_rows"], "2")

    def test_stitched_jobs_keep_local_outcome_and_log_identity(self):
        prefix = self.skip(32, "011F50E0").rstrip() + " next "
        self.log.write_text("first\n" + prefix + "type 65 fn 02e33460\n")
        current = self.root / "current.err"
        current.write_text("refused render job: type 32 fn 011F50E0\n")
        companion = self.root / "current.out"
        companion.write_text("")
        totals = audit_jobs(self.root, self.output, [self.log, current, companion])
        self.assertEqual(totals["events"], 3)
        self.assertEqual(totals["skip_reports"], 1)
        self.assertEqual(totals["per_log"], {"boot.err": 2, "current.err": 1, "current.out": 0})
        with (self.output / "job_events.tsv").open(encoding="utf-8") as file:
            rows = list(csv.DictReader(file, delimiter="\t"))
        self.assertEqual([r["outcome"] for r in rows], ["skipped", "unclassified", "refused"])
        self.assertEqual(rows[1], dict(log="boot.err", line="2", marker_char_offset=str(len(prefix)),
                                       job_type="65", job_fn="02E33460", outcome="unclassified"))
        self.assertEqual(rows[2]["log"], current.name)
        self.assertIn("unclassified@", (self.output / "jobs.tsv").read_text())

    def test_duplicate_basename(self):
        with self.assertRaisesRegex(ValueError, "duplicate job log basename"):
            audit_jobs(self.root, self.output, [self.log, self.root / "other" / "BOOT.err"])

    def test_skip_contradictions(self):
        for line, reason in [(self.skip(65, "011F5060"), "stock job"),
                             (self.skip(32, "011F50E0") + "unowned render job skipped", "malformed")]:
            self.log.write_text(line)
            with self.assertRaisesRegex(ValueError, reason):
                audit_jobs(self.root, self.output, [self.log])

    def test_native_failure_outside_table(self):
        self.log.write_text("native render job T0 failed: type 1 fn 0369E580 arg 0x0 flags 0x0\n")
        totals = audit_jobs(self.root, self.output, [self.log])
        self.assertEqual(totals["observed_outside_table"], 1)
        self.assertIn("native_failed@", (self.output / "jobs.tsv").read_text())

    def test_partial_static_parse(self):
        self.table.write_text(self.table.read_text().replace("; 3", "; 4"))
        with self.assertRaisesRegex(ValueError, "incomplete JOB_TABLE"):
            audit_jobs(self.root, self.output, [])


if __name__ == "__main__":
    unittest.main()
