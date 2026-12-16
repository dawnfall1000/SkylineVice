import json
from pathlib import Path
import tempfile
import unittest

if __package__:
    from .frame_window import summarize
else:
    from frame_window import summarize


def frame(number, **fields):
    row = dict(frame=number, wall_ms=10, stage_thread="execute", stages={"draw": 4},
               counts=dict(draws=5, dispatches=4, compiles=3, skipped=2, null_images=1),
               gpu_ms=None)
    row.update(fields)
    return row


class FrameWindowTests(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.path = Path(root.name) / "frames.jsonl"

    def write(self, *rows, tail=b""):
        self.path.write_bytes(b"".join(json.dumps(row).encode() + b"\n" for row in rows) + tail)

    def test_per_operation_means_weight_events_and_omit_empty_paths(self):
        rows = [frame(1), frame(2), frame(3)]
        for row, count, elapsed in zip(rows, (1, 9), (200, 300)):
            row["counts"].update(label_external_count=count, label_external_us=elapsed,
                                 label_notify_count=0, label_notify_us=0, label_timer_count=0,
                                 heap_rebind_calls=count, heap_retry_us=elapsed, heap_resolves=20,
                                 heap_update_us=0, heap_pending_us=0, heap_changes=0, heap_pending=0)
        self.write(*rows)
        report = summarize(self.path, last=3)
        self.assertEqual(report["mean_us_per_label_wait"], {"external": 50})
        self.assertEqual(report["heap_per_rebind"]["heap_retry_us"], 50)
        self.assertEqual(report["heap_per_rebind"]["heap_resolves"], 4)
        self.assertEqual(summarize(self.path, last=1)["heap_per_rebind"], {})
        self.assertEqual(summarize(self.path, last=1)["mean_us_per_label_wait"], {})

    def test_label_waits_separate_timer_and_notified_paths(self):
        first, second = frame(1), frame(2)
        waits = dict(label_external_us=901, label_external_count=10, label_timer_count=8,
                     label_notify_us=3711, label_notify_count=3)
        first["counts"].update(waits)
        second["counts"].update(dict.fromkeys(waits, 0))
        self.write(first, second, frame(3))
        report = summarize(self.path, last=3)
        self.assertEqual(report["label_profile_frames"], 2)
        self.assertEqual(report["mean_label_counts"], {k: v / 2 for k, v in waits.items()})
        self.assertEqual(summarize(self.path, last=1)["mean_label_counts"], {})
        del first["counts"]["label_notify_us"]
        self.write(first)
        with self.assertRaisesRegex(ValueError, "label_notify_us"):
            summarize(self.path, last=1)

    def test_partial_snapshots_and_interrupted_tail(self):
        self.write({"meta": {"version": 3}}, frame(1), frame(2, partial=True),
                   frame(2, gpu_ms=5), frame(3, wall_ms=30, stages={"idle": 18}),
                   frame(4, partial=True, wall_ms=124532), tail=b'{"frame":4,')
        report = summarize(self.path, last=2)
        self.assertEqual(report, summarize(self.path, first=2, end=3))
        self.assertEqual(report["excluded"], dict(partial=2, interrupted_tail=1, outside_window=1))
        self.assertEqual(report["complete_frames"], 3)
        self.assertEqual((report["first"], report["end"], report["frames"]), (2, 3, 2))
        self.assertEqual(report["fps"], 50)
        self.assertEqual(report["wall_ms"], dict(mean=20, p50=10, p90=30, p99=30))
        self.assertEqual(report["mean_stage_ms"], {"idle": 9, "draw": 2})
        self.assertEqual((report["mean_gpu_ms"], report["gpu_samples"]), (5, 1))
        self.assertEqual(report["counts"], dict(draws=10, dispatches=8, compiles=6,
                                                skipped=4, null_images=2))
        self.assertEqual(report["mean_counts"], frame(1)["counts"])

    def test_thread_stages_overlap_and_missing_profiles_are_not_zero(self):
        self.write(frame(1, by_thread={"guest": {"wall": {"idle": 9}},
                                       "execute": {"wall": {"idle": 8}}}),
                   frame(2, by_thread={"execute": {"wall": {"idle": 6}}}), frame(3))
        report = summarize(self.path, last=3)
        self.assertEqual(report["thread_profile_frames"], 2)
        self.assertEqual(report["mean_thread_stage_ms"], {"guest/idle": 4.5, "execute/idle": 7})
        for bad in (None, {"guest": {}}, {"guest": {"wall": {"idle": -1}}}):
            self.write(frame(1, by_thread=bad))
            with self.assertRaises(ValueError):
                summarize(self.path, last=1)

    def test_flush_callbacks_are_distinct_from_submissions(self):
        row = frame(1, submits_by={"guest_flush": 3})
        row["counts"].update(guest_flush_forced=4, guest_flush_idle=2,
                             guest_flush_coalesced=1, guest_flush_limit=0,
                             guest_flush_no_successor=2)
        self.write(row, frame(2))
        report = summarize(self.path, last=2)
        self.assertEqual(report["flush_profile_frames"], 1)
        self.assertEqual(report["force_profile_frames"], 0)
        self.assertEqual(report["mean_force_counts"], {})
        self.assertEqual(report["mean_flush_counts"]["guest_flush_forced"], 4)
        self.assertEqual(report["mean_submits_by"]["guest_flush"], 1.5)
        del row["counts"]["guest_flush_idle"]
        self.write(row)
        with self.assertRaisesRegex(ValueError, "guest_flush_idle"):
            summarize(self.path, last=1)

    def test_force_reasons_have_independent_coverage_and_queued_execution(self):
        first, second = frame(1), frame(2)
        reasons = dict(guest_force_yield=1, guest_force_complete=2, guest_force_host=3,
                       guest_force_rewind=4, guest_force_blocked=5, guest_force_pending=6,
                       guest_force_suspend=7)
        first["counts"].update(reasons)
        second["counts"].update(dict.fromkeys(reasons, 0))
        second["counts"].update(guest_flush_forced=28, guest_flush_idle=0,
                                guest_flush_coalesced=0, guest_flush_no_successor=0,
                                guest_flush_limit=0)
        self.write(first, second, frame(3))
        report = summarize(self.path, last=3)
        self.assertEqual(report["force_profile_frames"], 2)
        self.assertEqual(report["mean_force_counts"], {k: v / 2 for k, v in reasons.items()})
        self.assertEqual(report["flush_profile_frames"], 1)
        self.assertEqual(report["mean_flush_counts"]["guest_flush_forced"], 28)
        for bad in (None, -1, True, 1.5, "1"):
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, "guest_force_host"):
                first["counts"]["guest_force_host"] = bad
                self.write(first)
                summarize(self.path, last=1)
        del first["counts"]["guest_force_host"]
        self.write(first)
        with self.assertRaisesRegex(ValueError, "guest_force_host"):
            summarize(self.path, last=1)

    def test_heap_means_include_zero_frames_and_exclude_older_profiles(self):
        first, second = frame(1), frame(2)
        heap = dict(heap_update_us=110, heap_retry_us=41, heap_pending_us=38,
                    heap_rebind_calls=7, heap_changes=18, heap_resolves=3, heap_pending=9)
        first["counts"].update(heap)
        second["counts"].update(dict.fromkeys(heap, 0))
        self.write(first, second, frame(3, stages={"image_heap": 5}))
        report = summarize(self.path, last=3)
        self.assertEqual(report["heap_profile_frames"], 2)
        self.assertEqual(report["mean_heap_counts"], {k: v / 2 for k, v in heap.items()})
        legacy = summarize(self.path, last=1)
        self.assertEqual(legacy["heap_profile_frames"], 0)
        self.assertEqual(legacy["mean_heap_counts"], {})
        for bad in (None, -1, True, 1.5, "1"):
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, "heap_retry_us"):
                first["counts"]["heap_retry_us"] = bad
                self.write(first)
                summarize(self.path, last=1)
        del first["counts"]["heap_retry_us"]
        self.write(first)
        with self.assertRaisesRegex(ValueError, "heap_retry_us"):
            summarize(self.path, last=1)

    def test_thread_waits_are_separate_and_sparse(self):
        wait = {"wait_gpu": {"ms": 10, "n": 3}}
        self.write(frame(1, submits_by={"guest_flush": 5}, waits={"guest": wait, "execute": wait}), frame(2))
        report = summarize(self.path, last=2)
        self.assertEqual(report["mean_submits_by"], {"guest_flush": 2.5})
        self.assertEqual(report["mean_wait_ms"], {"guest/wait_gpu": 5, "execute/wait_gpu": 5})
        self.assertEqual(report["mean_wait_counts"]["guest/wait_gpu"], 1.5)

    def test_inclusive_range_and_nearest_rank(self):
        self.write(*(frame(i, wall_ms=i) for i in range(1, 102)))
        report = summarize(self.path, first=1, end=100)
        self.assertEqual(report["wall_ms"], dict(mean=50.5, p50=50, p90=90, p99=99))
        self.assertIsNone(report["mean_gpu_ms"])

    def test_invalid_windows(self):
        self.write(frame(1), frame(2))
        for args in ({}, dict(last=3), dict(last=0), dict(first=1), dict(end=2),
                     dict(first=1, end=3), dict(first=2, end=1), dict(first=1, last=2)):
            with self.subTest(args=args), self.assertRaises(ValueError):
                summarize(self.path, **args)

    def test_bad_records(self):
        for bad in (frame(3), frame(1), frame(0), frame("2"), frame(None), {},
                    frame(2, stage_thread="record"), {"meta": {}}, frame(2, counts={}),
                    frame(2, wall_ms=0), frame(2, wall_ms=float("nan"))):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                self.write(frame(1), bad)
                summarize(self.path, last=2)
        self.write(frame(1), frame(2), frame(2))
        with self.assertRaises(ValueError):
            summarize(self.path, first=1, end=2)

    def test_malformed_complete_line(self):
        self.write(frame(1), tail=b'{"frame":2,\n')
        with self.assertRaises(ValueError):
            summarize(self.path, last=1)


if __name__ == "__main__":
    unittest.main()
