"""Join first-observation patch commands within one boot, never infer execution."""
import csv
import re
from collections import Counter
from pathlib import Path

_MARK = re.compile(r"water patch (?:(CS2902|CS2907) )?recorded\b")
_FRAME = (r" FrameGeneration \{ owner: (\d+), epoch: (\d+), slot: (\d+), "
          r"generation: (\d+) \} ")
_CMD = r"(0x[0-9a-fA-F]{1,16}) "
_CAP = r"cap=\[(\d+), (\d+)\](?=$|\s|SkylineVice |water patch )"
_PARSE = {
    "reset": re.compile(_FRAME + "command=" + _CMD + r"groups=1x1x1 patches=(\d+)(?=$|\s|SkylineVice |water patch )"),
    "direct": re.compile(_FRAME + _CMD + r"062CE751 CS(2904|2906) \[(\d+),1,1\] variation=(1|3) " + _CAP),
    "indirect": re.compile(_FRAME + _CMD + r"args=\+20h " + _CAP),
}
_COLUMNS = ("log", "line", "marker_char_offset", "kind", "status", "owner", "epoch",
            "slot", "generation", "command", "shader", "patches", "capacity", "jobs",
            "previous_line", "previous_offset", "next_observed")


def _rows(log):
    seen = {}
    rows = []
    with log.open(encoding="utf-8", errors="replace") as stream:
        for number, line in enumerate(stream, 1):
            for marker in _MARK.finditer(line):
                kind = {"CS2902": "reset", "CS2907": "indirect", None: "direct"}[marker[1]]
                row = dict(log=log.name, line=number, marker_char_offset=marker.start(),
                           kind=kind, status="malformed")
                rows.append(row)
                match = _PARSE[kind].match(line, marker.end())
                if not match or not int(match[5], 16):
                    continue
                identity = match.groups()[:5]
                row.update(zip(_COLUMNS[5:10], identity))
                if kind == "reset":
                    row.update(shader="2902", patches=match[6], status="recorded")
                elif kind == "direct":
                    if (match[6], match[8]) not in (("2904", "1"), ("2906", "3")):
                        continue
                    row.update(shader=match[6], patches=match[7], capacity=match[9], jobs=match[10])
                else:
                    row.update(shader="2907", capacity=match[6], jobs=match[7])
                if kind != "indirect":
                    row["next_observed"] = "no"
                    seen.setdefault((kind, identity), []).append(row)
                if kind == "reset":
                    continue
                direct = kind == "direct"
                candidates = seen.get(("reset" if direct else "direct", identity), [])
                row["status"] = "unmatched"
                if len(candidates) > 1:
                    row["status"] = "ambiguous"
                elif candidates:
                    previous = candidates[0]
                    fields = ("patches",) if direct else ("capacity", "jobs")
                    if not all(previous[k] == row[k] for k in fields):
                        continue
                    if previous["status"] == "ambiguous" or previous["next_observed"] == "yes":
                        row["status"] = "ambiguous"
                    elif direct or previous["status"] == "paired":
                        row.update(status="paired" if direct else "chain",
                                   previous_line=previous["line"],
                                   previous_offset=previous["marker_char_offset"])
                        previous["next_observed"] = "yes"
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
