"""Synthetic row 234 diagnostics, independent of title files."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
try:
    import tile_binding_delta as delta
finally:
    del sys.path[0]


A = "t11g1v1@063D52AB/r101/PS6336"
B = "t12g1v1@063D52AB/r102/PS6337"


def slot(name):
    return f"Some(SlotKey {{ stage: 0, table: {name[0]}, slot: {name[1:]}, dword: 44 }})"


def row(draws, missing, resolved=(), suffix=""):
    errors = [f"{i} STORAGE_BUFFER {slot(s)}: refusal at {slot(s)}" for i, s in enumerate(missing)]
    ready = ", ".join(f"({i}, STORAGE_BUFFER, {slot(s)})"
                      for i, s in enumerate(resolved, len(errors)))
    return (f"mainview: MV-14 row 234 omitted {len(draws)} draws [{' '.join(draws)}] "
            f"because inputs: tiled pixel tables Err(MV-14 incoming bindings {json.dumps(errors)} "
            f"(resolved [{ready}]){suffix}), scene Ok([])\n")


def end(omitted):
    return (f"mainview: MV-14 row 234 groups 0,1,2 recorded {180 - omitted} indirect draws, "
            f"omitted {omitted} on FrameGeneration {{ epoch: 1336 }} 0x1234. No pass receipt\n")


class TileBindingTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.path = Path(directory.name) / "report.log"

    def read(self, text):
        self.path.write_text(text, encoding="utf-8")
        return delta.first_report(self.path)

    def test_grouped_draws_and_repeated_error_text_only_count_once_per_draw(self):
        unrelated = f"MV-14 row 234 omitted 1 draws [{A}] because unverified light reader\n"
        report = self.read(row([A, B], ["A490"], ["F9"]) + unrelated + end(3)
                           + row([B], ["B1"]) + end(1))
        self.assertEqual(delta.totals(report), {
            "binding_lines": 1, "complete_pixel_tables": 0, "draw_occurrences": 2, "unique_draws": 2,
            "missing_unique": 1, "missing_occurrences": 2,
            "empty_scene_reported_draws": 0, "empty_scene_occurrences": 0,
            "empty_scene_by_slot": {},
        })
        self.assertEqual(report.resolved[(B, 1), ("F", 9)], 1)

    def test_complete_table_is_evidence_for_draw_only(self):
        before = self.read(row([A, B], ["B495"]) + end(2))
        ready = (f"MV-14 row 234 omitted 2 draws [{A} {B}] because inputs: "
                 "tiled pixel tables Ok(Incoming { native: {2: buffer}, empty_scene: {3} }), scene Err(no mask)\n")
        after = self.read(ready + end(2))
        result = delta.compare(before, after)
        self.assertTrue(result["same_draw_occurrences"])
        self.assertEqual(result["after"]["complete_pixel_tables"], 2)
        self.assertEqual(result["fully_proved_gains"], [])
        self.assertEqual(result["unproved_disappearances"], ["B495"])
        with self.assertRaises(ValueError):
            self.read(ready.replace("empty_scene", "truncated") + end(2))

    def test_empty_scene_maps_draw_local_indices_and_counts_each_demand(self):
        grouped = row([A, B], ["B1"], ["B7", "F2", "B7"], " empty_scene={41, 56}")
        grouped = grouped.replace("(1, STORAGE", "(41, STORAGE").replace("(3, STORAGE", "(56, STORAGE")
        repeated = row([A], ["B1"], ["A9"], " empty_scene={41}").replace("(1, STORAGE", "(41, STORAGE")
        report = self.read(grouped + repeated + end(3))
        totals = delta.totals(report)
        self.assertEqual(totals["empty_scene_reported_draws"], 3)
        self.assertEqual(totals["empty_scene_occurrences"], 5)
        self.assertEqual(totals["empty_scene_by_slot"], {"B7": 4, "A9": 1})
        self.assertEqual(report.resolved[(A, 1), ("B", 7)], 2)

    def test_empty_scene_keeps_gain_rules_and_distinguishes_legacy_reports(self):
        before = self.read(row([A, B], ["A3", "B4"]) + end(2))
        after = self.read(row([A], ["B4"], ["A3"], " empty_scene={1}")
                          + row([B], ["B4"], ["A3"], " empty_scene={}") + end(2))
        result = delta.compare(before, after)
        self.assertEqual(result["before"]["empty_scene_reported_draws"], 0)
        self.assertEqual(result["after"]["empty_scene_reported_draws"], 2)
        self.assertEqual(result["after"]["empty_scene_by_slot"], {"A3": 1})
        self.assertEqual(result["fully_proved_gains"], ["A3"])

    def test_rejects_malformed_or_unmatched_empty_scene_indices(self):
        for suffix in (" empty_scene=", " empty_scene=[]", " empty_scene={1",
                       " empty_scene={1, }", " empty_scene={1} junk", " empty_scene={x}",
                       " empty_scene={1, 1}", " empty_scene={0}", " empty_scene={1, 8}"):
            with self.subTest(suffix=suffix), self.assertRaisesRegex(ValueError, "empty_scene"):
                self.read(row([A], ["B4"], ["A3"], suffix) + end(1))
        duplicate = row([A], ["B4"], ["A3", "B5"], " empty_scene={1}")
        with self.assertRaisesRegex(ValueError, "duplicate resolved binding"):
            self.read(duplicate.replace("(2, STORAGE", "(1, STORAGE") + end(1))

    def test_group_order_can_change_and_gains_need_all_explicit_resolutions(self):
        before = self.read(row([A, B], ["B2", "F1", "A8"], ["B7"]) + end(2))
        after = self.read(row([B], ["B7", "A8"], ["B2", "F1"])
                          + row([A], ["A8"], ["B2", "B7"]) + end(2))
        result = delta.compare(before, after)
        self.assertTrue(result["same_draw_occurrences"])
        self.assertEqual(result["fully_proved_gains"], ["B2"])
        self.assertEqual(result["unproved_disappearances"], ["F1"])
        self.assertEqual(result["new_missing"], ["B7"])
        self.assertEqual(result["regressions"], ["B7"])

    def test_repeated_draw_occurrences_cannot_share_one_resolution(self):
        before = self.read(row([A], ["A3"]) + row([A], ["A3"]) + end(2))
        after = self.read(row([A], ["B1"], ["A3"]) + row([A], ["B1"]) + end(2))
        result = delta.compare(before, after)
        self.assertTrue(result["same_draw_occurrences"])
        self.assertEqual(result["fully_proved_gains"], [])
        self.assertEqual(result["before"]["unique_draws"], 1)
        self.assertEqual(result["before"]["draw_occurrences"], 2)

    def test_multiplicity_change_withholds_all_gains(self):
        before = self.read(row([A, B], ["A3"]) + row([B], ["B4"]) + end(3))
        after = self.read(row([A, B], ["B4"], ["A3"]) + end(2))
        result = delta.compare(before, after)
        self.assertFalse(result["same_draw_occurrences"])
        self.assertEqual(result["removed_draws"], [(B, 2)])
        self.assertEqual(result["fully_proved_gains"], [])
        self.assertEqual(delta.compare(after, before)["added_draws"], [(B, 2)])

    def test_regression_can_hide_inside_an_existing_missing_slot(self):
        before = self.read(row([A], ["B2"]) + row([B], ["F3"], ["B2"]) + end(2))
        after = self.read(row([A], ["B2"]) + row([B], ["F3", "B2"]) + end(2))
        result = delta.compare(before, after)
        self.assertEqual(result["new_missing"], [])
        self.assertEqual(result["regressions"], ["B2"])

    def test_invalid_or_partial_first_report_is_rejected(self):
        line = row([A], ["B4"], ["A2"])
        for bad in ("", line, end(0), line + end(2), line + end(1).replace("179", "178"),
                    line.replace("1 draws", "2 draws") + end(1),
                    line.replace(A, "broken") + end(1),
                    line.replace("table: B", "table: Z") + end(1),
                    line.replace("slot: 2", "slot: x") + end(1),
                    line.split(" (resolved")[0] + "\n" + end(1),
                    line.split("])")[0] + "\n" + end(1),
                    row([A], []) + end(1), line + end(2) + line + end(1)):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                self.read(bad)

    def test_cli_accepts_two_paths_and_reports_bad_input(self):
        path = self.path.with_name("after.log")
        self.path.write_text(row([A], ["A1"]) + end(1), encoding="utf-8")
        path.write_text(row([A], ["B4"], ["A1"]) + end(1), encoding="utf-8")
        out = StringIO()
        with redirect_stdout(out):
            self.assertEqual(delta.main([str(self.path), str(path)]), 0)
        self.assertEqual(json.loads(out.getvalue())["fully_proved_gains"], ["A1"])
        path.write_text("", encoding="utf-8")
        with redirect_stderr(StringIO()):
            self.assertEqual(delta.main([str(self.path), str(path)]), 2)


if __name__ == "__main__":
    unittest.main()
