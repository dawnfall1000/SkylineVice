import unittest

from world_draw_report import report


class WorldDrawReport(unittest.TestCase):
    def test_skipped_model_keeps_recording_failure_after_material_dump(self):
        prefix = ('SkylineVice observed model mesh draw skipped: 0009B250 phase 2: '
                  'draw omitted (no command recorded), stock draw not run: '
                  'model mesh effect=Some("standard") pass=Some(20) ' + 'x' * 900)
        error = ('mesh job frame recording: SlotKey { stage: 0, table: B, slot: 168, '
                 'dword: 446 } record=0x0: stock console view')
        line = prefix + ": " + error + "\n"
        self.assertEqual(list(report([line, line, line.replace("Some(20)", "Some(26)")])), [
            f"line 1 standard/20 skipped {error}",
            f"line 3 standard/26 skipped {error}",
        ])

    def test_unknown_skip_shape_keeps_bounded_context(self):
        line = "observed model mesh draw skipped: 00301320 " + "x" * 1000 + " no native owner"
        [entry] = report([line])
        self.assertTrue(entry.startswith("line 1 mesh skipped 00301320 "))
        self.assertTrue(entry.endswith(" no native owner"))
        self.assertLessEqual(len(entry), len("line 1 mesh skipped ") + 400)

    def test_long_error_keeps_later_resolutions_and_root_errors(self):
        line = ('observed model mesh draw skipped: model mesh effect=Some("test") pass=Some(20) ' + 'x' * 900
                + ' mesh draw assembly missing (table, slot, stage, field) '
                '[(A, 72, 0, 88)] resolved [(A, 146, 0, 110)] table A roots '
                '[(72, Error("stale [1]: changed")), (146, Resolved)]: SlotKey ...')
        self.assertEqual(list(report([line, line])), [
            'line 1 test/20 missing=[(A, 72, 0, 88)] resolved=[(A, 146, 0, 110)] '
            'roots=[(72, Error("stale [1]: changed")), (146, Resolved)]'
        ])

    def test_failed_or_repeated_draws_do_not_inflate_counts(self):
        proxy = 'mesh list recorded graph=Some(...) effect=Some("a") pass=Some(2)'
        model = 'model mesh indirect recorded: effect=b pass=20 stage=StageId'
        self.assertEqual(list(report([proxy, model, proxy, model, "model material views: c pass=21"])),
                         ["Recorded effect/pass pairs  proxy=1 model=1 b/20"])
        self.assertEqual(list(report(["0 refused"])), [])

    def test_direct_and_indirect_records_count_unique_pairs_only(self):
        lines = [
            "model material views: effect=a pass=26",
            "model mesh direct recorded: effect=b pass=26",
            "model mesh indirect recorded: effect=b pass=20",
            "model mesh direct recorded: effect=b pass=26",
        ]
        self.assertEqual(list(report(lines)), ["Recorded effect/pass pairs  proxy=0 model=2 b/20 b/26"])

    def test_geometry_and_recoverable_observations(self):
        skip = "SkylineVice observed native-material-bind-skip: unknown scalar"
        row = "model geometry snapshot: 7543300E slot=72 row=12 Span { owner: 10, bytes: 48, stride: 24 }"
        self.assertEqual(list(report([skip, skip, row, row])), [
            "line 1 unknown scalar", "Recorded effect/pass pairs  proxy=0 model=0",
            "Geometry snapshots  A72=row12/7543300E(48B,stride=24)",
        ])


if __name__ == "__main__":
    unittest.main()
