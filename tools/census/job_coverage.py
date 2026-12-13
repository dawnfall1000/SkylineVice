"""Reconcile the frame dispatcher map against logged skips, including unknown pairs."""
import csv
import re
from collections import Counter
from pathlib import Path


_MARKER = "unowned render job skipped"
_SKIP = re.compile(
    r" \(logged once\): type (\d+) fn ([\da-fA-F]{8}) arg 0x[\da-fA-F]+ flags 0x[\da-fA-F]+\b"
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
    for path in logs:
        with path.open(encoding="utf-8", errors="replace") as source:
            for number, line in enumerate(source, 1):
                location = f"{path}:{number}"
                for match in re.finditer(r"\btype (\d+) fn ([\da-fA-F]{8})\b", line):
                    key = int(match[1]), int(match[2], 16)
                    reports[key] += 1
                    prefix = line[:match.start()]
                    label = ("stock" if prefix.endswith("stock render job: ") else
                             "refused" if prefix.endswith("refused render job: ") else
                             "native_failed" if prefix.endswith("failed: ") else
                             "skipped" if _MARKER in prefix else "unclassified")
                    details.setdefault(key, {}).setdefault(label, location)
                if _MARKER not in line:
                    continue
                for tail in line.split(_MARKER)[1:]:
                    match = _SKIP.match(tail)
                    if not match:
                        raise ValueError(f"malformed job skip at {location}")
                    key = int(match[1]), int(match[2], 16)
                    if key[1] in stock:
                        raise ValueError(f"stock job {match[2]} skipped at {location}")
                    skips[key] += 1
                    first.setdefault(key, location)

    counts = dict(stock=0, ownership_unverified=0, observed_skipped=0,
                  observed_skipped_outside_table=0)
    output.mkdir(parents=True, exist_ok=True)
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
                skip_reports=skips.total(), **counts)
