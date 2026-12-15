"""Report each 0-6682 wind probe separately, by 128-lane X group.

The cap is the sampled window, not the dispatched group count. Old headers
sample two groups. An untouched group cannot establish that it ran or stalled.
Progress 1 marks the bound store, 2 the exit (including inactive lanes).
An observed v71 survives an exit. Partial means an unfinished set of stores,
excluding exit-only lanes. Retirement can also follow a cancelled submission.
"""
import argparse
from dataclasses import dataclass, field
from pathlib import Path
import re

if __package__:
    from .wind_lanes import LANES, MAX_GROUPS, ROW, UNKNOWN, Observations, ratio
else:
    from wind_lanes import LANES, MAX_GROUPS, ROW, UNKNOWN, Observations, ratio


HEADER = re.compile(
    r"SkylineVice GPU (?:device lost: wind probe #(\d+) frame (\d+)|retired wind probe)"
    r" changed=(\d+) \| (.*)"
)


@dataclass
class Group(Observations):
    max_index: int | None = None
    observed_bound: int = 0
    bound: int = 0
    partial: int = 0
    exited: int = 0
    other: int = 0

    def add(self, v73, v15, v71, progress):
        self.observe(v73, v15, v71)
        if v73 != UNKNOWN:
            self.max_index = max(self.max_index or 0, v73)
        self.observed_bound += v71 != UNKNOWN
        self.bound += progress == 1
        self.exited += progress == 2
        self.other += progress not in (1, 2, UNKNOWN)
        missing = (v73, v15, v71).count(UNKNOWN)
        self.partial += progress == UNKNOWN or (missing > 0 and not (missing == 3 and progress == 2))


@dataclass
class Probe:
    source: str
    index: str
    frame: str
    draw: str
    declared: int
    detail: str
    groups: list[Group]
    seen: set[int] = field(default_factory=set)
    invalid: int = 0

    def add(self, line):
        row = ROW.search(line)
        if not row:
            self.invalid += 1
            return
        index, *values = map(int, row.groups())
        if index >= len(self.groups) * LANES or index in self.seen or max(values) > UNKNOWN:
            self.invalid += 1
            return
        if min(values) == UNKNOWN:  # vk_diag suppresses fully untouched rows.
            return
        self.seen.add(index)
        self.groups[index // LANES].add(*values)

    @property
    def complete(self):
        return len(self.seen) == self.declared and not self.invalid


def summarize(lines):
    """Yield one observation per header, even for repeated draw IDs or zero changes."""
    probe = None
    for line in lines:
        header = HEADER.search(line) if "wind probe" in line else None
        if header:
            if probe is not None:
                yield probe
            index, frame, changed, detail = header.groups()
            fields = dict(re.findall(r"\b(frame|draw|groups_cap)=(\d+)\b", detail))
            cap = int(fields.get("groups_cap", 2))
            if cap not in (2, MAX_GROUPS):
                raise ValueError(f"unsupported wind groups_cap={cap}")
            probe = Probe("loss" if index else "retired", index or "-",
                          frame or fields.get("frame", "?"), fields.get("draw", "?"),
                          int(changed), detail, [Group() for _ in range(cap)])
        elif probe is not None:
            if "wind_lane " in line:
                probe.add(line)
            elif "SkylineVice GPU " in line:
                yield probe
                probe = None
    if probe is not None:
        yield probe


def fetch_extent(detail, index):
    """PC 19B0h reads four dwords at v73 * stride in binding 17 of this link.

    Compare the mathematical end with the actual bound range. Never apply
    City10's stride hypothesis to an older or incompletely sampled header.
    """
    if index is None or "stage=0-6682 " not in detail:
        return "unknown"
    fields = re.findall(r"binding_stride_range=\[([^\]]*)\]", detail)
    if len(fields) != 1:
        return "unknown"
    matches = re.findall(r"\(17, (\d+), (\d+)\)", fields[0])
    if len(matches) != 1:
        return "unknown"
    stride, size = map(int, matches[0])
    if stride == 0 or size == 0:
        return "unknown"
    end = index * stride + 16
    return f"{end}/{size} stride={stride} exceeds_range={int(end > size)}"


def report(lines):
    for ordinal, probe in enumerate(summarize(lines), 1):
        identity = (f"report={ordinal} source={probe.source} probe={probe.index} "
                    f"frame={probe.frame} draw={probe.draw}")
        state = "incomplete" if not probe.complete else "changed" if probe.declared else "zero-changes"
        yield (f"{identity} state={state} changed={len(probe.seen)}/{probe.declared} "
               f"invalid={probe.invalid} cap={len(probe.groups)} | {probe.detail}")
        for x, group in enumerate(probe.groups):
            sentinel = LANES - group.changed if probe.complete else "unknown"
            maximum = group.max_bound if group.max_bound is not None else "unknown"
            status = "observed" if group.changed else "sentinel" if probe.complete else "missing"
            yield (f"{identity} group={x} state={status} changed={group.changed} sentinel={sentinel} "
                   f"observed_bound={group.observed_bound} bound={group.bound} partial={group.partial} "
                   f"exit={group.exited} other={group.other} max_v71={maximum} "
                   f"mismatches={ratio(group.mismatches, group.bound_checks)} "
                   f"max_v73={group.max_index} binding17_end={fetch_extent(probe.detail, group.max_index)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+", type=Path)
    for path in parser.parse_args().logs:
        found = False
        try:
            with path.open(encoding="utf-8", errors="replace") as stream:
                for line in report(stream):
                    print(path, line)
                    found = True
        except (OSError, ValueError) as exc:
            parser.error(f"{path} {exc}")
        if not found:
            print(path, "no wind probe headers observed")


if __name__ == "__main__":
    main()
