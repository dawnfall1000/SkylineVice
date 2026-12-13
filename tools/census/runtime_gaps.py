"""Reconcile pass evidence with complete boot logs and retain unjoined leads."""
import csv
import hashlib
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


def raw_lines(data):
    """Match the pass reader's universal newlines, preserving exact source bytes."""
    start = 0
    for ending in re.finditer(rb"\r\n?|\n", data):
        yield start, data[start:ending.start()]
        start = ending.end()
    if start < len(data):
        yield start, data[start:]


def audit_runtime(output: Path, logs: list[Path], events):
    """Index all lines, including joined lines with independent failure markers.

    Byte offsets and SHA-256 refer to the raw line without its terminator.
    Marker offsets count characters from zero after UTF-8 replacement decoding.
    Each histogram counts a marker class at most once per source line.
    """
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
    joined = Counter()
    with (
        (output / "runtime_gaps.tsv").open("w", encoding="utf-8", newline="") as out,
        (output / "runtime_lines.tsv").open("w", encoding="utf-8", newline="") as index,
    ):
        writer = csv.writer(out, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None)
        writer.writerow(["log", "line", "unjoined_markers", "excerpt"])
        lines = csv.writer(index, delimiter="\t", lineterminator="\n")
        lines.writerow(["log", "line", "byte_offset", "byte_length", "sha256", "status",
                        "kind", "effect", "pass", "marker_char_offsets"])
        for log in logs:
            data = log.read_bytes()
            n = 0
            for n, (offset, raw) in enumerate(raw_lines(data), 1):
                counts["lines"] += 1
                line = raw.decode("utf-8", errors="replace")
                matches = [(m.lastgroup, m.start()) for m in MARKERS.finditer(line)]
                marks = dict.fromkeys(name for name, _ in matches)
                hit = pending.pop((log.name, n), None)
                kind = effect = ordinal = ""
                if hit is not None:
                    key, kind = hit
                    if kind.rsplit("_", 1)[-1] not in line:
                        raise ValueError(f"stale {kind} for {key} at {log.name}:{n}")
                    effect, ordinal = key
                    status = "joined"
                    joined.update(marks.keys())
                elif marks:
                    status = "unmatched"
                    leads.update(marks.keys())
                    start = max(0, matches[0][1] - EXCERPT // 2)
                    excerpt = line[start:start + EXCERPT].rstrip().replace("\t", " ")
                    writer.writerow([log.name, n, ",".join(marks), excerpt])
                else:
                    status = "unclassified"
                counts[status] += 1
                lines.writerow([log.name, n, offset, len(raw), hashlib.sha256(raw).hexdigest(),
                                status, kind, effect, ordinal,
                                ",".join(f"{name}@{position}" for name, position in matches)])
            inputs[log.name] = {"sha256": hashlib.sha256(data).hexdigest(), "lines": n}
    if pending:
        raise ValueError(f"missing pass evidence lines: {list(pending)[:5]}")
    return {**counts, "inputs": inputs, "unjoined_markers": dict(leads), "joined_markers": dict(joined)}
