import unittest

if __package__:
    from .wind_lanes import UNKNOWN, report, summarize
else:
    from wind_lanes import UNKNOWN, report, summarize


def lane(index, v73, v15, v71, progress):
    return (f"readback #71 frame 447 wind_lane index={index} v73={v73} "
            f"v15={v15} v71={v71} progress={progress} | detail\n")


class WindLanes(unittest.TestCase):
    def test_group_progress_and_mask(self):
        rows = [
            lane(128, 84, 0, 0, 1),
            lane(127, 85, 0x12FF, 255, 1),
            lane(0, 84, 0x1200, 1, 1),
            lane(0, 0, 0, 0, 2),
        ]
        first, exited, second = report(iter(rows))
        self.assertIn("group=0 progress=bound changed=2 max_bound=255", first)
        self.assertIn("bound_mismatches=1/2 v73_ge_85_if_stride16=1/2", first)
        self.assertIn("group=0 progress=exited changed=1", exited)
        self.assertIn("group=1 progress=bound changed=1 max_bound=0", second)
        self.assertIn("v73_ge_85_if_stride16=0/1", second)

    def test_partial_writes_are_independent(self):
        rows = [
            lane(255, UNKNOWN, UNKNOWN, UNKNOWN, 1),
            lane(254, UNKNOWN, UNKNOWN, 7, UNKNOWN),
            lane(253, 85, 123, UNKNOWN, UNKNOWN),
        ]
        bound, partial = report(rows)
        self.assertIn("max_bound=unknown bound_mismatches=unknown v73_ge_85_if_stride16=unknown", bound)
        self.assertIn("progress=unknown changed=2 max_bound=7", partial)
        self.assertIn("bound_mismatches=unknown v73_ge_85_if_stride16=1/1", partial)

    def test_untouched_or_invalid(self):
        self.assertFalse(summarize([
            lane(0, UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN),
            lane(768, 1, 2, 2, 1),
            lane(2, UNKNOWN + 1, 2, 2, 1),
            lane(3, 0, 0, 0, "1x"),
            "wind_lane index=4 v73=0 v15=0 v71=0",
            "unrelated log line",
        ]))

    def test_six_group_capture(self):
        groups = summarize([lane(256, 0, 5, 5, 1), lane(767, 0, 2, 2, 2)])
        self.assertEqual(set(groups), {(2, 1), (5, 2)})


if __name__ == "__main__":
    unittest.main()
