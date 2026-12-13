"""Expand MV-06 preflight observations into stock obligations, never GPU credit."""
import csv
import re
from collections import defaultdict
from pathlib import Path


_MARK = re.compile(r"MV-06 legacy frame: ripple\b|ripple first=")
_FRAME = re.compile(
    r"(?:MV-06 legacy frame: )?ripple first=(true|false) next_latch=(true|false) "
    r"third=(true|false) tail=(true|false) items=\[(\d{1,20}), (\d{1,20}), (\d{1,20})\] "
    r"vertices=\[([0-9, ]*)\] passes=\[([^\]]*)\] targets=\[([^\]]*)\]"
)
_PASS = re.compile(r"\((\d{1,2}), (\d{1,3}), (\d{1,20}), (\d{1,20})\)")
_FIELDS = ("log line offset step operation action items target slot selector effect_id pass "
           "technique stages resolution recording execution evidence").split()


def _steps(first, third, tail):
    # 01985D3D -> 019860A4 -> 01986157. Selector storage order is not draw order.
    if first:
        yield "wind", 0, "+7fe8"
        yield "items", 1, "+7fe8"
        yield "mips", None, "+7fe8"
    yield "items", 2, "+8028"
    yield "rectangle", 4, "+8028"
    if third:
        yield "items", 3, "+8030"
    yield "mips", None, "+8028"
    if tail:
        yield "tail", None, "unknown"


def _expand(text, catalog):
    frame = _FRAME.match(text)
    if not frame:
        yield dict(operation="unknown", resolution="unparsed")
        return
    first, _, third, tail, *rest = frame.groups()
    counts = list(map(int, rest[:3]))
    steps = list(_steps(first == "true", third == "true", tail == "true"))
    selected = defaultdict(list)
    passes = rest[4]
    matches = list(_PASS.finditer(passes))
    if ", ".join(m[0] for m in matches) != passes:
        yield dict(operation="selectors", resolution="unparsed")
    else:
        for match in matches:
            slot, selector, effect, ordinal = map(int, match.groups())
            selected[slot].append((selector, effect, ordinal))
    for operation, slot, target in steps:
        row = dict(operation=operation, target=target, action="draw")
        if slot is None:
            yield dict(row, action=operation, resolution="unresolved" if operation == "tail" else "no_selector")
            continue
        if operation == "items":
            count = counts[slot - 1]
            row.update(items=count, action="draw" if count else "bind_only")
            # A failed stream is absent from the debug vector. Do not equate
            # its default zero count with an observed empty list.
            if f"stream {slot - 1}:" in text:
                row.update(items="unknown", action="unknown")
        row.update(slot=slot)
        choices = selected.pop(slot, [])
        if len(choices) != 1:
            yield dict(row, resolution="ambiguous" if choices else "unlinked")
            continue
        selector, effect, ordinal = choices[0]
        row.update(selector=selector, effect_id=effect, **{"pass": ordinal})
        candidates = catalog.get((effect, ordinal), [])
        if len(candidates) != 1:
            yield dict(row, resolution="ambiguous" if candidates else "unmatched")
            continue
        entry = candidates[0]
        agrees = entry["technique_id"] == str(selector) and entry["variation"] == "0"
        yield dict(row, technique=entry["technique"], stages=entry["stages"],
                   resolution="catalog" if agrees else "mismatch")
    for slot in selected:
        yield dict(operation="unexpected", slot=slot, resolution="unexpected")


_RECORD = re.compile(
    r" recorded frame=FrameGeneration \{ owner: \d+, epoch: \d+, slot: \d+, generation: \d+ \}"
    r" command=0x[0-9a-fA-F]+ draws=(\d{1,10}) blits=(\d{1,10})\b"
)


def _recording_status(text, steps):
    """Compare recorder totals to the independent stock sequence, including mip count."""
    if " recorded frame=" not in text:
        return "unknown"
    matches = list(_RECORD.finditer(text))
    if len(matches) != 1 or text.count(" recorded frame=") != 1:
        return "ambiguous"
    if any(row["resolution"] not in ("catalog", "no_selector") or row["action"] == "unknown"
           for row in steps):
        return "unresolved"
    draws = sum((int(row["items"]) + 1023) // 1024 if row["operation"] == "items" else 1
                for row in steps if row["action"] == "draw")
    blits = 5 * sum(row["operation"] == "mips" for row in steps)
    return "counts_match" if tuple(map(int, matches[0].groups())) == (draws, blits) else "mismatch"


def audit_ripples(root: Path, logs: list[Path]) -> dict:
    catalog = defaultdict(list)
    with (root / "main/passes.tsv").open(encoding="utf-8", newline="") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            catalog[int(row["effect_id"]), int(row["pass"])].append(row)
    events = rows = unparsed = 0
    with (root / "ripple_contract.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.DictWriter(out, _FIELDS, delimiter="\t", lineterminator="\n", restval="-")
        writer.writeheader()
        for log in logs:
            with log.open(encoding="utf-8", errors="replace") as stream:
                for number, line in enumerate(stream, 1):
                    markers = [m.start() for m in _MARK.finditer(line)]
                    for start, end in zip(markers, markers[1:] + [len(line)]):
                        events += 1
                        evidence = line[start:end].rstrip()
                        steps = list(_expand(evidence, catalog))
                        recording = _recording_status(evidence, steps)
                        for step, row in enumerate(steps, 1):
                            writer.writerow(dict(row, log=log.name, line=number, offset=start,
                                                 step=step, evidence=evidence, recording=recording, execution="unknown"))
                            rows += 1
                            unparsed += row["resolution"] == "unparsed"
    return dict(events=events, rows=rows, unparsed=unparsed)
