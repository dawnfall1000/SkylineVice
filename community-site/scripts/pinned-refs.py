"""Join Engine Map locations on stdin to exact references from the pinned rmap dump."""

import json
import sys
from pathlib import Path


DUMP = Path(__file__).resolve().parents[2] / "target/rmap/modules/dump"
DATA = {"data", "table", "vtable"}


def rows(path):
    with path.open("rb") as stream:
        for line in stream:
            if line.strip():
                a, b, *rest = line.rstrip(b"\r\n").split(b"\t", 3)
                yield int(a, 16), int(b, 16), rest


def references(entries, dump=DUMP):
    if not isinstance(entries, list):
        raise ValueError("expected an array of Engine Map entries")
    kinds = {}
    for entry in entries:
        va, kind = entry["va"], entry["kind"]
        if type(va) is not int or va < 0 or kind not in DATA | {"function", "site"}:
            raise ValueError(f"invalid entry {entry!r}")
        if kinds.setdefault(va, kind) != kind:
            raise ValueError(f"conflicting kinds at {va:#x}")

    intervals = sorted({(start, end) for start, end, _ in rows(dump / "funcs.tsv") if start < end})
    starts = {start for start, _ in intervals}
    found = {}
    # Use half-open function ranges. An overlapping range is not a unique parent.
    cursor = 0
    active = []
    for site in sorted(va for va, kind in kinds.items() if kind == "site"):
        active = [(a, b) for a, b in active if site < b]
        while cursor < len(intervals) and intervals[cursor][0] <= site:
            a, b = intervals[cursor]
            cursor += 1
            if site < b:
                active.append((a, b))
        if len(active) == 1 and active[0][0] != site:
            found[site] = ("container", active[0][0])

    # Prefer a direct function reference over a pointer slot, then a named
    # source over an unnamed source. Numeric VA breaks ties independently of file order.
    for filename, relation in (("calls.tsv", "caller"), ("drefs.tsv", "data-reference"),
                               ("dataptrs.tsv", "pointer")):
        pointer = relation == "pointer"
        for source, target, extra in rows(dump / filename):
            kind = kinds.get(target)
            if kind is None or source == target or (not pointer and source not in starts):
                continue
            if relation == "caller":
                if kind != "function" or extra[0] not in (b"c", b"j") or int(extra[1]) <= 0:
                    continue
            elif kind not in DATA:
                continue
            prior = found.get(target)
            if prior is not None:
                old_relation, old = prior
                if old_relation != relation or (old not in kinds, old) <= (source not in kinds, source):
                    continue
            found[target] = (relation, source)
    return [[va, *found[va]] for va in sorted(found)]


if __name__ == "__main__":
    json.dump(references(json.load(sys.stdin)), sys.stdout, separators=(",", ":"))
