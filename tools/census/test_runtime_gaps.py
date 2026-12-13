"""Runtime evidence reconciliation without a title dump."""
import csv
import hashlib
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .runtime_gaps import audit_runtime, EXCERPT
else:
    from runtime_gaps import audit_runtime, EXCERPT


class RuntimeGaps(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.log = self.root / "boot.err"
        self.events = {("surface", 0): [("model_recorded", self.log.name, 2)]}

    def test_partition(self):
        data = (b"other text\xff\r\nobserved model mesh indirect recorded:\r"
                b"native model phase 0 refused: no identity\n"
                b"unowned render job skipped, record completed by the stock consumer tail\n"
                b"vkQueueSubmit2 vkQueuePresentKHR\n"
                b"recorded with no pass\n"
                + b"x" * 800 + b"\t(T0) failed: water scene needs epoch wait")
        self.log.write_bytes(data)
        report = audit_runtime(self.root, [self.log], self.events)
        self.assertEqual(report["inputs"]["boot.err"]["sha256"], hashlib.sha256(data).hexdigest())
        self.assertEqual([report[k] for k in ("lines", "joined", "unmatched", "unclassified")], [7, 1, 5, 1])
        self.assertEqual(report["unjoined_markers"]["failure"], 2)
        with (self.root / "runtime_gaps.tsv").open(encoding="utf-8") as src:
            rows = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual([r["line"] for r in rows], ["3", "4", "5", "6", "7"])
        self.assertIn("skip", rows[1]["unjoined_markers"])
        self.assertIn("completion", rows[1]["unjoined_markers"])
        self.assertEqual(rows[2]["unjoined_markers"], "submission,presentation")
        self.assertIn("failed", rows[-1]["excerpt"])
        self.assertLessEqual(len(rows[-1]["excerpt"]), EXCERPT)

    def test_reject_ambiguous_basename(self):
        with self.assertRaisesRegex(ValueError, "duplicate boot log"):
            audit_runtime(self.root, [self.log, self.root / "prior/BOOT.err"], {})

    def test_index_preserves_late_joined_failures_and_exact_source_locations(self):
        prefix = "é recorded " + "x" * (EXCERPT * 3)
        body = (prefix + " failed: error").encode("utf-8")
        raw = [b"\xff", body, b"", b"submit " + b"x" * EXCERPT + b" trap"]
        data = raw[0] + b"\r\n" + body + b"\r\n\n" + raw[-1] + b"\r"
        self.log.write_bytes(data)
        report = audit_runtime(self.root, [self.log], self.events)
        self.assertEqual(report["joined_markers"], {"recording": 1, "failure": 1})
        self.assertEqual(report["unjoined_markers"], {"submission": 1, "failure": 1})
        with (self.root / "runtime_lines.tsv").open(encoding="utf-8", newline="") as src:
            rows = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual([r["status"] for r in rows], ["unclassified", "joined", "unclassified", "unmatched"])
        for n, (r, expected) in enumerate(zip(rows, raw, strict=True), 1):
            self.assertEqual((r["log"], r["line"]), ("boot.err", str(n)))
            start, length = int(r["byte_offset"]), int(r["byte_length"])
            self.assertEqual(data[start:start + length], expected)
            self.assertEqual(r["sha256"], hashlib.sha256(expected).hexdigest())
        self.assertEqual([rows[1][k] for k in ("kind", "effect", "pass")], ["model_recorded", "surface", "0"])
        self.assertEqual(rows[1]["marker_char_offsets"],
                         f"recording@2,failure@{len(prefix)+1},failure@{len(prefix)+9}")
        self.assertEqual(rows[3]["marker_char_offsets"], f"submission@0,failure@{EXCERPT+8}")
        self.assertEqual(rows[2]["marker_char_offsets"], "")

    def test_reject_missing_or_stale_lines(self):
        self.log.write_text("first\n")
        with self.assertRaisesRegex(ValueError, "missing pass"):
            audit_runtime(self.root, [self.log], self.events)
        self.log.write_text("first\nsecond\n")
        with self.assertRaisesRegex(ValueError, "stale"):
            audit_runtime(self.root, [self.log], self.events)


if __name__ == "__main__":
    unittest.main()
