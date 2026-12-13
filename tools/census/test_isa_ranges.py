"""Byte partitions across the two mounted FXDB members."""
import csv
from pathlib import Path
import tempfile
import unittest

if __package__:
    from .isa_coverage import reconcile, write_isa_ranges
else:
    from isa_coverage import reconcile, write_isa_ranges


class IsaRanges(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.index = {}
        self.records = []

    def stage(self, member, stage, status, span, reachable):
        # Two stages may share a digest. Count both archive records.
        digest = f"{status}-{span}-{reachable}"
        gaps = "-" if reachable == "-" else ("" if reachable == span else f"{reachable}:{span}")
        self.index[member, stage] = dict(length="32", archive_code_start="105", sha256=digest)
        self.records.append(dict(member=member, stage=stage, sha256=digest, status=status,
                                 unreached_ranges=gaps,
                                 code_span=span, reachable_bytes=reachable,
                                 instructions="2" if reachable != "-" else "-",
                                 blocks="1" if reachable != "-" else "-",
                                 detail="" if status == "claimed" else "gap"))

    def scan(self):
        return write_isa_ranges(self.root, self.index, reconcile(self.index, self.records))

    def test_partition_separates_handler_status_and_unknown_bytes(self):
        self.stage("init", "0-0", "claimed", "24", "16")
        self.stage("main", "0-0", "unclaimed", "32", "12")
        self.stage("main", "0-1", "cfg_error", "24", "-")
        self.stage("main", "5-2", "decode_error", "-", "-")
        self.assertEqual(self.scan(), dict(payload_bytes=128, reachable_bytes=28,
                                          unreached_span_bytes=28, tail_bytes=8,
                                          unresolved_bytes=64))
        with (self.root / "isa_ranges.tsv").open(encoding="utf-8") as src:
            rows = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual([(r["member"], r["stage"]) for r in rows], list(self.index))
        self.assertEqual([r["status"] for r in rows], [r["status"] for r in self.records])
        self.assertEqual([r["tail_bytes"] for r in rows], ["8", "0", "0", "0"])
        self.assertEqual([r["unresolved_bytes"] for r in rows], ["0", "0", "32", "32"])
        self.assertEqual([r["sha256"] for r in rows], [r["sha256"] for r in self.records])

    def test_equal_payloads_require_equal_evidence(self):
        for member in ("init", "main"):
            self.stage(member, "0-0", "claimed", "24", "16")
        self.assertEqual(self.scan()["payload_bytes"], 64)
        self.records[1]["unreached_ranges"] = "8:16"
        with self.assertRaisesRegex(ValueError, "identical bytes"):
            self.scan()

    def test_gap_bounds_alignment_overlap_and_total(self):
        self.stage("init", "0-0", "claimed", "24", "16")
        for invalid in ("", "4:12,8:12", "8:16,8:16", "2:10", "20:28", "8:4", "4:8"):
            self.records[0]["unreached_ranges"] = invalid
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                self.scan()

    def test_alignment_is_relative_to_the_program(self):
        self.stage("main", "0-0", "claimed", "24", "16")
        for field in ("code_span", "reachable_bytes"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                row = self.records[0].copy()
                self.records[0][field] = str(int(row[field]) + 1)
                self.scan()
            self.records[0] = row
        self.index["main", "0-0"]["length"] = "33"
        with self.assertRaises(ValueError):
            self.scan()

    def test_no_partial_credit_on_failure(self):
        self.stage("main", "0-1", "cfg_error", "0", "-")
        self.assertEqual(self.scan()["unresolved_bytes"], 32)
        for span in ("36", "-4", "3"):
            with self.subTest(span=span), self.assertRaises(ValueError):
                self.records[0]["code_span"] = span
                self.scan()
        self.records[0].update(code_span="16", reachable_bytes="4")
        with self.assertRaises(ValueError):
            self.scan()
        self.records[0].update(status="decode_error", reachable_bytes="-")
        with self.assertRaises(ValueError):
            self.scan()


if __name__ == "__main__":
    unittest.main()
