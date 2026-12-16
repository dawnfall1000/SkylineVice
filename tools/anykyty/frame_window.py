"""Summarize complete AnyKyty frames from one frames.jsonl capture.

Use --last 400 or --first 3818 --end 4217 (inclusive). Wall percentiles use
nearest rank. Sparse stage timings include zero for absent stages. GPU means
use only frames carrying timings. Counts come from the uncapped counters.
"""
import argparse
from collections import Counter, deque
import json
import math
from pathlib import Path


COUNTERS = ("draws", "dispatches", "compiles", "skipped", "null_images")
FLUSH_COUNTERS = tuple("guest_flush_" + suffix for suffix in
                       ("forced", "idle", "coalesced", "no_successor", "limit"))
FORCE_COUNTERS = tuple("guest_force_" + suffix for suffix in
                       ("yield", "complete", "host", "rewind", "blocked", "pending", "suspend"))
LABEL_COUNTERS = ("label_external_us", "label_external_count", "label_timer_count",
                  "label_notify_us", "label_notify_count")
HEAP_COUNTERS = ("heap_update_us", "heap_retry_us", "heap_pending_us", "heap_rebind_calls",
                 "heap_changes", "heap_resolves", "heap_pending")


def records(path, excluded):
    with path.open("rb") as stream:
        for line, raw in enumerate(stream, 1):
            try:
                row = json.loads(raw)
            except (UnicodeDecodeError, json.JSONDecodeError) as exc:
                if not raw.endswith(b"\n"):
                    excluded["interrupted_tail"] += 1
                    break
                raise ValueError(f"{path}:{line}: malformed JSON") from exc
            if not isinstance(row, dict):
                raise ValueError(f"{path}:{line}: expected frame object")
            if "meta" in row:
                if line != 1 or "frame" in row:
                    raise ValueError(f"{path}:{line}: mixed captures")
                continue
            if type(row.get("partial", False)) is not bool:
                raise ValueError(f"{path}:{line}: invalid partial flag")
            if row.get("partial"):
                excluded["partial"] += 1
                continue
            if type(row.get("frame")) is not int or row["frame"] < 0:
                raise ValueError(f"{path}:{line}: missing or invalid frame number")
            yield row


def timing(value, frame, field):
    if type(value) not in (int, float) or not math.isfinite(value) or value < 0:
        raise ValueError(f"frame {frame}: invalid {field}")
    return value


def add_counts(frame, counts, names, totals):
    for name in names:
        value = counts.get(name)
        if type(value) is not int or value < 0:
            raise ValueError(f"frame {frame}: missing or invalid {name}")
        totals[name] += value


def summarize(path, *, last=None, first=None, end=None):
    if last is None:
        if first is None or end is None or first < 0 or first > end:
            raise ValueError("supply --last N or an inclusive --first N --end M range")
        count = end - first + 1
    elif first is not None or end is not None or last <= 0:
        raise ValueError("--last must be positive and cannot be combined with a frame range")
    else:
        count = last

    excluded = dict(partial=0, interrupted_tail=0, outside_window=0)
    window = deque(maxlen=count)
    complete = 0
    for row in records(path, excluded):
        complete += 1
        if last is not None or first <= row["frame"] <= end:
            if last is None and len(window) == count:
                raise ValueError("duplicate or mixed frame range")
            window.append(row)
    if len(window) != count:
        raise ValueError(f"short window: expected {count} complete frames, found {len(window)}")
    excluded["outside_window"] = complete - count
    if last is not None:
        first = window[0]["frame"]
    stage_thread = window[0].get("stage_thread")
    stages, totals = Counter(), Counter()
    thread_stages = Counter()
    profiled_frames = 0
    flush_totals = Counter()
    flush_frames = 0
    force_totals = Counter()
    force_frames = 0
    label_totals = Counter()
    label_frames = 0
    heap_totals = Counter()
    heap_frames = 0
    submits, waits, wait_counts = Counter(), Counter(), Counter()
    wall, gpu = [], []
    for frame, row in enumerate(window, first):
        if row["frame"] != frame:
            raise ValueError(f"missing or nonmonotonic frame: expected {frame}, got {row['frame']}")
        if row.get("stage_thread") != stage_thread:
            raise ValueError(f"frame {frame}: mixed stage threads")
        wall.append(timing(row.get("wall_ms"), frame, "wall_ms"))
        if not wall[-1]:
            raise ValueError(f"frame {frame}: zero wall_ms")
        if row.get("gpu_ms") is not None:
            gpu.append(timing(row["gpu_ms"], frame, "gpu_ms"))
        if not isinstance(row.get("stages"), dict) or not isinstance(row.get("counts"), dict):
            raise ValueError(f"frame {frame}: missing stages or counts")
        for name, value in row["stages"].items():
            stages[name] += timing(value, frame, name)
        # Concurrent workers overlap. Keep their wall times separate even
        # when both workers report a stage with the same name.
        if "by_thread" in row:
            threads = row["by_thread"]
            if not isinstance(threads, dict):
                raise ValueError(f"frame {frame}: invalid by_thread")
            profiled_frames += 1
            for thread, entry in threads.items():
                times = entry.get("wall") if isinstance(entry, dict) else None
                if not isinstance(times, dict):
                    raise ValueError(f"frame {frame}: invalid {thread} wall times")
                for stage, value in times.items():
                    key = f"{thread}/{stage}"
                    thread_stages[key] += timing(value, frame, key)
        for reason, value in row.get("submits_by", {}).items():
            if type(value) is not int or value < 0:
                raise ValueError(f"frame {frame}: invalid submit count {reason}")
            submits[reason] += value
        for thread, reasons in row.get("waits", {}).items():
            for reason, wait in reasons.items():
                key = f"{thread}/{reason}"
                waits[key] += timing(wait["ms"], frame, key)
                if type(wait["n"]) is not int or wait["n"] < 0:
                    raise ValueError(f"frame {frame}: invalid wait count {key}")
                wait_counts[key] += wait["n"]
        counts = row["counts"]
        # A forced flush can execute in a later frame than the producer decision.
        if any(name in counts for name in FLUSH_COUNTERS):
            flush_frames += 1
            add_counts(frame, counts, FLUSH_COUNTERS, flush_totals)
        if any(name in counts for name in FORCE_COUNTERS):
            force_frames += 1
            add_counts(frame, counts, FORCE_COUNTERS, force_totals)
        if any(name in counts for name in LABEL_COUNTERS):
            label_frames += 1
            add_counts(frame, counts, LABEL_COUNTERS, label_totals)
        if any(name in counts for name in HEAP_COUNTERS):
            heap_frames += 1
            add_counts(frame, counts, HEAP_COUNTERS, heap_totals)
        add_counts(frame, counts, COUNTERS, totals)

    wall.sort()
    duration = math.fsum(wall)
    return {
        "first": first, "end": window[-1]["frame"], "frames": count,
        "complete_frames": complete, "excluded": excluded,
        "fps": 1000 * count / duration,
        "wall_ms": {"mean": duration / count, **{
            f"p{p}": wall[(count * p - 1) // 100] for p in (50, 90, 99)
        }},
        "stage_thread": stage_thread,
        "mean_stage_ms": {name: total / count for name, total in stages.items()},
        "mean_submits_by": {name: total / count for name, total in submits.items()},
        "flush_profile_frames": flush_frames,
        "mean_flush_counts": {name: total / flush_frames for name, total in flush_totals.items()},
        "force_profile_frames": force_frames,
        "mean_force_counts": {name: total / force_frames for name, total in force_totals.items()},
        # Weight by the number of waits, not the number of presents. A
        # row with no waits supplies no latency observation.
        "mean_us_per_label_wait": {
            kind: label_totals[f"label_{kind}_us"] / label_totals[f"label_{kind}_count"]
            for kind in ("external", "notify") if label_totals[f"label_{kind}_count"]
        },
        "label_profile_frames": label_frames,
        "mean_label_counts": {name: total / label_frames for name, total in label_totals.items()},
        "heap_per_rebind": {
            name: total / heap_totals["heap_rebind_calls"]
            for name, total in heap_totals.items()
            if name != "heap_rebind_calls" and heap_totals["heap_rebind_calls"]
        },
        "heap_profile_frames": heap_frames,
        "mean_heap_counts": {name: total / heap_frames for name, total in heap_totals.items()},
        "thread_profile_frames": profiled_frames,
        "mean_thread_stage_ms": {name: total / profiled_frames for name, total in thread_stages.items()},
        "mean_wait_ms": {name: total / count for name, total in waits.items()},
        "mean_wait_counts": {name: total / count for name, total in wait_counts.items()},
        "gpu_samples": len(gpu),
        "mean_gpu_ms": math.fsum(gpu) / len(gpu) if gpu else None,
        "counts": dict(totals),
        "mean_counts": {name: total / count for name, total in totals.items()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path)
    parser.add_argument("--last", type=int)
    parser.add_argument("--first", type=int)
    parser.add_argument("--end", type=int)
    args = parser.parse_args()
    try:
        report = summarize(**vars(args))
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
    print(json.dumps(report, indent=2, sort_keys=True, allow_nan=False))


if __name__ == "__main__":
    main()
