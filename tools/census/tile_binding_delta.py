"""Compare the first complete MV-14 row 234 report in two diagnostic logs.

    py -3.12 -B tools/census/tile_binding_delta.py before.log.err after.log.err

Only explicit incoming-table resolutions count. A slot disappearing from the
error list alone gives no evidence of a resolved binding or a recorded draw.
The empty_scene counts describe the subset of resolved demands that the
engine explicitly marked empty. Older reports have no such annotation.
"""
import argparse
from collections import Counter
from dataclasses import dataclass, field
import json
from pathlib import Path
import re
import sys


ROW = "MV-14 row 234 "
OMITTED = re.compile(r"omitted (\d+) draws \[([^\]]+)\] because (.+)")
DRAW = re.compile(r"t\d+g\d+v\d+@[0-9A-F]{8}/r\d+/PS(?:\d+|\?)")
SUMMARY = re.compile(r"groups [03],1,2 recorded (\d+) indirect draws, omitted (\d+)\b")
SLOT = r"Some\(SlotKey \{ stage: \d+, table: ([A-F]), slot: (\d+), dword: \d+ \}\)"
ERROR = re.compile(r"\d+ \w+ " + SLOT + r": .+")
RESOLVED = re.compile(r"\((\d+), \w+, " + SLOT + r"\)")
EMPTY_SCENE = re.compile(r" empty_scene=\{([0-9]+(?:, [0-9]+)*)?\}")


@dataclass
class Report:
    lines: int
    draws: set[tuple[str, int]]
    missing: Counter
    resolved: Counter
    empty_scene: Counter = field(default_factory=Counter)
    empty_scene_reported_draws: int = 0
    complete_tables: set = field(default_factory=set)


def bindings(payload):
    # Rust's quoted error list can contain a second copy of the same SlotKey
    # in the explanation. Only the leading binding of each error is a demand.
    errors, end = json.JSONDecoder().raw_decode(payload)
    if not isinstance(errors, list) or not errors:
        raise ValueError("empty or malformed incoming list")
    missing, resolved = [], {}
    for error in errors:
        match = isinstance(error, str) and ERROR.fullmatch(error)
        if not match:
            raise ValueError("malformed incoming slot")
        missing.append((match[1], int(match[2])))
    prefix = " (resolved ["
    if not payload.startswith(prefix, end):
        raise ValueError("missing resolved list")
    pos = end + len(prefix)
    if not payload.startswith("])", pos):
        while True:
            match = RESOLVED.match(payload, pos)
            if not match:
                raise ValueError("malformed resolved slot")
            binding = int(match[1])
            if binding in resolved:
                raise ValueError(f"duplicate resolved binding {binding}")
            resolved[binding] = (match[2], int(match[3]))
            pos = match.end()
            if payload.startswith("])", pos):
                break
            if not payload.startswith(", ", pos):
                raise ValueError("unterminated resolved list")
            pos += 2
    # The outer Err(...) can be followed by unrelated scene diagnostics.
    # Vulkan binding numbers are local to this draw, not logical table slots.
    suffix = payload[pos + 2:].partition(")")[0]
    empty = None
    if suffix:
        match = EMPTY_SCENE.fullmatch(suffix)
        if not match:
            raise ValueError("malformed empty_scene suffix")
        indices = [int(x) for x in match[1].split(", ")] if match[1] else []
        if len(set(indices)) != len(indices):
            raise ValueError("duplicate empty_scene binding")
        if any(index not in resolved for index in indices):
            raise ValueError("empty_scene binding absent from resolved list")
        empty = [resolved[index] for index in indices]
    return missing, list(resolved.values()), empty


def first_report(path):
    report = Report(0, set(), Counter(), Counter())
    occurrences = Counter()
    omitted = 0
    with Path(path).open(encoding="utf-8", errors="replace") as stream:
        for line_no, line in enumerate(stream, 1):
            _, marker, body = line.partition(ROW)
            if not marker:
                continue
            where = f"{path}:{line_no}"
            if body.startswith("groups"):
                summary = SUMMARY.match(body)
                if not summary or int(summary[2]) != omitted or int(summary[1]) + omitted != 180:
                    raise ValueError(f"{where}: incomplete or malformed row 234 report")
                if not report.draws:
                    raise ValueError(f"{where}: no incoming binding diagnostics")
                return report
            if not body.startswith("omitted"):
                continue
            entry = OMITTED.fullmatch(body.rstrip())
            if not entry:
                raise ValueError(f"{where}: malformed omission")
            ids = entry[2].split()
            if not ids or len(ids) != int(entry[1]) or not all(map(DRAW.fullmatch, ids)):
                raise ValueError(f"{where}: invalid draw list or count")
            omitted += len(ids)
            _, marker, payload = entry[3].partition("incoming bindings ")
            if not marker:
                if "incoming bindings" in entry[3]:
                    raise ValueError(f"{where}: malformed binding diagnostic")
                # A complete table can still be omitted for an independent input.
                # Ok reports use Vulkan indices only, so never infer slot gains.
                if "tiled pixel tables Ok(Incoming { native: {" not in entry[3]:
                    continue
                if "}, empty_scene: {" not in entry[3] or "} }), scene " not in entry[3]:
                    raise ValueError(f"{where}: incomplete incoming success")
            else:
                try:
                    missing, resolved, empty = bindings(payload)
                except ValueError as exc:
                    raise ValueError(f"{where}: {exc}") from exc
                report.lines += 1
            for draw in ids:
                occurrences[draw] += 1
                key = (draw, occurrences[draw])
                report.draws.add(key)
                if not marker:
                    report.complete_tables.add(key)
                    continue
                report.missing.update((key, slot) for slot in missing)
                report.resolved.update((key, slot) for slot in resolved)
                if empty is not None:
                    report.empty_scene_reported_draws += 1
                    report.empty_scene.update(empty)
    raise ValueError(f"{path}: missing row 234 summary")


def totals(report):
    return {
        "binding_lines": report.lines,
        "complete_pixel_tables": len(report.complete_tables),
        "draw_occurrences": len(report.draws),
        "unique_draws": len({draw for draw, _ in report.draws}),
        "missing_unique": len({slot for _, slot in report.missing}),
        "missing_occurrences": sum(report.missing.values()),
        "empty_scene_reported_draws": report.empty_scene_reported_draws,
        "empty_scene_occurrences": sum(report.empty_scene.values()),
        "empty_scene_by_slot": {f"{table}{slot}": count
                                for (table, slot), count in sorted(report.empty_scene.items())},
    }


def compare(before, after):
    def slots(keys):
        return {slot for _, slot in keys}

    def names(pairs):
        return [f"{table}{slot}" for table, slot in sorted(pairs)]

    same = before.draws == after.draws
    old, new = slots(before.missing), slots(after.missing)
    # A formerly resolved duplicate cannot stand in for the missing one.
    unproved = {slot for (draw, slot), count in before.missing.items()
                if after.resolved[draw, slot] < count + before.resolved[draw, slot]}
    gains = old - new - unproved if same else set()
    increased = after.missing - before.missing
    regressions = increased & before.resolved
    return {
        "before": totals(before),
        "after": totals(after),
        "same_draw_occurrences": same,
        "removed_draws": sorted(before.draws - after.draws),
        "added_draws": sorted(after.draws - before.draws),
        "new_missing": names(new - old),
        "increased_missing": names(slots(increased)),
        "regressions": names(slots(regressions)),
        "fully_proved_gains": names(gains),
        "unproved_disappearances": names(old - new - gains),
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args(argv)
    try:
        result = compare(first_report(args.before), first_report(args.after))
    except (OSError, ValueError) as exc:
        print(exc, file=sys.stderr)
        return 2
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
