"""Join completed AnyKyty A/B intervals to the same run's frames.jsonl.

Run ab_windows.py RUN.log frames.jsonl. Each settled interval starts just
after its first present and includes the present closing the measurement.
Incomplete phases have no settled duration and are left out.
"""
import argparse
import json
import math
from pathlib import Path
import re

if __package__:
    from .frame_window import summarize
else:
    from frame_window import summarize


SETTLED = re.compile(
    r"phase ([AB]) (\d+) settled for (\d+\.\d{3}) s: (\d+) presents, "
    r".*?; presents (\d+) to (\d+), wall "
)


def join_windows(log, profile):
    phases = []
    experiment = None
    with log.open(encoding="utf-8", errors="replace") as stream:
        for line_no, line in enumerate(stream, 1):
            _, marker, message = line.partition("[kyty-ab] ")
            if not marker:
                continue
            if message.startswith("in-run A/B:"):
                if experiment is not None or phases:
                    raise ValueError(f"{log}:{line_no}: mixed experiments")
                experiment = message.strip()
            if "settled for" not in message:
                continue
            match = SETTLED.match(message)
            if not match:
                raise ValueError(f"{log}:{line_no}: malformed settled phase")
            arm, index, seconds, count, start, end = match.groups()
            index, count, start, end = map(int, (index, count, start, end))
            label = f"{log}:{line_no}: phase {arm} {index}"
            if count == 0 or count != end - start:
                raise ValueError(f"{label}: invalid present count")
            # A long frame can skip a phase's settle event. Check parity even
            # when the set of completed phase numbers is not consecutive.
            if arm != "AB"[index % 2] or (phases and (
                index <= phases[-1]["phase"] or start < phases[-1]["end"]
            )):
                raise ValueError(f"{label}: duplicate, overlapping or mixed phases")
            report = summarize(profile, first=start + 1, end=end)
            if phases and report["stage_thread"] != phases[0]["stage_thread"]:
                raise ValueError(f"{label}: mixed stage threads")
            wall = report["wall_ms"]["mean"] * count
            # Log duration is in seconds to three decimals. The individual
            # frame durations are in milliseconds to three decimals.
            logged = int(seconds.replace(".", ""))
            if logged <= 0 or not math.isclose(
                wall, logged, rel_tol=0, abs_tol=1 + 0.0005 * count + math.ulp(wall)
            ):
                raise ValueError(f"{label}: {logged} ms in log, {wall:.3f} ms in profile")
            phases.append(dict(arm=arm, phase=index, settled_ms=logged, **report))
    if not phases:
        raise ValueError(f"{log}: no completed settled phases")
    return {"experiment": experiment, "phases": phases}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("profile", type=Path)
    args = parser.parse_args()
    try:
        report = join_windows(args.log, args.profile)
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
    print(json.dumps(report, indent=2, sort_keys=True, allow_nan=False))


if __name__ == "__main__":
    main()
