import json
from pathlib import Path
import tempfile
import unittest

if __package__:
    from .ab_windows import join_windows
    from .test_frame_window import frame
else:
    from ab_windows import join_windows
    from test_frame_window import frame


HEADER = "[kyty-ab] in-run A/B: phases of 30.0 s from present 0; A: x=1; B: x=0"
BEGIN = "[kyty-ab] phase A 0 settled at present 1 (t 0.010 s, wall 10.010)"


def settled(arm="A", index=0, start=1, end=3, duration="0.020", count=2):
    return (f"[kyty-ab] phase {arm} {index} settled for {duration} s: {count} presents, "
            f"100.00 img/s, longest frame 10.0 ms, 0 frames of 50 ms or more; "
            f"presents {start} to {end}, wall 10.010 to 10.030")


class AbWindowsTests(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.log = Path(root.name) / "run.log"
        self.profile = Path(root.name) / "frames.jsonl"
        self.frames(*(frame(i) for i in range(1, 7)))

    def frames(self, *rows):
        self.profile.write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")

    def join(self, *lines):
        self.log.write_text("\n".join(lines), encoding="utf-8")
        return join_windows(self.log, self.profile)

    def test_only_completed_settled_intervals(self):
        self.frames(frame(1, wall_ms=999), frame(2), frame(3, partial=True),
                    frame(3), frame(4, wall_ms=888), frame(5), frame(6, wall_ms=30))
        report = self.join(HEADER, BEGIN, settled(), "unrelated",
                           settled("B", 1, 4, 6, "0.040"),
                           "[kyty-ab] phase A 2 begins at present 6")
        a, b = report["phases"]
        self.assertIn("A: x=1", report["experiment"])
        self.assertEqual((a["arm"], a["phase"], a["first"], a["end"]), ("A", 0, 2, 3))
        self.assertEqual((b["arm"], b["phase"], b["first"], b["end"]), ("B", 1, 5, 6))
        self.assertEqual((a["fps"], b["fps"]), (100, 50))
        self.assertEqual((a["counts"]["draws"], b["mean_counts"]["dispatches"]), (10, 4))
        self.assertEqual(b["mean_stage_ms"]["draw"], 4)
        self.assertEqual(b["wall_ms"]["p90"], 30)

    def test_rounding_limit(self):
        self.frames(frame(2), frame(3, wall_ms=11.001))
        self.assertEqual(self.join(settled())["phases"][0]["settled_ms"], 20)
        self.frames(frame(2), frame(3, wall_ms=11.002))
        with self.assertRaisesRegex(ValueError, "ms in profile"):
            self.join(settled())

    def test_invalid_or_mixed_logs(self):
        for lines in [
            (HEADER, BEGIN), (settled(count=3),), (settled(duration="0.000"),),
            (settled(), settled()), (settled(), settled("B", 1, 2, 4)),
            (settled(), settled("A", 1, 4, 6)), (HEADER, settled(), HEADER),
            (settled(), "[kyty-ab] phase B 1 settled for 0.010 s: unreadable"),
        ]:
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                self.join(*lines)

    def test_incomplete_frames_and_changed_stage_thread(self):
        self.frames(frame(2), frame(3, partial=True))
        with self.assertRaisesRegex(ValueError, "short window"):
            self.join(settled())
        self.frames(frame(2), frame(3), frame(4, stage_thread="record"),
                    frame(5, stage_thread="record"))
        with self.assertRaisesRegex(ValueError, "mixed stage threads"):
            self.join(settled(), settled("B", 1, 3, 5))


if __name__ == "__main__":
    unittest.main()
