import csv
import json
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .operation_gaps import audit_operations, audit_image_gaps, audit_writers
else:
    from operation_gaps import audit_operations, audit_image_gaps, audit_writers


class OperationGaps(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def scan(self, *logs):
        result = audit_operations(self.root, list(logs))
        json.dumps(result)
        with (self.root / "operation_gaps.tsv").open(encoding="utf-8", newline="") as src:
            rows = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual(len(rows), result["occurrences"])
        return result, rows

    def test_world71w_compute_item_survives_without_pass_or_blocker_join(self):
        log = self.root / "ps5-kyty-world71w.log.err"
        message = ("SkylineVice observed compute-item entry skipped: compute item entry 02499A20 "
                   "(hair mip item): SlotKey { stage: 1, table: B, slot: 1152, dword: 5 } "
                   "is a stock console view; skipped, the title continues without this dispatch")
        log.write_bytes(b"\n" * 12631 + message.encode())
        _, rows = self.scan(log)
        first = rows[0]
        self.assertEqual((first["log"], first["line"], first["va"]), (log.name, "12632", "02499A20"))
        self.assertEqual(first["classification"], "compute_entry_skipped")
        self.assertIn("slot: 1152", first["excerpt"])
        self.assertEqual(int(first["marker_char_offset"]), message.index("compute-item"))

    def test_repeated_markers_companions_long_lines_and_empty_stream(self):
        err, out, empty = (self.root / p for p in ("z.log.err", "z.log", "a.log"))
        err.write_bytes(b"recorded\r\n" + b"x" * 800 + b" draw skipped; draw skipped\rdispatch skipped")
        out.write_bytes(b"refused: missing writer\tneeds write-to-sample barrier\n"
                        b"not implemented\ntask failed\nErr(unavailable)\xff")
        empty.write_bytes(b"")
        summary, rows = self.scan(err, out, empty)
        self.assertEqual([(r["log"], r["line"]) for r in rows[:3]], [(err.name, "2"), (err.name, "2"), (err.name, "3")])
        self.assertNotEqual(rows[0]["marker_char_offset"], rows[1]["marker_char_offset"])
        self.assertIn("draw skipped", rows[0]["excerpt"])
        self.assertEqual([r["classification"] for r in rows], [
            "draw_skipped", "draw_skipped", "dispatch_skipped", "refusal", "missing_writer",
            "missing_barrier", "unimplemented", "failure", "failure", "missing_input",
        ])
        self.assertEqual(summary["per_log"][empty.name]["occurrences"], 0)
        self.assertEqual(summary["per_log"][out.name]["lines"], 4)

    def test_writer_candidates_preserve_multiplicity_and_missing_resources(self):
        log = self.root / "example.err"
        log.write_text("CS2909 needs writers [USER[0]+0x480 record=ff root=e1 generation=12, "
                       "USER[0]+0x900 record=aa] checks=[]\nCS2909 needs writers [?]\n")
        passes = {0: dict(effect_id="850", effect="water", **{"pass": "8"})}
        binding = dict(stage="5-2909", origin="USER[0]+0x480", effect_id="850", index="0",
                       status="binding", kind="SampledImage", **{"pass": "8"})
        result = audit_writers(self.root, [log], {m: ({}, passes) for m in ("init", "main")},
                               lambda path: [binding])
        self.assertEqual(result["reflection_candidates"], {"ambiguous": 1, "unmatched": 2})
        with (self.root / "writer_gaps.tsv").open() as f:
            rows = list(csv.DictReader(f, delimiter="\t"))
        self.assertEqual([r["generation"] for r in rows], ["12", "12", "-", "-"])
        self.assertEqual([r["record"] for r in rows], ["ff", "ff", "aa", "-"])

    def test_image_creation_is_only_a_same_run_candidate(self):
        a,b = self.root / "a", self.root / "b"
        create = "SkylineVice scene target 0x42486aa 2560x1440 format 0x29 usage 0x88, image 0xabc, "
        gap = "water image 0xabc lacks tracked producer"
        a.write_text(create+"\nunowned render job skipped (logged once): type 82 fn 0315CB70\n"+gap+"\n"+create+gap)
        b.write_text(gap+"\nlacks tracked producer")
        binding = dict(effect_id="44", stage="5-280", origin="USER[2]+0x130", status="binding",
                       writable="true", kind="StorageImage float", **{"pass":"14"})
        selection = dict(binding, effect="deferred_tiled", technique="ComputeClassificationTechnique",
                         variation="5", stages="5-280")
        result = audit_image_gaps(self.root,[a,b],lambda path: [selection if path.name=="passes.tsv" else binding])
        self.assertEqual(result["outcomes"],dict(candidate=1,ambiguous=1,unmatched=2))
        with (self.root/"image_gaps.tsv").open() as f:
            hits = list(csv.DictReader(f, delimiter="\t"))
        self.assertEqual([r["skip_line"] for r in hits],["2","2","2","-","-"])
        self.assertEqual({r["content"] for r in hits},{"unknown"})
        with self.assertRaisesRegex(ValueError,"CS280"):
            audit_image_gaps(self.root,[a],lambda _: [])

    def test_no_success_assumption_from_counters_or_recordings(self):
        log = self.root / "run.log"
        log.write_text("recorded CS123 failed=0 skipped=false errors: 0\n", encoding="utf-8")
        summary, rows = self.scan(log)
        self.assertEqual(rows, [])
        self.assertNotIn("success", summary)


if __name__ == "__main__":
    unittest.main()
