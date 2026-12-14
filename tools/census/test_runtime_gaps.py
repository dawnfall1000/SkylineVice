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

    def test_wet_records_are_independent(self):
        import json
        records = ["record 0 3 sets, recorded CS1446 needs write-to-sample barrier",
                   "record 1: upload unavailable", "record 2: upload unavailable",
                   "record 3 4 sets, placed gen=1 needs writer dependency"]
        def dump(items):
            return "wet packets=Ok(" + json.dumps(items) + ")"
        prior = self.root / "prior.err"
        prior.write_text(dump(records[:-1]) + dump(records[::-1]) + "wet packets=Ok([")
        self.log.write_text("prefix " + dump(records) + " suffix")
        result = audit_runtime(self.root, [prior, self.log], {})
        self.assertEqual(result["wet_packets"]["unresolved_batch"], 3)
        self.assertEqual(result["last_wet_packets"], {"needs_barrier": 1, "preflight_error": 2,
                                                     "missing_writer": 1})
        with (self.root / "wet_packets.tsv").open() as src:
            rows = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual([r["detail"] for r in rows[-4:]], records)
        self.assertEqual(rows[-1]["marker_char_offset"], "7")

    def test_latest_blockers_include_unattributed_failures_on_joined_lines(self):
        prior = self.root / "prior.err"
        prior.write_text("prior failed: old")
        self.log.write_text("skipped missing resource\nobserved model mesh recorded: type 17 masked ocean failed: clear\nerror_count=0")
        result = audit_runtime(self.root, [prior, self.log], self.events)
        self.assertEqual(result["last_blocker_candidates"], {"0": 1, "1": 1, "2": 2})
        with (self.root / "blockers.tsv").open() as src:
            rows = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual([r["priority"] for r in rows], ["0", "1", "2", "2"])
        self.assertEqual(rows[0]["line"], "2")
        self.assertEqual(int(rows[0]["marker_char_offset"]), rows[0]["excerpt"].index("failed"))
        self.assertTrue(all(r["log"] == self.log.name for r in rows))

    def test_kyty_companion_fault_survives_quiet_renderer_log(self):
        renderer = self.root / "boot.log.err"
        renderer.write_text("model inputs")
        host = renderer.with_suffix("")
        host.write_text("SkylineVice: native AMPR provider: slots rebound to the trap\nUnhandled host exception: pc=0x908bd3a40")
        result = audit_runtime(self.root, [renderer], {}, companion_logs=[host])
        self.assertEqual(result["last_blocker_candidates"], {"0": 1, "1": 1})
        self.assertEqual(result["companions"], [host.name])
        self.assertIn("0x908bd3a40", (self.root / "blockers.tsv").read_text())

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
        self.assertEqual(report["joined_markers"], {"recording": 1})
        self.assertEqual(report["unjoined_markers"], {"submission": 1, "failure": 2})
        with (self.root / "runtime_gaps.tsv").open(encoding="utf-8") as src:
            gaps = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual([r["line"] for r in gaps], ["2", "4", "4"])
        self.assertEqual(gaps[0]["marker_char_offsets"], f"failure@{len(prefix)+1},failure@{len(prefix)+9}")
        self.assertIn("failed: error", gaps[0]["excerpt"])
        self.assertIn("trap", gaps[-1]["excerpt"])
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

    def test_interleaved_records_and_unrelated_markers(self):
        body = ("observed model mesh indirect recorded: effect=surface pass=0 "
                "mesh list recorded graph=other failed submit completed present")
        self.log.write_text("first\n" + body)
        report = audit_runtime(self.root, [self.log], self.events)
        self.assertEqual(report["joined_markers"], {"recording": 1})
        self.assertEqual(report["unjoined_markers"],
                         dict(recording=1, failure=1, submission=1, completion=1, presentation=1))
        with (self.root / "runtime_gaps.tsv").open(encoding="utf-8") as src:
            gap = next(csv.DictReader(src, delimiter="\t"))
        self.assertIn(f"recording@{body.rindex('recorded')}", gap["marker_char_offsets"])
        self.assertNotIn(f"recording@{body.index('recorded')}", gap["marker_char_offsets"])

    def test_duplicate_keyword_is_ambiguous_and_unknown_kind_cannot_claim(self):
        line = "observed model mesh recorded: " * 2
        self.log.write_text("submitted\n" + line)
        self.events[("other", 1)] = [("future_submitted", self.log.name, 1)]
        report = audit_runtime(self.root, [self.log], self.events)
        self.assertEqual(report["joined_markers"], {})
        self.assertEqual(report["unjoined_markers"], dict(recording=1, submission=1))
        with (self.root / "runtime_gaps.tsv").open(encoding="utf-8") as src:
            gaps = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual(gaps[1]["marker_char_offsets"].count("recording@"), 2)

    def test_prewarm_and_refusal_do_not_swallow_diagnostics(self):
        self.log.write_text("SkylineVice shallow-coverage v1 variation=1 stage=5-1397 "
                            "hash=0e4937765c8e582e state=built submit\n"
                            "native model phase 0 refused: error unsupported\n")
        events = {("surface", 0): [("prewarm_built", self.log.name, 1),
                                   ("model_refused", self.log.name, 2)]}
        report = audit_runtime(self.root, [self.log], events)
        self.assertEqual(report["joined_markers"], dict(prewarm=1, failure=1))
        self.assertEqual(report["unjoined_markers"], dict(submission=1, failure=1, skip=1))

    def test_movie_suffix_keeps_recording_separate_from_prewarm(self):
        prefix = ("SkylineVice shallow-coverage v1 variation=1 stage=5-1397 "
                  "hash=0e4937765c8e582e state=builtbink_frame_draw movie=0x1 ")
        self.log.write_text(prefix + "hbink=0x2 decode_generation=1 decoded_frame=1 recording=3\n")
        events = {("surface", 0): [("prewarm_built", self.log.name, 1)]}
        report = audit_runtime(self.root, [self.log], events)
        self.assertEqual(report["joined_markers"], dict(prewarm=1))
        self.assertEqual(report["unjoined_markers"], dict(recording=1))
        self.log.write_text(prefix + "recording=3\n")
        with self.assertRaisesRegex(ValueError, "stale"):
            audit_runtime(self.root, [self.log], events)

    def test_reject_missing_or_stale_lines(self):
        self.log.write_text("first\n")
        with self.assertRaisesRegex(ValueError, "missing pass"):
            audit_runtime(self.root, [self.log], self.events)
        self.log.write_text("first\nsecond\n")
        with self.assertRaisesRegex(ValueError, "stale"):
            audit_runtime(self.root, [self.log], self.events)


if __name__ == "__main__":
    unittest.main()
