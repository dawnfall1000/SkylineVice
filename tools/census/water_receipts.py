"""Reconcile wet command recording with T0 dependencies, never GPU execution."""

import csv
import re
from collections import Counter
from pathlib import Path


_MARKER = re.compile(r"(?:SkylineVice )?observed water (wet batch recorded|T0 dependency)\b")
_FRAME = (
    r": frame=FrameGeneration \{ owner: (?P<owner>[0-9]{1,20}), "
    r"epoch: (?P<frame_epoch>[0-9]{1,10}), slot: (?P<slot>[0-9]{1,20}), "
    r"generation: (?P<generation>[0-9]{1,20}) \} "
)
_COUNTS = r" epoch=(?P<game_epoch>[0-9]{1,10}) "
_END = r"(?=$|\s|SkylineVice )"
# water_wet_record.rs prints the tuple with :x? (no 0x). LAST retains the
# second ticket only. None still describes recording but has no T0 receipt.
_BATCH = re.compile(
    _FRAME + r"tickets=(?:None|Some\(\((?P<input>[0-9a-f]{1,16}), "
    r"(?P<ticket>[0-9a-f]{1,16})\)\))" + _COUNTS
    + r"records=(?P<outputs>[0-9]{1,20}) dispatches=(?P<dispatches>[0-9]{1,20}) "
    r"barriers=(?P<barriers>[0-9]{1,20})" + _END
)
_DEPENDENCY = re.compile(
    _FRAME + r"ticket=0x(?P<ticket>[0-9a-f]{1,16})" + _COUNTS
    + r"outputs=(?P<outputs>[0-9]{1,20})" + _END
)
_IDENTITY = ("owner", "frame_epoch", "slot", "generation", "ticket", "game_epoch", "outputs")
_COLUMNS = ("log", "line", "marker_char_offset", "kind", "status", *_IDENTITY,
            "dispatches", "input", "barriers", "batch_line", "batch_char_offset", "detail")


def _fields(match):
    if match is None:
        return None
    values = {}
    for name, value in match.groupdict().items():
        if value is None:
            continue
        if name in ("input", "ticket"):
            if not int(value, 16):
                return None
            values[name] = hex(int(value, 16))
        else:
            number = int(value)
            if number >= 1 << (32 if name.endswith("_epoch") else 64):
                return None
            values[name] = number
    if "input" in values and values["input"] == values["ticket"]:
        return None
    return values


def _rows(log):
    # observe_once suppresses repeats independently at the two sites. A
    # missing or competing record cannot be repaired using a different log.
    batches = {}
    with log.open(encoding="utf-8", errors="replace") as stream:
        for line_no, line in enumerate(stream, 1):
            markers = list(_MARKER.finditer(line))
            for i, marker in enumerate(markers):
                end = markers[i + 1].start() if i + 1 < len(markers) else len(line)
                batch = marker[1] == "wet batch recorded"
                row = dict(log=log.name, line=line_no, marker_char_offset=marker.start(),
                           kind="batch" if batch else "T0")
                fields = _fields((_BATCH if batch else _DEPENDENCY).match(line, marker.end(), end))
                if fields is None:
                    row.update(status="malformed", detail=" ".join(line[marker.start():end].split()))
                else:
                    row.update(fields)
                    key = tuple(fields.get(k) for k in _IDENTITY)
                    if batch:
                        row["status"] = "recorded"
                        if "ticket" in fields:
                            # Do not let a later producer erase an earlier candidate.
                            batches[key] = None if key in batches else (
                                line_no, marker.start(), fields["dispatches"])
                    elif key not in batches:
                        row["status"] = "unmatched"
                    elif batches[key] is None:
                        row["status"] = "ambiguous"
                    else:
                        row["status"] = "paired"
                        row["batch_line"], row["batch_char_offset"], row["dispatches"] = batches[key]
                yield row


def audit_water(output: Path, logs: list[Path]) -> dict:
    """Write one row per observed marker in log order, including joined lines."""
    counts = Counter()
    latest = Counter()
    with (output / "water_receipts.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=_COLUMNS, delimiter="\t", lineterminator="\n",
                                restval="-")
        writer.writeheader()
        for log in logs:
            latest.clear()
            for row in _rows(log):
                writer.writerow(row)
                latest[row["status"]] += 1
            counts.update(latest)
    return {"statuses": dict(counts), "last_log": logs[-1].name if logs else None,
            "last_statuses": dict(latest)}
