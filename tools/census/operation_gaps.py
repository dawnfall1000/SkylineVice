"""Index explicit missing-work diagnostics independently of pass joins and stop ranking."""
import csv
import re
from collections import Counter
from pathlib import Path


# One row per marker, including repeated messages on a physical line. A
# diagnostic can have more than one marker. The counts are not dispatch counts.
_RULES = {
    "compute_entry_skipped": r"compute[- ]item\s+entry\s+skipped",
    "dispatch_skipped": r"(?:dispatch(?:es)?\s+skip(?:ped)?|skip(?:ped|ping)?\s+(?:this\s+)?(?:compute\s+)?dispatch|without (?:this )?dispatch)",
    "draw_skipped": r"(?:draw(?:s| call)?\s+skip(?:ped)?|skip(?:ped|ping)?\s+(?:this\s+)?draw|without (?:this )?draw)",
    "missing_writer": r"(?:(?:missing|no|needs?|without)\s+(?:a\s+)?(?:matching\s+|prior\s+|current\s+)?writers?|no producer|writer\s+(?:missing|unavailable|unverified))",
    "missing_barrier": r"needs? (?:a )?(?:write-to-sample |sampling )?barrier",
    "refusal": r"refus(?:ed|al|ing|es?)",
    "unimplemented": r"(?:unimplemented|not (?:yet )?implemented|todo|not supported|unsupported)",
    "unowned": r"(?:unowned|no (?:native )?owner|needs? (?:a )?native owner|not native)",
    "missing_input": r"(?:missing|unresolved|unavailable|unknown backing|unbound|not bound)",
    "failure": r"(?:fail(?:ed|ures?|ing|s)?|errors?|err(?=\()|panic(?:ked)?|fatal|trap(?:ped)?|abort(?:ed)?|crash(?:ed)?|exception|assertion failed)",
    "skipped": r"(?:skip(?:ped|ping)?|omitted|not (?:recorded|submitted|dispatched|drawn|executed))",
}
_MARKER = re.compile(
    r"(?<!\w)(?:" + "|".join(f"(?P<{k}>{v})" for k, v in _RULES.items())
    + r")(?!\w)(?!\s*[:=]\s*(?:0|false|none)\b)", re.I,
)
_VA = re.compile(r"(?<!\w)(?:0x)?(0[0-9a-f]{7})(?!\w)", re.I)
_ENTRY = re.compile(r"\s*:?\s*compute[- ]item\s+entry\s+(?:0x)?([0-9a-f]{8})\b", re.I)


def _location(line, marker):
    """Prefer a named entry. Never borrow an address from a neighbouring log message."""
    start, end = marker.span()
    left = max(0, start - 144, line.rfind("SkylineVice ", max(0, start - 144), start))
    right = line.find("SkylineVice ", end, end + 256)
    if right < 0:
        right = end + 256
    excerpt = " ".join(line[left:right].split())
    if marker.lastgroup == "compute_entry_skipped":
        entry = _ENTRY.match(line, end)
        return (entry[1].upper() if entry else ""), excerpt
    candidates = {m[1].upper() for m in _VA.finditer(excerpt) if m[1] != "00000000"}
    return (candidates.pop() if len(candidates) == 1 else ""), excerpt


def audit_operations(root: Path, logs: list[Path]) -> dict:
    """Stream supplied boot logs and companions in order without inferring completion."""
    if len({p.name.casefold() for p in logs}) != len(logs):
        raise ValueError("duplicate boot log basename")
    root.mkdir(parents=True, exist_ok=True)
    totals = Counter()
    per_log = {}
    with (root / "operation_gaps.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("log line marker_char_offset va classification excerpt".split())
        for log in logs:
            counts = Counter()
            number = 0
            with log.open(encoding="utf-8", errors="replace") as stream:
                for number, line in enumerate(stream, 1):
                    for marker in _MARKER.finditer(line):
                        va, excerpt = _location(line, marker)
                        writer.writerow([log.name, number, marker.start(), va, marker.lastgroup, excerpt])
                        counts[marker.lastgroup] += 1
            totals.update(counts)
            per_log[log.name] = {"lines": number, "occurrences": sum(counts.values()), "classifications": dict(counts)}
    return {"occurrences": sum(totals.values()), "classifications": dict(totals), "per_log": per_log}


_WRITERS = re.compile(r"\bCS(\d+) needs writers\b")
_SLOT = re.compile(r"(USER\[\d+\][^\s\"]*) record=([0-9a-fA-F]+)\b")


def audit_writers(root, logs, catalogs, rows):
    """Preserve even malformed producer failures. Never infer the writer from order."""
    from collections import defaultdict
    failures = []
    for path in logs:
        with path.open(encoding="utf-8", errors="replace") as stream:
            for n, line in enumerate(stream, 1):
                if "needs writers" not in line:
                    continue
                events = list(_WRITERS.finditer(line))
                for i, event in enumerate(events):
                    end = events[i+1].start() if i+1 < len(events) else len(line)
                    body = line[event.end():end].split(" checks=", 1)[0]
                    slots = list(_SLOT.finditer(body))
                    key = path.name, n, event.start(), "5-" + event[1]
                    if not slots or body.count("record=") != len(slots):
                        failures.append((*key, "-", "-", "-", "-"))
                    for j, slot in enumerate(slots):
                        detail = body[slot.end():slots[j+1].start() if j+1 < len(slots) else len(body)]
                        resource = re.search(r"root=([0-9a-fA-F]+) generation=(\d+)", detail)
                        failures.append((*key, slot[1], slot[2], *(resource.groups() if resource else ("-", "-"))))
    wanted = {(row[3], row[4]) for row in failures}
    matches = defaultdict(list)
    if wanted:
        for member, (_, passes) in catalogs.items():
            names = {(p["effect_id"], p["pass"]): p["effect"] for p in passes.values()}
            for b in rows(root / member / "bindings.tsv"):
                key = b["stage"], b["origin"]
                if key in wanted and b["status"] == "binding":
                    matches[key].append((member, names[b["effect_id"], b["pass"]], b["pass"], b["index"], b["kind"]))
    totals = Counter()
    with (root / "writer_gaps.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("log line marker_char_offset stage origin record root generation candidates member effect pass index kind".split())
        for failure in failures:
            candidates = matches[failure[3:5]]
            totals["unmatched" if not candidates else "unique" if len(candidates) == 1 else "ambiguous"] += 1
            for candidate in candidates or [("-",) * 5]:
                writer.writerow([*failure, len(candidates), *candidate])
    return {"failures": len(failures), "reflection_candidates": totals}
