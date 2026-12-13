"""Reconcile the frame dispatcher map against logged skips, including unknown pairs."""
import csv
import re
from collections import Counter
from pathlib import Path


_MARKER = "unowned render job skipped"
_SKIP_PREFIX = _MARKER + " (logged once): "
_SKIP = re.compile(
    re.escape(_SKIP_PREFIX) + r"type (\d+) fn ([\da-fA-F]{8}) arg 0x[\da-fA-F]+ flags 0x[\da-fA-F]+\b"
)


def _entries(path, name, pattern):
    source = path.read_text(encoding="utf-8")
    block = re.search(
        rf"pub static {name}:\s*\[[^;]+;\s*(\d+)\]\s*=\s*\[(.*?)\];", source, re.S
    )
    if not block:
        raise ValueError(f"{path}: missing {name} array")
    entries = re.findall(pattern, block[2])
    if len(entries) != int(block[1]):
        raise ValueError(f"{path}: incomplete {name} ({len(entries)} of {block[1]})")
    return entries


def job_entries(root):
    return [(int(kind), int(enqueue, 16), int(fn, 16))
            for kind, enqueue, fn in _entries(
                root / "crates/sv-frame/src/frame_graph/job_table.rs", "JOB_TABLE",
                r"JobRow\s*\{\s*job_type:\s*(\d+),\s*enqueue_fn:\s*0x([\da-fA-F_]+),"
                r"\s*job_fn:\s*0x([\da-fA-F_]+),",
            )]


def _events(path, stock):
    with path.open(encoding="utf-8", errors="replace") as source:
        for number, line in enumerate(source, 1):
            # Several threads can write messages on the same physical line.
            for marker in re.finditer(_MARKER, line):
                skip = _SKIP.match(line, marker.start())
                if not skip:
                    raise ValueError(f"malformed job skip at {path}:{number}")
                if int(skip[2], 16) in stock:
                    raise ValueError(f"stock job {skip[2]} skipped at {path}:{number}")
            for match in re.finditer(r"\btype (\d+) fn ([\da-fA-F]{8})\b", line):
                offset = match.start()
                label = ("stock" if line.endswith("stock render job: ", 0, offset) else
                         "refused" if line.endswith("refused render job: ", 0, offset) else
                         "native_failed" if line.endswith("failed: ", 0, offset) else
                         "skipped" if line.endswith(_SKIP_PREFIX, 0, offset) else "unclassified")
                yield number, offset, int(match[1]), int(match[2], 16), label


def audit_jobs(root: Path, output: Path, logs: list[Path]):
    """Count unique type/body pairs. The dispatcher logs only the first skip per body."""
    graph = root / "crates/sv-frame/src/frame_graph"
    table = Counter((kind, fn) for kind, _, fn in job_entries(root))
    stock = {int(fn, 16) for fn in _entries(
        graph / "jobs.rs", "STOCK_JOBS", r'\(\s*0x([\da-fA-F_]+),\s*"'
    )}
    missing = stock - {fn for _, fn in table}
    if missing:
        raise ValueError(f"stock jobs absent from JOB_TABLE: {sorted(missing)}")
    reports = Counter()
    details = {}
    skips = Counter()
    first = {}
    if len({path.name.casefold() for path in logs}) != len(logs):
        raise ValueError("duplicate job log basename")
    per_log = {path.name: 0 for path in logs}
    output.mkdir(parents=True, exist_ok=True)
    with (output / "job_events.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["log", "line", "marker_char_offset", "job_type", "job_fn", "outcome"])
        for path in logs:
            for number, offset, kind, fn, label in _events(path, stock):
                writer.writerow([path.name, number, offset, kind, f"{fn:08X}", label])
                per_log[path.name] += 1
                key = kind, fn
                location = f"{path}:{number}"
                reports[key] += 1
                details.setdefault(key, {}).setdefault(label, location)
                if label == "skipped":
                    skips[key] += 1
                    first.setdefault(key, location)

    counts = dict(stock=0, ownership_unverified=0, observed_skipped=0,
                  observed_skipped_outside_table=0)
    with (output / "jobs.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["job_type", "job_fn", "table_rows", "status", "skip_reports", "first_skip", "reports", "first_by_outcome"])
        for key in sorted(table.keys() | reports.keys()):
            kind, fn = key
            if key in skips:
                status = "observed_skipped" if key in table else "observed_skipped_outside_table"
            elif key not in table:
                status = "observed_outside_table"
                counts.setdefault(status, 0)
            else:
                status = "stock" if fn in stock else "ownership_unverified"
            counts[status] += 1
            writer.writerow([kind, f"{fn:08X}", table[key], status, skips[key], first.get(key, "-"),
                             reports[key], ";".join(f"{k}@{v}" for k, v in details.get(key, {}).items()) or "-"])
    return dict(table_rows=table.total(), table_pairs=len(table), pairs=sum(counts.values()),
                skip_reports=skips.total(), events=reports.total(), per_log=per_log, **counts)
