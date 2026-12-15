import unittest

if __package__:
    from .wind_groups import UNKNOWN, report, summarize
else:
    from wind_groups import UNKNOWN, report, summarize


def loss(changed, cap=6):
    detail = "stage=0-6682 draw=0"
    if cap is not None:
        detail += f" groups_cap={cap}"
    return f"SkylineVice GPU device lost: wind probe #221 frame 467 changed={changed} | {detail} sel=37\n"


def lane(index, v73=1, v15=0x100, v71=0, progress=1):
    return f"wind_lane index={index} v73={v73} v15={v15} v71={v71} progress={progress}\n"


class WindGroups(unittest.TestCase):
    def test_extent_uses_actual_bound_stride_and_whole_four_word_fetch(self):
        header = loss(3).strip() + " binding_stride_range=[(117, 4, 8), (17, 32, 80)]"
        _, exact, exceeds, inactive, *_ = report([header, lane(0, 2), lane(128, 3),
                                                  lane(256, UNKNOWN, UNKNOWN, UNKNOWN, 2)])
        self.assertIn("binding17_end=80/80 stride=32 exceeds_range=0", exact)
        self.assertIn("binding17_end=112/80 stride=32 exceeds_range=1", exceeds)
        self.assertIn("binding17_end=unknown", inactive)
        for detail in ["", " binding_stride_range=[(17, 0, 8)]",
                       " binding_stride_range=[(17, 4, 8), (17, 4, 8)]"]:
            group = list(report([loss(1).strip() + detail, lane(0)]))[1]
            self.assertIn("binding17_end=unknown", group)

    def test_loss_counts_all_six_groups_and_preserves_partial_words(self):
        lines = [
            loss(7), lane(0, v15=0x12ff, v71=255), lane(127, v71=9, progress=2),
            lane(128, UNKNOWN, UNKNOWN, 7, UNKNOWN),
            lane(256, UNKNOWN, UNKNOWN, UNKNOWN, 2),
            lane(384, v15=UNKNOWN), lane(512), lane(767, progress=2),
        ]
        header, *groups = report(iter(lines))
        self.assertIn("source=loss probe=221 frame=467 draw=0", header)
        self.assertIn("changed=7/7 invalid=0 cap=6", header)
        self.assertEqual(len(groups), 6)
        self.assertIn("observed_bound=2 bound=1 partial=0 exit=1", groups[0])
        self.assertIn("max_v71=255 mismatches=1/2", groups[0])
        self.assertIn("partial=1", groups[1])
        self.assertIn("max_v71=7 mismatches=unknown", groups[1])
        self.assertIn("observed_bound=0 bound=0 partial=0 exit=1", groups[2])
        self.assertIn("partial=1", groups[3])
        self.assertIn("max_v71=0 mismatches=unknown", groups[3])
        self.assertIn("group=5 state=observed changed=1 sentinel=127", groups[5])

    def test_retirement_and_loss_are_separate_even_with_identical_draw_and_frame(self):
        retired = "SkylineVice GPU retired wind probe changed=1 | frame=467 stage=0-6682 draw=0"
        first, second, third = summarize([
            lane(0), retired, lane(255), loss(1, None), lane(255, v71=7),
            retired + " groups_cap=6", lane(640),
        ])
        self.assertEqual((first.source, first.frame, first.draw), ("retired", "467", "0"))
        self.assertEqual([len(p.groups) for p in (first, second, third)], [2, 2, 6])
        self.assertEqual(first.groups[1].mismatches, 0)
        self.assertEqual(second.groups[1].mismatches, 1)
        self.assertEqual(third.groups[5].changed, 1)
        self.assertTrue(all(p.complete for p in (first, second, third)))

    def test_sentinel_only_zero_and_missing_are_distinct(self):
        self.assertEqual(list(report(["no header", lane(1)])), [])
        empty, *groups = report([loss(0, None)])
        self.assertIn("state=zero-changes", empty)
        self.assertEqual(len(groups), 2)
        self.assertTrue(all("state=sentinel changed=0 sentinel=128" in g for g in groups))
        header, *groups = report([loss(1), lane(1), lane(640, UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN)])
        self.assertIn("state=changed", header)
        self.assertIn("state=sentinel", groups[5])
        header, *groups = report([loss(2), lane(1), "SkylineVice GPU device lost: other", lane(640)])
        self.assertIn("state=incomplete changed=1/2", header)
        self.assertIn("state=missing changed=0 sentinel=unknown", groups[5])

    def test_bad_rows_do_not_supply_evidence_or_hide_a_truncated_report(self):
        for bad in [lane(0), lane(768), lane(1, v71=UNKNOWN + 1), "wind_lane index=1"]:
            probe, = summarize([loss(2), lane(0), bad])
            self.assertFalse(probe.complete)
            self.assertEqual((probe.invalid, len(probe.seen)), (1, 1))
        old, = summarize([loss(1, None), lane(256)])
        self.assertFalse(old.complete)
        self.assertFalse(old.seen)
        with self.assertRaises(ValueError):
            list(summarize([loss(0, 7)]))


if __name__ == "__main__":
    unittest.main()
