"""Join first-observation patch commands within one boot, never infer execution."""
import csv
import re
from collections import Counter
from pathlib import Path

_MARK = re.compile(r"water (patch (?:CS2902 |CS2907 )?|cull (?:CS2902 |CS2909 ))recorded\b")
_KIND = {"patch CS2902 ": "reset", "patch ": "direct", "patch CS2907 ": "indirect",
         "cull CS2902 ": "cull_reset", "cull CS2909 ": "cull"}
_FRAME = (r" FrameGeneration \{ owner: (\d+), epoch: (\d+), slot: (\d+), "
          r"generation: (\d+) \} ")
_CMD = r"(0x[0-9a-fA-F]{1,16}) "
_END = r"(?=$|\s|SkylineVice |water (?:patch|cull) )"
_CAP = r"cap=\[(\d+), (\d+)\]" + _END
_RESET = re.compile(_FRAME + "command=" + _CMD + r"groups=1x1x1 patches=(\d+)" + _END)
_PARSE = {
    "reset": _RESET,
    "direct": re.compile(_FRAME + _CMD + r"062CE751 CS(2904|2906) \[(\d+),1,1\] variation=(1|3) " + _CAP),
    "indirect": re.compile(_FRAME + _CMD + r"args=\+20h " + _CAP),
    "cull_reset": _RESET,
    "cull": re.compile(_FRAME + _CMD + r"cap=(\d{1,10}) output=(\d{1,10})" + _END),
}
_COLUMNS = ("log", "line", "marker_char_offset", "kind", "status", "owner", "epoch",
            "slot", "generation", "command", "shader", "patches", "capacity", "jobs",
            "previous_line", "previous_offset", "next_observed", "output_capacity")


def _link(row, seen):
    kind = row["kind"]
    row["status"] = "unmatched"
    # job.rs skips generation for zero patches. CS2909 still consumes the
    # two resets, but no generation capacity is observable in this case.
    if kind == "direct":
        if row["patches"] == "0":
            return
        path, fields, status = ("reset",), ("patches",), "paired"
    elif kind == "indirect":
        path, fields, status = ("reset", "direct"), ("capacity", "jobs"), "chain"
    elif kind == "cull_reset":
        if row["patches"] == "0" and ("direct" in seen or "indirect" in seen):
            return
        path = ("reset",) if row["patches"] == "0" else ("reset", "direct", "indirect")
        fields, status = ("patches",), "cull_reset_paired"
    else:
        path, fields, status = ("reset", "cull_reset"), ("capacity",), "cull_chain"
        if any(len(seen.get(k, ())) > 1 for k in ("direct", "indirect")):
            row["status"] = "ambiguous"
            return
    if any(len(seen.get(k, ())) > 1 for k in path):
        row["status"] = "ambiguous"
        return
    if any(k not in seen for k in path):
        return
    previous = seen[path[-1]][0]
    if previous["status"] == "ambiguous":
        row["status"] = "ambiguous"
        return
    if previous["status"] == "unmatched":
        return
    if kind == "cull" and previous["patches"] == "0":
        if "direct" in seen or "indirect" in seen:
            return
        fields = ()
    if any(previous[k] != row[k] for k in fields):
        return
    if previous["next_observed"] == "yes":
        row["status"] = "ambiguous"
        return
    for key in ("patches", "capacity", "jobs"):
        if key in previous:
            row.setdefault(key, previous[key])
    row.update(status=status, previous_line=previous["line"],
               previous_offset=previous["marker_char_offset"])
    previous["next_observed"] = "yes"


def _rows(log):
    seen = {}
    rows = []
    with log.open(encoding="utf-8", errors="replace") as stream:
        for number, line in enumerate(stream, 1):
            for marker in _MARK.finditer(line):
                kind = _KIND[marker[1]]
                row = dict(log=log.name, line=number, marker_char_offset=marker.start(),
                           kind=kind, status="malformed")
                rows.append(row)
                match = _PARSE[kind].match(line, marker.end())
                if not match or not int(match[5], 16):
                    continue
                identity = match.groups()[:5]
                row.update(zip(_COLUMNS[5:10], identity))
                if kind in ("reset", "cull_reset"):
                    row.update(shader="2902", patches=match[6], status="recorded")
                elif kind == "direct":
                    if (match[6], match[8]) not in (("2904", "1"), ("2906", "3")):
                        continue
                    row.update(shader=match[6], patches=match[7], capacity=match[9], jobs=match[10])
                elif kind == "indirect":
                    row.update(shader="2907", capacity=match[6], jobs=match[7])
                else:
                    row.update(shader="2909", capacity=match[6], output_capacity=match[7])
                    if not int(match[6]) <= int(match[7]) <= 0xFFFFFFFF:
                        continue
                history = seen.setdefault(identity, {})
                if kind != "reset":
                    _link(row, history)
                if kind != "cull":
                    row["next_observed"] = "no"
                    history.setdefault(kind, []).append(row)
    return rows


def audit_patches(output: Path, logs: list[Path]) -> dict:
    total = Counter()
    latest = Counter()
    with (output / "patch_receipts.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=_COLUMNS, delimiter="\t", lineterminator="\n",
                                restval="-")
        writer.writeheader()
        for log in logs:
            latest.clear()
            for row in _rows(log):
                writer.writerow(row)
                latest[row["status"]] += 1
                if row.get("next_observed") == "no":
                    latest[row["kind"] + "_without_successor"] += 1
            total.update(latest)
    return {"statuses": dict(total), "last_log": logs[-1].name if logs else None,
            "last_statuses": dict(latest)}
