"""Reconcile pass evidence with complete boot logs and retain unjoined leads."""
import csv
import hashlib
import io
import re
from collections import Counter
from pathlib import Path


# Deliberately broad. A counter, a negative message or a stock completion can
# match a marker. Only the pass parser can promote a line to pass evidence.
MARKERS = re.compile(
    r"(?P<failure>fail|refus|trap|fatal|panic|exception|abort|crash|error|\berr\(|assertion)"
    r"|(?P<skip>skip|unowned|no native owner|not native|unknown backing|unsupported|unimplemented|missing)"
    r"|(?P<recording>recorded|recording|records?\b)"
    r"|(?P<submission>submit|submission)"
    r"|(?P<completion>complet|retired)"
    r"|(?P<presentation>present)",
    re.IGNORECASE,
)
EXCERPT = 400


def audit_runtime(output: Path, logs: list[Path], events):
    """Partition lines into joined, unjoined leads and unclassified text."""
    if len({log.name.casefold() for log in logs}) != len(logs):
        raise ValueError("duplicate boot log basename")
    pending = {}
    for key, hits in events.items():
        for kind, name, line in hits:
            location = name, line
            if location in pending:
                raise ValueError(f"duplicate pass evidence at {name}:{line}")
            pending[location] = key, kind

    inputs = {}
    counts = Counter(lines=0, joined=0, unmatched=0, unclassified=0)
    leads = Counter()
    with (output / "runtime_gaps.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None)
        writer.writerow(["log", "line", "unjoined_markers", "excerpt"])
        for log in logs:
            data = log.read_bytes()
            n = 0
            # Match observations()'s universal newlines and replacement policy.
            with io.TextIOWrapper(io.BytesIO(data), encoding="utf-8", errors="replace") as src:
                for n, line in enumerate(src, 1):
                    counts["lines"] += 1
                    hit = pending.pop((log.name, n), None)
                    if hit is not None:
                        key, kind = hit
                        if kind.rsplit("_", 1)[-1] not in line:
                            raise ValueError(f"stale {kind} for {key} at {log.name}:{n}")
                        counts["joined"] += 1
                        continue
                    marks = {}
                    for match in MARKERS.finditer(line):
                        marks.setdefault(match.lastgroup, match.start())
                    if not marks:
                        counts["unclassified"] += 1
                        continue
                    counts["unmatched"] += 1
                    leads.update(marks.keys())
                    start = max(0, next(iter(marks.values())) - EXCERPT // 2)
                    excerpt = line[start:start + EXCERPT].rstrip().replace("\t", " ")
                    writer.writerow([log.name, n, ",".join(marks), excerpt])
            inputs[log.name] = {"sha256": hashlib.sha256(data).hexdigest(), "lines": n}
    if pending:
        raise ValueError(f"missing pass evidence lines: {list(pending)[:5]}")
    return {**counts, "inputs": inputs, "unjoined_markers": dict(leads)}
