"""Offline replay of watchdog decisions; no real process or wall clock calls."""

import contextlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import boot_watchdog as watchdog


# Small verbatim stderr excerpts from ps5-menu-r52-witness and
# ps5-menu-r54w1-cold1 respectively. The r54 owner lines have no TID.
WORKER_52 = (b"R25W pkg=g14 site=0847EC62 tag=heap_slab_claim src=native "
             b"tid=6d9c hit=1 rbx=000000004ae00000 r14d=1 qAAF1C00=0000001000000000\n")
WORKER_54 = (b"R25W pkg=g14 site=0847EC62 tag=heap_slab_claim src=native "
             b"tid=5fe4 hit=1 rbx=000000004ae00000 r14d=1 qAAF1C00=0000001000000000\n")
FRAME_52 = (b"SkylineVice regular frame FrameGeneration { owner: 1, epoch: 11, slot: 2, "
            b"generation: 4 } presented image 0 in output generation 1: Presented\n")
ROOT_54_0 = b"SkylineVice row 180 G5 root 0x064d876a cell 0x0c59fdf8 index 0 bytes 0x410\n"
ROOT_54_1 = b"SkylineVice row 180 G5 root 0x064d876a cell 0x0c59fdf8 index 1 bytes 0x410\n"
# Synthetic positive read in the actual w1 probe format: r54 did not hit it.
GROUP_RETURN = (b"R25W pkg=w1 site=0449C70B tag=startup_group_main_return tid=6d9c "
                b"sched=0000001000410000 pending_b0=0 w48=0 running_c1=0 "
                b"ring_head=10 ring_tail=10 n634=0 rax=0000000000000000\n")


def attributed(line, tid):
    """Model an owner emitter with explicit, not inferred, OS TID metadata."""
    return line.rstrip(b"\n") + b" tid=" + tid + b"\n"


class ReplayClock:
    def __init__(self, chunks):
        self.now = 0
        self.chunks = iter(chunks)
        self.next = next(self.chunks, None)
        self.flush()

    def time(self):
        return self.now

    def sleep(self, seconds):
        self.now += seconds
        if self.now > 90:
            raise AssertionError("watchdog did not complete its bounded offline replay")
        self.flush()

    def flush(self):
        while self.next is not None and self.next[0] <= self.now:
            _, path, data = self.next
            with path.open("ab") as stream:
                stream.write(data)
            self.next = next(self.chunks, None)


class BootWatchdogReplayTests(unittest.TestCase):
    def replay(self, stdout=(), stderr=(), pid_at=lambda t: 202 if t < 37 else None):
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp)
            log = target / "ps5-menu-replay.log"
            err = target / "ps5-menu-replay.log.err"
            chunks = [(t, log, data) for t, data in stdout]
            chunks.extend((t, err, data) for t, data in stderr)
            clock = ReplayClock(sorted(chunks, key=lambda event: event[0]))
            argv = ["boot_watchdog.py", "--batch", "replay", "--interval", "5",
                    "--stall", "10", "--start-timeout", "30"]
            with (patch.object(watchdog, "TARGET", target),
                  patch.object(watchdog.sys, "argv", argv),
                  patch.object(watchdog.time, "time", clock.time),
                  patch.object(watchdog.time, "monotonic", clock.time),
                  patch.object(watchdog.time, "sleep", clock.sleep),
                  patch.object(watchdog, "pid_of", side_effect=lambda *a, **kw: pid_at(clock.now)),
                  patch.object(watchdog, "cdb_path", return_value=None),
                  patch.object(watchdog.subprocess, "run",
                               side_effect=AssertionError("offline replay invoked a process")),
                  contextlib.redirect_stdout(io.StringIO())):
                status = watchdog.main()
            report = (target / "replay-watchdog.txt").read_text(encoding="utf-8")
        return status, clock.now, report

    def test_owner_index_advances_only_its_worker_and_duplicates_do_not_count(self):
        root0 = attributed(ROOT_54_0, b"6d9c")
        root1 = attributed(ROOT_54_1, b"6d9c")
        frame = attributed(FRAME_52, b"6d9c")
        result, now, report = self.replay(stderr=[
            (1, WORKER_52 + WORKER_54 + root0),
            (6, root1),
            (11, root1 + frame),
            (16, root1 + frame),
        ])
        self.assertEqual(result, 2, report)
        self.assertGreaterEqual(now, 17, "index 1 must refresh the owning worker")
        self.assertLess(now, 22, "duplicate index and frame traffic must not refresh it")
        self.assertRegex(report, r"tid=6d9c[^\n]*\bindex=1\b")
        self.assertNotRegex(report, r"tid=5fe4[^\n]*\bindex=1\b")

    def test_untagged_owner_index_does_not_refresh_a_known_worker(self):
        result, now, report = self.replay(stderr=[
            (1, WORKER_52 + ROOT_54_0), (6, ROOT_54_1),
        ])
        self.assertEqual(result, 2, report)
        self.assertLess(now, 17, "a TID must not be inherited from the preceding line")
        self.assertNotRegex(report, r"tid=6d9c[^\n]*\bindex=[01]\b")

    def test_retired_startup_workers_do_not_stall_interactive_frame_replay(self):
        result, now, report = self.replay(
            stdout=[(8, GROUP_RETURN)],
            stderr=[(1, WORKER_52)] + [
                (t, FRAME_52.replace(b"epoch: 11", f"epoch: {t}".encode()))
                for t in (11, 16, 21, 26, 31, 36)
            ],
        )
        self.assertEqual(result, 0, report)
        self.assertGreaterEqual(now, 37, "leave the live interactive title alone")
        self.assertIn("title exited", report)

    def test_main_thread_return_retires_group_not_just_emitting_thread(self):
        frames = [(t, FRAME_52) for t in (11, 16, 21, 26, 31, 36)]
        status, _, report = self.replay(
            stdout=[(8, GROUP_RETURN.replace(b"tid=6d9c", b"tid=abcd"))],
            stderr=[(1, WORKER_52 + WORKER_54), (8, WORKER_52)] + frames,
        )
        self.assertEqual(status, 0, report)
        self.assertIn("title exited", report)

    def test_return_without_verified_zero_pending_does_not_retire_workers(self):
        for old, new in [(b"pending_b0=0", b"pending_b0=10"), (b"pending_b0=0", b""),
                         (b"site=0449C70B", b"site=0449C70A")]:
            state = watchdog.WorkerState()
            state.feed(WORKER_52, 1)
            state.feed(GROUP_RETURN.replace(old, new), 2)
            self.assertIn("6d9c", state.live())
            self.assertFalse(state.group_drained)

    def test_preflight_exit_does_not_end_monitoring_before_the_real_pid(self):
        def pid_at(t):
            if t < 3:
                return 101  # loader/preflight
            if 15 <= t < 37:
                return 202  # actual title
            return None

        result, now, report = self.replay(
            stdout=[(18, GROUP_RETURN)], stderr=[
                (16, WORKER_52), (21, FRAME_52),
                (26, FRAME_52.replace(b"epoch: 11", b"epoch: 12")),
                (31, FRAME_52.replace(b"epoch: 11", b"epoch: 22")),
            ], pid_at=pid_at,
        )
        self.assertEqual(result, 0, report)
        self.assertGreaterEqual(now, 37, "the preflight gap is not a real-title exit")
        self.assertIn("title exited", report)
