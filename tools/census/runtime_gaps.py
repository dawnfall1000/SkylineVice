"""Reconcile pass evidence with complete boot logs and retain unjoined leads."""
import csv
import hashlib
import json
import re
from collections import Counter
from pathlib import Path

if __package__:
    from .shallow_coverage import BINK_HEADER
else:
    from shallow_coverage import BINK_HEADER


# Deliberately broad. A counter, a negative message or a stock completion can
# match a marker. Only the pass parser can promote a line to pass evidence.
MARKERS = re.compile(
    r"(?P<failure>fail|refus|trap|fatal|panic|exception|abort|crash|error|\berr\(|assertion)"
    r"|(?P<skip>skip|unowned|no native owner|not native|unknown backing|unsupported|unimplemented|missing)"
    r"|(?P<dependency>unavailable|needs writer dependency|needs write-to-sample barrier)"
    r"|(?P<recording>recorded|recording|records?\b)"
    r"|(?P<submission>submit|submission)"
    r"|(?P<completion>complet|retired)"
    r"|(?P<presentation>present)",
    re.IGNORECASE,
)
EXCERPT = 400
# Rank explicit stop language above broad substring hits such as error counters.
_STOP = re.compile(r"\b(?:failed\s*:|refused\s*:|panic(?:ked)?\b|fatal\b|crash(?:ed)?\b|trap\b|abort(?:ed)?\b|assertion failed\b)", re.I)

# These are the event spellings in archive_coverage.observations. A second
# renderer diagnostic can be interleaved before the line terminator.
_EVENT = {
    "model_recorded": re.compile(r"observed model mesh (?:[\w-]+ )*?(recorded):"),
    "proxy_recorded": re.compile(r"mesh list (recorded) graph="),
    "meshlet_recorded": re.compile(r"observed meshlet material (recorded):"),
    "model_refused": re.compile(r"native model phase \d+ (refused):"),
}
_WARM = re.compile(
    r"SkylineVice shallow-coverage v1 variation=\d+ stage=\S+ hash=\S+ "
    rf"state=(built|indexed|failed)(?=\b|SkylineVice |{BINK_HEADER.pattern})"
)


def _attributed(kind, line):
    """Return one marker offset or None if ownership is ambiguous."""
    if kind in _EVENT:
        word = kind.rsplit("_", 1)[1]
        candidates = [m.start() for m in re.finditer(rf"\b{word}\b", line)]
        if not candidates:
            raise ValueError(f"stale {kind} evidence")
        anchored = [m.start(1) for m in _EVENT[kind].finditer(line)]
        if anchored:
            return anchored[0] if len(anchored) == 1 else None
        # A standalone keyword can identify a legacy event, but never borrow
        # a keyword from another recognized parser.
        if len(candidates) == 1 and not any(p.search(line) for p in _EVENT.values()):
            return candidates[0]
    elif kind in ("prewarm_built", "prewarm_indexed", "prewarm_failed"):
        anchored = [m.start(1) for m in _WARM.finditer(line) if kind == "prewarm_" + m[1]]
        if not anchored:
            raise ValueError(f"stale {kind} evidence")
        if len(anchored) == 1:
            return anchored[0]
    return None


def raw_lines(data):
    """Match the pass reader's universal newlines, preserving exact source bytes."""
    start = 0
    for ending in re.finditer(rb"\r\n?|\n", data):
        yield start, data[start:ending.start()]
        start = ending.end()
    if start < len(data):
        yield start, data[start:]


def wet_packets(line):
    """Preserve each type 82 preflight. Optional rows are compacted by mask."""
    for match in re.finditer(r"wet packets=", line):
        tail = line[match.end():]
        try:
            if not tail.startswith("Ok("):
                raise ValueError
            records, end = json.JSONDecoder().raw_decode(tail, 3)
            if (tail[end:end+1] != ")" or not isinstance(records, list)
                    or not 4 <= len(records) <= 7
                    or any(not isinstance(s, str) or not re.match(fr"record {i}[: ]", s)
                           for i, s in enumerate(records))):
                raise ValueError
        except ValueError:
            yield match.start(), "-", "unresolved_batch", tail[:EXCERPT]
            continue
        for i, detail in enumerate(records):
            if detail.startswith(f"record {i}:"):
                status = "preflight_error"
            elif "needs writer dependency" in detail:
                status = "missing_writer"
            elif "needs write-to-sample barrier" in detail:
                status = "needs_barrier"
            elif re.match(fr"record {i} \d+ sets, uploaded gen=", detail):
                status = "uploaded_input"
            else:
                status = "unknown"
            yield match.start(), i, status, detail


def companions(logs):
    """Kyty puts the fault context and exception PC on the other stream."""
    return [p.with_suffix("") for p in logs if p.name.endswith(".log.err")
            and p.with_suffix("").is_file() and p.with_suffix("") not in logs]


def audit_runtime(output: Path, logs: list[Path], events, *, companion_logs=()):
    """Index all lines, including joined lines with independent failure markers.

    Byte offsets and SHA-256 refer to the raw line without its terminator.
    Marker offsets count characters from zero after UTF-8 replacement decoding.
    Each histogram counts a marker class at most once per source line.
    """
    streams = [*logs, *companion_logs]
    if len({log.name.casefold() for log in streams}) != len(streams):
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
    blockers = []
    wet = Counter()
    latest = Counter()
    with (
        (output / "wet_packets.tsv").open("w", encoding="utf-8", newline="") as packets,
        (output / "runtime_gaps.tsv").open("w", encoding="utf-8", newline="") as out,
        (output / "runtime_lines.tsv").open("w", encoding="utf-8", newline="") as index,
    ):
        packet = csv.writer(packets, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None)
        packet.writerow("log line marker_char_offset record status detail".split())
        writer = csv.writer(out, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None)
        writer.writerow(["log", "line", "unjoined_markers", "excerpt", "marker_char_offsets"])
        lines = csv.writer(index, delimiter="\t", lineterminator="\n")
        lines.writerow(["log", "line", "byte_offset", "byte_length", "sha256", "status",
                        "kind", "effect", "pass", "marker_char_offsets"])
        for log in streams:
            data = log.read_bytes()
            n = 0
            for n, (offset, raw) in enumerate(raw_lines(data), 1):
                counts["lines"] += 1
                line = raw.decode("utf-8", errors="replace")
                for pos, index_in_batch, state, detail in wet_packets(line):
                    packet.writerow([log.name, n, pos, index_in_batch, state, " ".join(detail.split())])
                    wet[state] += 1
                    if log == logs[-1]:
                        latest[state] += 1
                matches = [(m.lastgroup, m.start()) for m in MARKERS.finditer(line)]
                # Failed prewarms already have a failure marker at the state.
                warm = [("prewarm", m.start(1)) for m in _WARM.finditer(line) if m[1] != "failed"]
                if warm:
                    matches = sorted(matches + warm, key=lambda row: row[1])
                hit = pending.pop((log.name, n), None)
                kind = effect = ordinal = ""
                credited = None
                if hit is not None:
                    key, kind = hit
                    try:
                        credited = _attributed(kind, line)
                    except ValueError as exc:
                        raise ValueError(f"{exc} for {key} at {log.name}:{n}") from exc
                    effect, ordinal = key
                    status = "joined"
                else:
                    status = "unmatched" if matches else "unclassified"
                joined.update(name for name, pos in matches if pos == credited)
                gaps = [(name, pos) for name, pos in matches if pos != credited]
                if log == logs[-1] or (log in companion_logs and log == logs[-1].with_suffix("")):
                    for name, pos in gaps:
                        if name not in ("failure", "skip", "dependency"):
                            continue
                        fault = name == "failure" and line[:pos].endswith("Unhandled host ")
                        # Kyty describes the installed trap before it runs any guest code.
                        # Keep that line searchable without ranking setup as an actual fault.
                        setup = line.startswith("SkylineVice: native AMPR provider:") and line[:pos].endswith("rebound to the ")
                        stopped = fault or (_STOP.match(line, pos) and not setup)
                        tier = 0 if stopped else 1 if name == "failure" else 2
                        excerpt = line[max(0, pos - 120):pos + EXCERPT - 120]
                        blockers.append((tier, log.name, n, pos, name, " ".join(excerpt.split())))
                leads.update({name for name, _ in gaps})
                # Split widely separated markers so each has surrounding text.
                i = 0
                while i < len(gaps):
                    start = max(0, gaps[i][1] - EXCERPT // 2)
                    end = start + EXCERPT
                    j = i + 1
                    while j < len(gaps) and gaps[j][1] + 32 <= end:
                        j += 1
                    chunk = gaps[i:j]
                    writer.writerow([log.name, n, ",".join(dict.fromkeys(k for k, _ in chunk)),
                                     line[start:end].rstrip().replace("\t", " "),
                                     ",".join(f"{k}@{pos}" for k, pos in chunk)])
                    i = j
                counts[status] += 1
                lines.writerow([log.name, n, offset, len(raw), hashlib.sha256(raw).hexdigest(),
                                status, kind, effect, ordinal,
                                ",".join(f"{name}@{position}" for name, position in matches)])
            inputs[log.name] = {"sha256": hashlib.sha256(data).hexdigest(), "lines": n}
    if pending:
        raise ValueError(f"missing pass evidence lines: {list(pending)[:5]}")
    ranked = Counter()
    with (output / "blockers.tsv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow("priority log line marker_char_offset marker excerpt".split())
        for row in sorted(blockers, key=lambda r: (r[0], r[2], r[3])):
            writer.writerow(row)
            ranked[str(row[0])] += 1
    return {**counts, "companions": [p.name for p in companion_logs], "last_blocker_candidates": dict(ranked), "wet_packets": dict(wet), "last_wet_packets": dict(latest), "inputs": inputs, "unjoined_markers": dict(leads), "joined_markers": dict(joined)}
