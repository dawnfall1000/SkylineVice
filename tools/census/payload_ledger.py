"""Rebuild stage-relative byte partitions from decoder gaps and audit the emitted totals."""
import csv
import re
from collections import Counter

if __package__:
    from .archive_raw import MEMBERS
else:
    from archive_raw import MEMBERS


def _index(records, expected, source, member=None):
    found = {}
    for row in records:
        key = member or row["member"], row["stage"]
        if key in found or key not in expected:
            raise ValueError(f"{source}: duplicate or foreign stage {key}")
        found[key] = row
    if found.keys() != expected:
        raise ValueError(f"{source}: missing stage {min(expected - found.keys())}")
    return found


def _partition(key, decoded, size):
    """Produce adjacent half-open intervals. CFG failures grant no reachable bytes."""
    status = decoded["status"]
    gaps = decoded["unreached_ranges"]
    if status in ("cfg_error", "decode_error"):
        if gaps != "-" or any(decoded[k] != "-" for k in ("reachable_bytes", "instructions", "blocks")):
            raise ValueError(f"failed decode claims coverage {key}")
        span = decoded["code_span"]
        if status == "cfg_error":
            if not 0 <= int(span) <= size or int(span) % 4:
                raise ValueError(f"invalid failed CFG span {key}")
        elif span != "-":
            raise ValueError(f"failed decode with span {key}")
        return [(0, size, "failed")]
    if status not in ("claimed", "unclaimed"):
        raise ValueError(f"unknown decoder status {key}")
    span = int(decoded["code_span"])
    if not 0 < span <= size or span % 4:
        raise ValueError(f"invalid code span {key}")
    intervals = []
    cursor = 0
    for gap in gaps.split(",") if gaps else ():
        begin, end = map(int, gap.split(":"))
        if not cursor <= begin < end <= span or begin % 4 or end % 4:
            raise ValueError(f"invalid or overlapping gap {key} {gap}")
        if cursor < begin:
            intervals.append((cursor, begin, "reachable"))
        intervals.append((begin, end, "gap"))
        cursor = end
    if cursor < span:
        intervals.append((cursor, span, "reachable"))
    if span < size:
        intervals.append((span, size, "tail"))
    return intervals


def audit(root, catalogs, rows):
    expected = {(m, s) for m, (stages, _) in catalogs.items() for s in stages}
    if not expected:
        raise ValueError("empty shader catalog")
    decoded = _index(rows(root / "decode.tsv"), expected, "decode")
    ranges = _index(rows(root / "isa_ranges.tsv"), expected, "isa_ranges")
    ledger = []
    totals = dict(stages=len(expected), references=0, bytes=0, reachable=0, unresolved=0,
                  unreferenced=0, gap=0, tail=0, failed=0)
    for member, (stages, passes) in catalogs.items():
        keys = {(member, s) for s in stages}
        payloads = _index(rows(root / member / "isa.tsv"), keys, "isa", member)
        refs = _index(rows(root / member / "references.tsv"), keys, "references", member)
        uses = Counter(s for p in passes.values() if p["stages"] != "-" for s in p["stages"].split(","))
        if uses.keys() - stages.keys():
            raise ValueError(f"unknown shader selector in {member}")
        base, length = MEMBERS[member]
        for key in sorted(keys):
            stage = key[1]
            meta, payload, d, r = stages[stage], payloads[key], decoded[key], ranges[key]
            count = uses[stage]
            if int(refs[key]["pass_count"]) != count:
                raise ValueError(f"reference mismatch {key}")
            sha = payload["sha256"]
            if (not re.fullmatch("[0-9a-f]{64}", sha) or sha != d["sha256"] or sha != r["sha256"]
                    or d["status"] != r["status"]):
                raise ValueError(f"stale stage evidence {key}")
            start, size = int(payload["archive_code_start"]), int(payload["length"])
            wrapper = base + int(meta["wrapper_start"])
            if (size % 4 or not base <= wrapper < start < start + size
                    == wrapper + int(meta["wrapper_len"]) <= base + length):
                raise ValueError(f"invalid payload extent {key}")
            intervals = _partition(key, d, size)
            parts = Counter()
            for a, b, kind in intervals:
                parts[kind] += b - a
            if parts["failed"] == 0 and not 0 < parts["reachable"] == int(d["reachable_bytes"]):
                raise ValueError(f"decoder gap mismatch {key}")
            fields = ("payload_bytes", "reachable_bytes", "unreached_span_bytes", "tail_bytes", "unresolved_bytes")
            amounts = (size, parts["reachable"], parts["gap"], parts["tail"], parts["failed"])
            if parts.total() != size or tuple(int(r[f]) for f in fields) != amounts:
                raise ValueError(f"byte partition mismatch {key}")
            ledger.append((*key, meta["name"], sha, start, count, d["status"], *amounts,
                           ",".join(f"{a}:{b}:{kind}" for a, b, kind in intervals)))
            totals["references"] += count
            totals["unreferenced"] += int(count == 0)
            totals["bytes"] += size
            totals["unresolved"] += size - parts["reachable"]
            for kind, amount in parts.items():
                totals[kind] += amount
    with (root / "payload_ledger.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("member stage name sha256 archive_code_start references status payload_bytes "
                        "reachable_bytes gap_bytes tail_bytes failed_bytes intervals".split())
        writer.writerows(ledger)
    return totals
