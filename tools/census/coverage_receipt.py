"""Recheck the files and ordered evidence of a coverage batch without rerunning the audit."""

import argparse
import hashlib
import json
import re
from pathlib import Path


def _require(ok, message):
    if not ok:
        raise ValueError(message)


def _digest(value):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value) is not None


def _seal(fields):
    # Detect accidental edits including a reordered or shortened log list.
    # The receipt is a local consistency check, not an authenticated signature.
    data = json.dumps(fields, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(data).hexdigest()


def _report_key(batch, path):
    # Require the lexical key used by report_sha256 to resolve to that exact
    # file. In particular a junction cannot redirect a report outside batch.
    rel = path.absolute().relative_to(batch.absolute())
    key = rel.as_posix()
    root = batch.resolve()
    _require(rel.parts and ".." not in rel.parts and "\\" not in key and ":" not in key
             and path.resolve() == root / rel, f"invalid report path {path}")
    return key


def build_manifest(batch, archive, logs, fingerprints, reports):
    """Keep ordered log identities and the expected report set alongside the input digests."""
    inputs = {}
    for path, digest in fingerprints.items():
        resolved = path.resolve()
        _require(resolved not in inputs, f"duplicate input {resolved}")
        _require(isinstance(digest, bytes) and len(digest) == 32, f"invalid digest for {path}")
        inputs[resolved] = digest.hex()
    _require(inputs, "empty input manifest")
    ordered = [path.resolve() for path in logs]
    _require(len(set(ordered)) == len(ordered), "duplicate log path")
    for path in ordered:
        _require(path in inputs, f"missing log fingerprint {path}")
    keys = [_report_key(batch, path) for path in reports]
    _require(keys, "empty report manifest")
    _require(len(set(map(Path, keys))) == len(keys), "duplicate report path")
    fields = {
        "archive": str(archive.resolve()),
        "inputs": {str(path): digest for path, digest in inputs.items()},
        "logs": list(map(str, ordered)),
        "reports": keys,
    }
    return {**fields, "sha256": _seal(fields)}


def _unique(items):
    fields = {}
    for key, value in items:
        _require(key not in fields, f"duplicate JSON key {key!r}")
        fields[key] = value
    return fields


def seal_summary(summary):
    """Return a sealed snapshot of the complete JSON receipt."""
    fields = {k: v for k, v in summary.items() if k != "summary_sha256"}
    # Counter keys may be integers. Normalize to the strings that will be
    # read back from disk before sorting keys for the checksum.
    snapshot = json.loads(json.dumps(fields, allow_nan=False), object_pairs_hook=_unique)
    return {**snapshot, "summary_sha256": _seal(snapshot)}


def _absolute(value):
    _require(isinstance(value, str) and Path(value).is_absolute()
             and str(Path(value).resolve()) == value, f"invalid resolved path {value!r}")
    return Path(value)


def require_original(summary):
    reports = summary["report_sha256"]
    mv = summary["mainview"]
    t = mv.get("transfers", {})
    _require("archive/mainview_transfers.tsv" in reports and t.get("listed") == mv["calls"]
             and 0 < t["listed"] <= t["direct_calls"]
             and t["direct_calls"] + t["indirect_calls"] + t["exits"] == t["listed"] + t["unlisted"],
             "main-view transfer mismatch")
    elf = summary.get("elf", {})
    statuses = elf.get("statuses", {})
    _require("archive/elf_transfers.tsv.gz" in reports and elf.get("execution_verified") is False
             and elf["roots"] == summary["root_sources"]["roots"]
             and elf["union_sites"] == sum(statuses.values())
             and elf["union_sites"] == summary["closure_delta"]["union_sites"] + statuses.get("elf_only", 0)
             and elf["union_sites"] == sum(elf["kinds"].values()) + statuses.get("outside_elf_walk", 0),
             "ELF transfer mismatch")


def open_questions(summary):
    """Independent scopes overlap. No inferred execution credit from inventory counts."""
    return dict(uncovered_boundary=summary["boundary"]["uncovered"],
                unlisted_calls_or_exits=summary["mainview"]["transfers"]["unlisted"],
                unverified_branch_arms=summary["branches"]["edges"],
                unresolved_branch_targets=summary["branches"]["unresolved"],
                source_parse_gaps=summary["native"]["kinds"].get("syntax_gap", 0),
                passes_without_reviewed_producer=summary["producers"]["unmapped"],
                bytes_outside_reachable_code=summary["payload"]["unresolved"],
                unreferenced_stages=summary["payload"]["unreferenced"],
                passes_without_end_to_end_proof=summary["families"]["passes"])


def require_inventory(summary):
    reports = summary["report_sha256"]
    p = summary.get("payload", {})
    _require("archive/payload_ledger.tsv" in reports and p
             and p["stages"] == summary["shader_integrity"]["stages"]
             and p["references"] == summary["shader_integrity"]["references"]
             and 0 <= p["unreferenced"] <= p["stages"]
             and min(p["reachable"], p["gap"], p["tail"], p["failed"]) >= 0
             and p["bytes"] == p["reachable"] + p["unresolved"] > 0
             and p["unresolved"] == p["gap"] + p["tail"] + p["failed"], "shader byte ledger mismatch")
    if "window_logs" not in summary:
        return
    b = summary.get("branches", {})
    _require("archive/mainview_branches.tsv" in reports and b
             and b["edges"] == 2 * b["conditional"] + b["unconditional"] + b["extra_cases"] > 0
             and b["extra_cases"] == 3
             and 0 <= b["unresolved"] <= b["edges"], "branch inventory mismatch")
    n = summary.get("native", {})
    _require("archive/native_failures.tsv" in reports and "archive/native_sources.tsv" in reports
             and n and n["sites"] == sum(n["kinds"].values()) > 0 and n["files"] > 0
             and n["execution_verified"] is False, "native failure inventory mismatch")
    _require(summary.get("open_questions") == open_questions(summary), "open question counts disagree")


def require_contracts(summary):
    """Reject legacy receipts and enforce aggregate closure across report families."""
    reports = summary["report_sha256"]
    for name in ("binding_coverage", "operation_gaps", "writer_gaps"):
        _require(f"archive/{name}.tsv" in reports, f"missing {name} report")
    for member in ("init", "main"):
        _require(f"archive/{member}/bindings.tsv" in reports, f"missing {member} reflection")
        counts = summary.get("bindings", {}).get(member, {})
        for key in ("references", "passes"):
            _require(counts.get(key) == summary[member][key], f"{member} {key} mismatch")
        _require(sum(counts.get(k, 0) for k in ("empty", "binding", "refused")) == counts["references"],
                 f"{member} reflection totals disagree")
    _require("archive/technique_families.tsv" in reports, "missing technique families")
    _require(summary["families"]["passes"] == sum(summary[m]["passes"] for m in ("init", "main")),
             "technique family pass totals disagree")
    _require(0 < summary["families"]["families"] <= summary["families"]["passes"], "invalid family count")
    for name in ("image_gaps", "refusal_impact", "probe_failures", "stage_consumers"):
        _require(f"archive/{name}.tsv" in reports, f"missing {name} report")
    for field in ("stages", "references"):
        _require(summary["shader_integrity"][field] == sum(summary[m][field] for m in ("init", "main")),
                 f"shader consumer {field} disagree")
    _require(summary["refusal_impact"]["references"] ==
             sum(summary["bindings"][m].get("refused", 0) for m in ("init", "main")),
             "refused reference counts disagree")
    walk = summary.get("boundary", {}).get("walk") or {}
    if walk:
        _require("archive/root_sources.tsv" in reports and summary["root_sources"]["roots"] == walk["roots"],
                 "missing or inconsistent renderer roots")
    if walk.get("direct_closure"):
        _require("archive/closure_delta.tsv" in reports and "closure_delta" in summary,
                 "missing closure delta")
    expected = {Path(p).name for p in summary["manifest"]["logs"]} | set(summary["runtime"]["companions"])
    for name in ("draw_events", "job_events", "writer_mentions", "descriptor_obligations", "compute_mentions",
                 "coverage", "pass_evidence", "jobs"):
        _require(f"archive/{name}.tsv" in reports, f"missing {name} report")
    if "window_logs" in summary:
        mv = summary.get("mainview", {})
        _require("archive/mainview_sites.tsv" in reports and mv.get("execution_verified") is False
                 and mv["rows"] == 323 and mv["calls"] == 442 == sum(mv["groups"].values()),
                 "main-view inventory mismatch")
        require_original(summary)
    require_inventory(summary)
    producers = summary.get("producers", {})
    _require("archive/producer_contract.tsv" in reports and producers.get("execution_verified") is False
             and producers["linked"] + producers["unmapped"] == producers["passes"] == summary["families"]["passes"]
             and producers["mapped"] + producers["non_pass"] == producers["sites"]
             and producers["mapped"] >= producers["linked"], "producer contract mismatch")
    ripple = summary.get("ripples", {})
    _require("archive/ripple_contract.tsv" in reports and "markers" in ripple
             and ripple["markers"] == ripple["events"] >= ripple["unparsed"] >= 0
             and ripple["rows"] >= ripple["events"], "ripple contract mismatch")
    recording = summary.get("recordings", {})
    _require("archive/recording_order.tsv" in reports and recording.get("execution_verified") is False
             and set(recording.get("per_log", {})) == expected
             and sum(recording["per_log"].values()) == sum(recording["events_by_status"].values()),
             "recording order report mismatch")
    jobs = summary["jobs"]
    _require(set(jobs["per_log"]) == expected and sum(jobs["per_log"].values()) == jobs["events"],
             "job event log mismatch")
    _require(summary["writer_mentions"]["occurrences"] ==
             summary["operations"].get("classifications", {}).get("missing_writer", 0),
             "writer mention mismatch")
    ledger = summary["obligations"]
    _require(ledger["passes"] == summary["families"]["passes"], "obligation pass mismatch")
    for field in ("descriptors", "refused", "empty"):
        _require(ledger.get(field, 0) == sum(summary["bindings"][m].get(field, 0) for m in ("init", "main")),
                 f"obligation {field} mismatch")
    _require(sum(ledger.get(k, 0) for k in ("read", "write", "static_sampler")) ==
             ledger.get("descriptors", 0), "unclassified descriptor")
    per_log = summary["operations"]["per_log"]
    _require(set(per_log) == expected, "operation log set mismatch")
    _require({k: v["lines"] for k, v in per_log.items()} ==
             {k: v["lines"] for k, v in summary["runtime"]["inputs"].items()},
             "per-log line totals disagree")
    _require(sum(v["lines"] for v in per_log.values()) == summary["runtime"]["lines"],
             "operation and runtime line totals disagree")


def verify(batch, *, contracts=False):
    receipt = batch / "archive" / "verified.json"
    _report_key(batch, receipt)
    summary = json.loads(receipt.read_text(encoding="utf-8"), object_pairs_hook=_unique)
    _require(isinstance(summary, dict), "invalid receipt")
    manifest = summary.get("manifest")
    _require(isinstance(manifest, dict)
             and set(manifest) == {"archive", "inputs", "logs", "reports", "sha256"},
             "missing or invalid manifest")
    inputs, logs, reports = manifest["inputs"], manifest["logs"], manifest["reports"]
    _require(isinstance(inputs, dict) and inputs and all(map(_digest, inputs.values())),
             "empty or invalid manifest inputs")
    _require(isinstance(logs, list), "invalid manifest logs")
    _require(isinstance(reports, list) and reports and all(isinstance(k, str) for k in reports),
             "empty or invalid manifest reports")
    archive = _absolute(manifest["archive"])
    expected = build_manifest(batch, archive, [_absolute(p) for p in logs],
                              {_absolute(p): bytes.fromhex(h) for p, h in inputs.items()},
                              [batch / key for key in reports])
    _require(expected == manifest, "manifest changed or contains noncanonical report keys")
    hashes = summary.get("report_sha256")
    _require(isinstance(hashes, dict) and hashes.keys() == set(reports),
             "report_sha256 keys differ from manifest")

    # Census inputs can also be reports. Check both commitments but read once.
    files = {}
    def add(path, digest):
        _require(_digest(digest), f"invalid SHA-256 for {path}")
        _require(files.setdefault(path, digest) == digest, f"conflicting SHA-256 for {path}")

    add(archive, summary.get("sha256"))
    for path, digest in inputs.items():
        add(Path(path), digest)
    for key, digest in hashes.items():
        add((batch / key).resolve(), digest)
    for path, digest in files.items():
        _require(path.is_file(), f"missing file {path}")
        with path.open("rb") as stream:
            actual = hashlib.file_digest(stream, "sha256").hexdigest()
        _require(actual == digest, f"stale SHA-256 for {path}")
    if contracts:
        require_contracts(summary)
        if summary.get("boundary", {}).get("status") == "inventoried":
            if __package__:
                from .boot_window import check_window
            else:
                from boot_window import check_window
            if __package__:
                from .native_failures import sources
            else:
                from native_failures import sources
            rust = sources(Path(__file__).resolve().parents[2])
            _require(len(rust) == summary["native"]["files"] and all(str(p.resolve()) in inputs for p in rust),
                     "Rust source inventory changed")
            _require(summary.get("window_logs") == check_window(logs), "unverified boot window")
    checksum = summary.pop("summary_sha256", None)
    _require(_digest(checksum), "missing or invalid summary_sha256")
    _require(checksum == _seal(summary), "coverage summary changed (summary_sha256 mismatch)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", type=Path)
    parser.add_argument("--require-contracts", action="store_true")
    args = parser.parse_args()
    try:
        verify(args.batch, contracts=args.require_contracts)
    except (OSError, ValueError, RuntimeError) as error:
        parser.error(str(error))
    print(f"Coverage receipt verified for {args.batch}")
