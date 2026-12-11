"""Which game-core -> renderer boundary edges are still uncovered in the staged PE.

Static map, not a boot: joins docs/engine/renderer-boundary/boundary_edges.tsv (5,116 call sites
from game-side code into renderer entry points) with the byte diff of the staged PE against the
converted stock PE. An edge is covered when
  * its call site bytes are patched (a call-site arm), or
  * a reviewed whole-body callee entry cut is installed, or
  * a reviewed whole-body caller entry cut is installed, or
  * the caller is a render-job body the native dispatcher owns or skips (job table), or
  * a reviewed covered.tsv rule proves every named inside-cut is installed, or
  * a reviewed stock-ok/stock-guard rule allows stock CPU work.
Rules with missing arm cuts or guard evidence remain UNCOVERED. This is a context-isolation
census, not proof of successful rendering or lifetime replay. Indirect edges are not enumerated.

  py -3.12 tools/census/boundary_coverage.py [baseline.exe] [staged.exe] > target/census/boundary-uncovered.tsv
"""
import csv
import hashlib
import re
import struct
import sys
from dataclasses import dataclass
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SHIFT = 0x10000


def sections(d):
    pe = struct.unpack_from("<I", d, 0x3C)[0]
    n = struct.unpack_from("<H", d, pe + 6)[0]
    o0 = pe + 24 + struct.unpack_from("<H", d, pe + 20)[0]
    out = []
    for i in range(n):
        o = o0 + i * 40
        vs, va, rs, ro = struct.unpack_from("<IIII", d, o + 8)
        out.append((va, max(vs, rs), ro, rs))
    return out


def reader(d):
    secs = sections(d)

    def read(rva, n):
        for va, size, ro, rs in secs:
            if va <= rva and rva + n <= va + rs:
                o = ro + rva - va
                return d[o:o + n]
        return b""
    return read


@dataclass(frozen=True)
class CoverageRule:
    classification: str
    reason: str
    evidence_site: str
    patched_sites: tuple[int, ...]
    stock_spans: tuple[tuple[int, bytes], ...]


def load_rules(path):
    """Explicit reviewed evidence, never addresses scraped from narrative prose.

    covered-inside requires ALL named console arms to be installed E9 cuts.
    stock-guard requires exact guard spans (VA:hex, separated by semicolons)
    unchanged in both images. pending rows deliberately grant no coverage.
    """
    rules = {}
    with path.open(encoding="utf-8", newline="") as source:
        for line, row in enumerate(csv.DictReader(source, delimiter="\t"), 2):
            def address(value):
                if not re.fullmatch(r"[0-9A-Fa-f]{8}", value):
                    raise ValueError(f"{path}:{line}: invalid ELF VA {value!r}")
                return int(value, 16)

            callee = address(row["callee"])
            if callee in rules:
                raise ValueError(f"{path}:{line}: duplicate callee")
            classification = row["class"]
            if classification not in {"covered-inside", "stock-ok", "stock-guard", "pending"}:
                raise ValueError(f"{path}:{line}: unknown class {classification!r}")
            sites = tuple(address(s) for s in row["patched_sites"].split(";") if s)
            spans = []
            for span in filter(None, row["stock_spans"].split(";")):
                site, expected = span.split(":", 1)
                if not re.fullmatch(r"(?:[0-9A-Fa-f]{2})+", expected):
                    raise ValueError(f"{path}:{line}: invalid stock bytes")
                spans.append((address(site), bytes.fromhex(expected)))
            if not row["reason"].strip() or not row["evidence_site"].strip():
                raise ValueError(f"{path}:{line}: missing reason/evidence")
            if classification == "covered-inside" and not sites:
                raise ValueError(f"{path}:{line}: inside-cut has no console arms")
            if classification == "stock-guard" and not spans:
                raise ValueError(f"{path}:{line}: guarded stock needs exact guard spans")
            rules[callee] = CoverageRule(classification, row["reason"], row["evidence_site"], sites, tuple(spans))
    return rules


def rule_status(rule, rb, rs):
    """Coverage is context isolation, not successful rendering/lifetime replay."""
    if rule.classification == "pending":
        return None
    for site in rule.patched_sites:
        original, staged = rb(site + SHIFT, 5), rs(site + SHIFT, 5)
        # Only reviewed console-arm sites may appear here. Never count an existing
        # converter E9 shim (even retargeted) or a staged trap as an inside-cut.
        if (len(original) != 5 or len(staged) != 5 or original == staged
                or original[0] == 0xE9 or staged[0] != 0xE9):
            return None
    for site, expected in rule.stock_spans:
        if rb(site + SHIFT, len(expected)) != expected or rs(site + SHIFT, len(expected)) != expected:
            return None
    return {"covered-inside": "callee-covered-inside", "stock-ok": "callee-stock-ok",
            "stock-guard": "callee-stock-guard"}[rule.classification]


@dataclass(frozen=True)
class EntryCut:
    scope: str
    stock_prefix: bytes


def load_entry_cuts(path):
    """Unknown entries fail closed. E9 alone proves no stock-body exclusion."""
    cuts = {}
    with path.open(encoding="utf-8", newline="") as source:
        for line, row in enumerate(csv.DictReader(source, delimiter="\t"), 2):
            if not re.fullmatch(r"[0-9A-Fa-f]{8}", row["entry"]):
                raise ValueError(f"{path}:{line}: invalid entry")
            entry = int(row["entry"], 16)
            if entry in cuts or row["scope"] not in {"whole", "partial", "observer"}:
                raise ValueError(f"{path}:{line}: duplicate entry or invalid scope")
            prefix = row["stock_prefix"]
            if not re.fullmatch(r"(?:[0-9A-Fa-f]{2}){5,}", prefix):
                raise ValueError(f"{path}:{line}: missing exact stock prefix")
            if not row["reason"].strip() or not row["evidence"].strip():
                raise ValueError(f"{path}:{line}: missing reason/evidence")
            cuts[entry] = EntryCut(row["scope"], bytes.fromhex(prefix))
    return cuts


def whole_entry_installed(entry, cuts, rb, rs):
    cut = cuts.get(entry)
    if cut is None or cut.scope != "whole":
        return False
    n = len(cut.stock_prefix)
    original, staged = rb(entry + SHIFT, n), rs(entry + SHIFT, n)
    return (original == cut.stock_prefix and len(staged) == n and staged != original
            and original[0] != 0xE9 and staged[0] == 0xE9)


def edge_status(caller, site, callee, rb, rs, cuts, coverage, native_jobs):
    if caller in native_jobs:
        return "caller-native-job"
    if whole_entry_installed(caller, cuts, rb, rs):
        return "caller-entry-cut"
    # Entry observers/partial cuts cannot masquerade as site arms either.
    a, b = rb(site + SHIFT, 5), rs(site + SHIFT, 5)
    if site not in {caller, callee} and len(a) == len(b) == 5 and a != b:
        return "site-arm"
    if whole_entry_installed(callee, cuts, rb, rs):
        return "callee-entry-cut"
    return coverage.get(callee) or "UNCOVERED"


def main():
    base = Path(sys.argv[1] if len(sys.argv) > 1 else "D:/SkylineVice/target/ps5-boot-current/retail.exe").read_bytes()
    stage = Path(sys.argv[2] if len(sys.argv) > 2 else "D:/SkylineVice/target/stage/retail.exe").read_bytes()
    rb, rs = reader(base), reader(stage)
    print(f"baseline_sha256={hashlib.sha256(base).hexdigest()}", file=sys.stderr)
    print(f"staged_sha256={hashlib.sha256(stage).hexdigest()}", file=sys.stderr)

    cuts = load_entry_cuts(ROOT / "docs/engine/boundary-coverage/entry-cuts.tsv")

    rules = load_rules(ROOT / "docs/engine/boundary-coverage/covered.tsv")
    coverage = {callee: rule_status(rule, rb, rs) for callee, rule in rules.items()}
    for callee, rule in rules.items():
        if coverage[callee] is None:
            print(f"allowlist not satisfied: {callee:08X} ({rule.classification}): {rule.reason}", file=sys.stderr)

    # Render-job bodies: owned or skipped by the native dispatcher (never entered on the title side)
    # unless listed as stock in sv-frame STOCK_JOBS.
    jobs, stock_jobs = set(), set()
    job_src = (ROOT / "crates/sv-frame/src/frame_graph/job_table.rs").read_text(encoding="utf-8")
    for part in job_src.split("job_fn: 0x")[1:]:
        jobs.add(int(part[:8].replace("_", ""), 16))
    jobs_rs = (ROOT / "crates/sv-frame/src/frame_graph/jobs.rs").read_text(encoding="utf-8")
    stock_block = jobs_rs.split("pub static STOCK_JOBS")[1].split("];")[0]
    for tok in stock_block.split("0x")[1:]:
        stock_jobs.add(int(tok[:8], 16))
    native_jobs = jobs - stock_jobs

    edges = list(csv.DictReader(open(next(p for p in (ROOT / "docs/engine/renderer-boundary/boundary_edges.tsv", Path("D:/SkylineVice/docs/engine/renderer-boundary/boundary_edges.tsv")) if p.exists()), encoding="utf-8"), delimiter="\t"))
    w = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    w.writerow(["caller", "caller_name", "call_site", "kind", "callee", "callee_name", "callee_subsystem", "status"])
    by_status = defaultdict(int)
    uncovered_callees = defaultdict(int)
    for e in edges:
        caller, site, callee = (int(e[k], 16) for k in ("caller", "call_site", "callee"))
        status = edge_status(caller, site, callee, rb, rs, cuts, coverage, native_jobs)
        if status == "UNCOVERED":
            uncovered_callees[(e["callee"], e["callee_name"], e["callee_subsystem"])] += 1
        by_status[status] += 1
        if status == "UNCOVERED":
            w.writerow([e["caller"], e["caller_name"], e["call_site"], e["kind"], e["callee"], e["callee_name"], e["callee_subsystem"], status])
    print(dict(by_status), file=sys.stderr)
    print(f"{len(uncovered_callees)} uncovered renderer entry points; top by game-side sites:", file=sys.stderr)
    for (va, name, sub), n in sorted(uncovered_callees.items(), key=lambda kv: -kv[1])[:60]:
        print(f"  {n:5d}  {va} {name} [{sub}]", file=sys.stderr)


if __name__ == "__main__":
    main()
