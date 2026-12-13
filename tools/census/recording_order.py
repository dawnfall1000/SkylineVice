"""Check order of observed recording markers within a single log and frame."""
import csv
import re
from collections import Counter, defaultdict

_MARK = re.compile(r"job82 weathering reset recorded|job82 CS280 recorded|WMG_Rasterize(?:HW|Orthographic) pass [^\r\n]{0,60}? recorded")
_FRAME = (r"FrameGeneration \{ owner: (\d{1,20}), epoch: (\d{1,10}), "
          r"slot: (\d{1,20}), generation: (\d{1,20}) \}")
_STEP = {
    "reset": re.compile(r"job82 weathering reset recorded " + _FRAME),
    "depth": re.compile(r"job82 CS280 recorded \[(\d+), (\d+), (\d+)\] " + _FRAME),
    "water": re.compile(r"WMG_RasterizeHW pass 12 VS6764 PS6826 recorded frame=" + _FRAME +
                        r" command=(0x[0-9a-f]+) extent=Extent2D \{ width: (\d+), height: (\d+) \}"),
    "grid": re.compile(r"WMG_RasterizeOrthographic pass 27 VS6779 PS6836 recorded frame=" + _FRAME +
                       r" command=(0x[0-9a-f]+) extent=Extent2D \{ width: (\d+), height: (\d+) \}"
                       r" target=\[0x[0-9a-f]+\] format=[A-Z0-9_]+ instances=(\d+)(?!\d)"),
}


def observations(log):
    with log.open(encoding="utf-8", errors="replace") as stream:
        for line_no, line in enumerate(stream, 1):
            for marker in _MARK.finditer(line):
                kind = ("reset" if marker[0].startswith("job82 weathering") else
                        "depth" if marker[0].startswith("job82") else
                        "grid" if marker[0].startswith("WMG_RasterizeOrthographic") else "water")
                match = _STEP[kind].match(line, marker.start())
                values = match.groups() if match else ()
                frame = values[-4:] if kind == "depth" else values[:4]
                extra = values[:3] if kind == "depth" else values[4:]
                if (not frame or any(int(v) >= 1 << bits for v, bits in zip(frame, (64, 32, 64, 64)))
                        or any(len(v) > 20 or not int(v, 16 if v.startswith("0x") else 10) for v in extra)):
                    frame = None
                yield line_no, marker.start(), kind, frame, extra


def audit_recordings(root, logs):
    per_log = {}
    totals = Counter()
    with (root / "recording_order.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("log line offset step owner epoch slot generation arguments status".split())
        for log in logs:
            groups = defaultdict(list)
            events = list(observations(log))
            for event in events:
                if event[3]:
                    groups[event[3]].append(event[2])
            statuses = {}
            for key, steps in groups.items():
                if len(set(steps)) != len(steps):
                    status = "ambiguous"
                # The optional list may be empty. Its absence cannot establish
                # selection or execution. A recorded grid requires its prefix.
                elif not set(list(_STEP)[:3]).issubset(steps):
                    status = "incomplete"
                elif steps != list(_STEP)[:len(steps)]:
                    status = "out_of_order"
                else:
                    status = "ordered_recording"
                statuses[key] = status
            per_log[log.name] = len(events)
            for line, offset, kind, key, extra in events:
                status = statuses.get(key, "unrecognized")
                totals[status] += 1
                writer.writerow([log.name, line, offset, kind, *(key or ["-"] * 4),
                                 ",".join(extra) or "-", status])
    return dict(per_log=per_log, events_by_status=dict(totals), execution_verified=False)
