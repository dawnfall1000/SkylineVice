"""Summarize observed 0-6682 wind shader rows across retirement and device-loss reports.

Counts are observations, including repeated lane indices from different draws.
Missing writes do not establish where execution stopped. The binding 17 range
check assumes a 16-byte stride and the City10 descriptor size of 0x550 bytes.
"""
import argparse
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
import re


UNKNOWN = 0xFFFFFFFF
LANES = 128
MAX_GROUPS = 6
PROGRESS = {1: "bound", 2: "exited", UNKNOWN: "unknown"}
ROW = re.compile(
    r"\bwind_lane index=(\d+) v73=(\d+) v15=(\d+) v71=(\d+) progress=(\d+)(?=\s|$)"
)


@dataclass
class Observations:
    changed: int = 0
    max_bound: int | None = None
    bound_checks: int = 0
    mismatches: int = 0
    index_checks: int = 0
    outside_if_stride16: int = 0

    def observe(self, v73, v15, v71):
        self.changed += 1
        if v71 != UNKNOWN:
            if self.max_bound is None or v71 > self.max_bound:
                self.max_bound = v71
            if v15 != UNKNOWN:
                # PC 0x19bc masks the low byte of the loaded word.
                self.bound_checks += 1
                self.mismatches += v71 != (v15 & 255)
        if v73 != UNKNOWN:
            self.index_checks += 1
            self.outside_if_stride16 += v73 >= 0x550 // 16


def summarize(lines):
    buckets = defaultdict(Observations)
    for line in lines:
        if "wind_lane " not in line:
            continue
        for match in ROW.finditer(line):
            index, v73, v15, v71, progress = map(int, match.groups())
            fields = (v73, v15, v71, progress)
            if index >= LANES * MAX_GROUPS or max(fields) > UNKNOWN or min(fields) == UNKNOWN:
                continue
            buckets[index // LANES, progress].observe(v73, v15, v71)
    return buckets


def ratio(count, checked):
    return f"{count}/{checked}" if checked else "unknown"


def report(lines):
    for (group, progress), rows in sorted(summarize(lines).items()):
        maximum = rows.max_bound if rows.max_bound is not None else "unknown"
        yield (f"group={group} progress={PROGRESS.get(progress, progress)} "
               f"changed={rows.changed} max_bound={maximum} "
               f"bound_mismatches={ratio(rows.mismatches, rows.bound_checks)} "
               f"v73_ge_85_if_stride16={ratio(rows.outside_if_stride16, rows.index_checks)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+", type=Path)
    for path in parser.parse_args().logs:
        try:
            with path.open(encoding="utf-8", errors="replace") as stream:
                summaries = list(report(stream))
        except OSError as exc:
            parser.error(str(exc))
        for line in summaries or ["no changed wind lane rows observed"]:
            print(path, line)


if __name__ == "__main__":
    main()
