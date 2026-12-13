"""Audit mounted FXDB reports against the original RPF and rank observed passes."""
import argparse
import csv
import hashlib
import json
import re
import os
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

if __package__:
    from . import mainview_branches, native_failures, payload_ledger
    from . import boot_window, obligations, closure_delta, refusal_impact, shader_integrity, root_sources
    from .binding_coverage import audit_bindings
    from .operation_gaps import audit_operations, audit_image_gaps, audit_writers, audit_writer_mentions
    from . import coverage_matrix, coverage_receipt
    from .pass_evidence import write_evidence
    from .shallow_coverage import read_shallow
    from .isa_coverage import prioritize, inspect_isa
    from .job_coverage import audit_jobs
    from .runtime_gaps import audit_runtime, companions
    from .patch_receipts import audit_patches
    from .water_receipts import audit_water
    from . import producer_contract, ripple_contract, mainview_sites, elf_transfers
    from .recording_order import audit_recordings
    from .archive_raw import MEMBERS, partition_archive, read_archive
else:
    import mainview_branches, native_failures, payload_ledger
    import boot_window, obligations, closure_delta, refusal_impact, shader_integrity, root_sources
    from binding_coverage import audit_bindings
    from operation_gaps import audit_operations, audit_image_gaps, audit_writers, audit_writer_mentions
    import coverage_matrix, coverage_receipt
    from pass_evidence import write_evidence
    from shallow_coverage import read_shallow
    from isa_coverage import prioritize, inspect_isa
    from job_coverage import audit_jobs
    from runtime_gaps import audit_runtime, companions
    from patch_receipts import audit_patches
    from water_receipts import audit_water
    import producer_contract, ripple_contract, mainview_sites, elf_transfers
    from recording_order import audit_recordings
    from archive_raw import MEMBERS, partition_archive, read_archive
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from dump_path import shader_argument


def check(ok, message):
    if not ok:
        raise ValueError(message)


def rows(path):
    with path.open(encoding="utf-8", newline="") as src:
        for i, row in enumerate(csv.DictReader(src, delimiter="\t", quoting=csv.QUOTE_NONE), 2):
            check(None not in row and None not in row.values(), f"{path}:{i} incomplete row")
            yield row


def verify_member(directory, raw):
    check(int((directory / "effects.count").read_text()) == raw["effects"], "effect count mismatch")
    stages = {}
    for r in rows(directory / "stages.tsv"):
        key = r["stage"]
        identity = r["name"], int(r["key"], 16), int(r["wrapper_start"]), int(r["wrapper_len"])
        check(key not in stages and raw["stages"].get(key) == identity, f"{directory}: wrong or duplicate stage {key} {identity}")
        check(r["state"] in {"ready", "retail_skip", "unlowered"}, f"bad stage state {key}")
        if r["state"] != "retail_skip":
            check(re.fullmatch("[0-9a-f]{16}", r["code_hash"]), f"missing hash {key}")
        stages[key] = r
    check(stages.keys() == raw["stages"].keys(), f"{directory}: missing stages {list(raw['stages'].keys()-stages.keys())[:5]}")
    passes, seen, used = {}, set(), Counter()
    for r in rows(directory / "passes.tsv"):
        ordinal = int(r["effect_id"]), int(r["pass"])
        key = r["effect"], ordinal[1]
        identity = (key[0], int(r["technique_id"]), r["technique"], int(r["variation"]),
                    r["stages"], int(r["record"]))
        check(ordinal not in seen and key not in passes and raw["passes"].get(ordinal) == identity,
              f"{directory}: wrong or duplicate pass {ordinal} {identity}")
        check(r["kind"] in {"fast_launch", "other_ngg", "vertex", "compute", "unlowered", "adapter_error"}
              and r["primary"] not in ("", "-") and r["fragment"], f"unclassified pass {key}")
        ids = r["stages"].split(",") if r["stages"] != "-" else []
        check(all(s in stages for s in ids), f"missing stage reference {key}")
        if r["kind"] != "unlowered":
            check(all(stages[s]["state"] == "ready" for s in ids), f"invalid ready linkage {key}")
            check(any(s.startswith("1-") for s in ids) == (r["fragment"] != "-")
                  or r["kind"] == "compute", f"missing fragment result {key}")
        used.update(ids)
        seen.add(ordinal)
        passes[key] = r
    check(seen == raw["passes"].keys(), f"{directory}: missing passes {list(raw['passes'].keys()-seen)[:5]}")
    with (directory / "references.tsv").open("w", encoding="utf-8") as out:
        print("stage\tpass_count", file=out)
        for key in stages:
            print(key, used[key], sep="\t", file=out)
    return stages, passes, dict(effects=raw["effects"], stages=len(stages), passes=len(passes),
        unreferenced=len(stages)-len(used), references=sum(used.values()),
        states=Counter(s["state"] for s in stages.values()), kinds=Counter(r["kind"] for r in passes.values()),
        generic_primary_lowered=sum(r["primary"] == "lowered" for r in passes.values()),
        generic_fragment_lowered=sum(r["fragment"] == "pixel lowered" for r in passes.values()))


def routes(batch, stages, passes):
    results = defaultdict(dict)
    for route in ("model", "proxy"):
        for r in rows(batch / f"{route}.tsv"):
            key = r["effect"], int(r["pass"])
            check(key in passes and route not in results[key] and r["result"], f"invalid {route} pass {key}")
            ids = passes[key]["stages"].split(",")
            stage = r["stage"] if route == "model" else "0-" + r["vertex"]
            ps = next((f"Some({s[2:]})" for s in ids if s.startswith("1-")), "None")
            check(stage in ids and stage.startswith(("0-", "5-")) and stages[stage]["code_hash"] == r["code_hash"] and r["fragment"] == ps,
                  f"wrong {route} pair or hash {key}")
            results[key][route] = r["result"]
    missing = [(k, route) for k, p in passes.items() if p["kind"] == "fast_launch"
               for route in ("model", "proxy") if route not in results[k]]
    check(not missing, f"{len(missing)} untested fast-launch routes {missing[:5]}")
    return results


_DRAW = re.compile(r"observed model mesh (?:[\w-]+ )*recorded:|mesh list recorded graph=|"
                   r"observed meshlet material recorded:|native model phase \d+ refused:")


def _draw_messages(src):
    for n, line in enumerate(src, 1):
        hits = list(_DRAW.finditer(line))
        for i, hit in enumerate(hits):
            end = hits[i + 1].start() if i + 1 < len(hits) else len(line)
            yield n, hit.start(), line[hit.start():end].split("SkylineVice ", 1)[0]


def single_event_lines(events, warm):
    """Leave every marker uncredited on lines with multiple candidate passes."""
    all_hits = {k: events.get(k, []) + [("prewarm_" + s, log, n) for s, log, n in warm.get(k, [])]
                for k in events.keys() | warm.keys()}
    counts = Counter((log, n) for hits in all_hits.values() for _, log, n in hits)
    return {k: [h for h in hits if counts[h[1:]] == 1] for k, hits in all_hits.items()}


def observations(logs, passes, stages, out=None):
    evidence = defaultdict(list)

    def record(key, kind):
        if out is not None:
            out.writerow([log.name, n, pos, kind, *(key or ("-", "-"))])
        if key is not None:
            evidence[key].append((kind, log.name, n))
    for log in logs:
        with log.open(encoding="utf-8", errors="replace") as src:
            for n, pos, line in _draw_messages(src):
                if "observed model mesh " in line and " recorded:" in line:
                    match = re.search(r"effect=(\S+) pass=(\d+) stage=StageId \{ family: 0, ordinal: (\d+)", line)
                    kind = "model_recorded"
                elif "mesh list recorded graph=" in line:
                    match = re.search(r'effect=Some\("([^"]+)"\).*?pass=Some\((\d+)\) stage=Some\(\(0, (\w+), (\w+)\)\)', line)
                    kind = "proxy_recorded"
                elif "observed meshlet material recorded:" in line:
                    match = re.search(r"material recorded: (\S+) CS(\d+) pass=(\d+)", line)
                    check(match, f"unparsed meshlet material {log}:{n}")
                    key = match[1], int(match[3])
                    check(key in passes and "5-" + match[2] in passes[key]["stages"].split(","),
                          f"unknown meshlet material {key} at {log}:{n}")
                    record(key, "meshlet_recorded")
                    continue
                elif "native model phase" in line and "refused:" in line:
                    match = re.search(r'model mesh effect=Some\("([^"]+)"\) pass=Some\((\d+)\)', line)
                    if match is None:
                        match = re.search(r"(\S+) pass (\d+):", line)
                    kind = "model_refused"
                    if not match:
                        record(None, kind)
                        continue  # no pass identity to compare
                else:
                    continue
                check(match, f"unparsed draw {log}:{n}")
                key = match[1], int(match[2])
                check(key in passes, f"unknown live pass {key} at {log}:{n}")
                if kind != "model_refused":
                    proxy = kind == "proxy_recorded"
                    stage = "0-" + str(int(match[3], 16 if proxy else 10))
                    check(stage in passes[key]["stages"].split(","), f"stale stage {key} at {log}:{n}")
                    if proxy:
                        check(int(match[4],16) == int(stages[stage]["code_hash"],16), f"stale proxy hash {key}")
                record(key, kind)
    return evidence


def check_launch_modes(member, data, stages, passes):
    """Independently verify the VGT mode so a broken adapter cannot erase mesh coverage."""
    base, _ = MEMBERS[member]
    modes = {}
    for key, row in stages.items():
        if not key.startswith("0-") or row["state"] != "ready":
            continue
        header = base + int(row["wrapper_start"]) + 16
        end = base + int(row["code_start"])
        check(header + 0x30 <= end, f"short header {member} {key}")
        specials = header + 0x28 + struct.unpack_from("<Q", data, header + 0x28)[0]
        check(specials + 16 <= end, f"special registers outside header {member} {key}")
        reg, value = struct.unpack_from("<II", data, specials + 8)
        check(reg == 0x2d5 and value in (0x82030, 0x02002000),
              f"review new VGT configuration {member} {key} {reg:#x}={value:#x}")
        modes[key] = "fast_launch" if value == 0x82030 else "other_ngg"
    for key, row in passes.items():
        ids = row["stages"].split(",")
        if row["kind"] == "unlowered":
            check(any(stages[s]["state"] != "ready" for s in ids if s != "-")
                  or any(s[0] in "234" for s in ids) or not any(s.startswith("0-") for s in ids),
                  f"unexpected unlowered pass {member} {key}")
            continue
        expected = "compute" if any(s.startswith("5-") for s in ids) else modes.get(ids[0])
        check(expected and row["kind"] == expected,
              f"adapter disagrees with raw launch mode {member} {key}: {row['kind']} vs {expected}")
    return Counter(modes.values())


def isa_hash(code):
    """Same FNV-1a as the runtime, computed independently from the mounted bytes."""
    value = 0xcbf29ce484222325
    for byte in code:
        value = ((value ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return f"{value:016x}"


def code_index(directory, member, data, stages):
    """Fingerprint the actual ISA even for wrappers skipped by the retail loader."""
    base, _ = MEMBERS[member]
    with (directory / "isa.tsv").open("w", encoding="utf-8") as out:
        print("stage\tarchive_code_start\tlength\tsha256", file=out)
        for key, row in stages.items():
            wrapper = base + int(row["wrapper_start"])
            header, size = struct.unpack_from("<II", data, wrapper + 8)
            start = wrapper + 16 + header
            if row["state"] != "retail_skip":
                check((start-base, size) == (int(row["code_start"]), int(row["code_len"])),
                      f"wrong ISA range for {member} {key}")
            code = data[start:start+size]
            if row["state"] != "retail_skip":
                check(isa_hash(code) == row["code_hash"], f"stale ISA hash {member} {key}")
            print(key, start, size, hashlib.sha256(code).hexdigest(), sep="\t", file=out)


def techniques(root, catalogs, tests, events):
    """Expose sibling effects and alternate shader pairs without relying on code patterns."""
    groups = defaultdict(list)
    for member, (_, passes) in catalogs.items():
        for key, p in passes.items():
            groups[member, p["technique"]].append((key, p))
    with (root / "techniques.tsv").open("w", encoding="utf-8") as out:
        print("member\ttechnique\teffects\tpasses\tstage_sets\tfast_launch\tprimary_lowered\tfragment_lowered"
              "\tmodel_planned\tproxy_ok\tobserved_passes\trefused_passes", file=out)
        for (member, name), items in sorted(groups.items()):
            base = member == "main"
            observed = [events[k] for k, _ in items if base and k in events]
            print(member, name, len({k[0] for k,_ in items}), len(items), len({p["stages"] for _,p in items}),
                  sum(p["kind"] == "fast_launch" for _,p in items),
                  sum(p["primary"] == "lowered" for _,p in items),
                  sum(p["fragment"] == "pixel lowered" for _,p in items),
                  sum(base and tests.get(k,{}).get("model") == "planned" for k,_ in items),
                  sum(base and tests.get(k,{}).get("proxy") == "ok" for k,_ in items),
                  len(observed), sum(any(h[0].endswith("refused") for h in hits) for hits in observed),
                  sep="\t", file=out)


def scarlett_audit(batch, directory):
    # Reuse the same mapping and qualification rules as the handout queue.
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from scarlett_arrival import arrivals
    gaps, counts = arrivals(batch, directory / "live.tsv", directory / "ps5-pipelines.tsv")
    with (batch / "archive/handout_gaps.tsv").open("w", encoding="utf-8") as out:
        print("first\tkeys\tstages\tpass_example\treasons", file=out)
        for gap in gaps:
            print(gap.first, gap.keys, gap.stage, gap.effect_pass,
                  " | ".join(reason for reason, _ in gap.reasons), sep="\t", file=out)
    for field in ("missing_census", "missing_inventory", "unmapped", "ambiguous", "offline_pass", "blocked"):
        counts.setdefault(field, 0)
    print("Scarlett handouts", counts)
    check(not counts["missing_inventory"] and not counts["missing_census"],
          f"missing mapped Scarlett coverage {counts}")
    return counts


def audit(batch, archive, logs, scarlett=None, require_shallow=False, require_boundary=False):
    root = batch / "archive"
    receipt = root / "verified.json"
    receipt.unlink(missing_ok=True)
    if require_boundary:
        boot_window.check_window(logs)
    (root / "handout_gaps.tsv").unlink(missing_ok=True)
    (root / "all_handouts.tsv").unlink(missing_ok=True)
    (root / "request_order.tsv").unlink(missing_ok=True)
    boundary = coverage_matrix.boundary(batch, rows)
    check(not require_boundary or boundary["status"] == "inventoried", "missing staged boundary census")
    check(not require_boundary or "decoded_patch_interiors" in (boundary.get("walk") or {}),
          "missing control-flow walk or patch interior scan")
    repo = Path(__file__).resolve().parents[2]
    graph = repo / "crates/sv-frame/src/frame_graph"
    companion_logs = companions(logs)
    inputs = companion_logs + [graph / "job_table.rs", graph / "jobs.rs"] + list(logs) + [batch / "model.tsv", batch / "proxy.tsv"]
    if boundary["status"] == "inventoried":
        inputs.append(batch.with_name(batch.name + "-stage") / "retail.exe")
        inputs.extend(batch / f for f in ("uncovered.tsv", "edges.tsv", "frontier.tsv", "addresses.tsv", "boundary.json"))
    if boundary.get("walk"):
        inputs.extend(repo / "docs/engine/renderer-boundary" / n for n in ("boundary.tsv", "boundary_edges.tsv"))
        inputs.append(batch / "walk.tsv")
        if "direct_closure" in boundary["walk"]:
            inputs.append(batch / "direct_closure.tsv.gz")
        elif require_boundary:
            raise ValueError("missing transitive direct control flow")
        if "possible_patch_interiors" in boundary["walk"]:
            inputs.append(batch / "patch_interiors.tsv")
    for member in ("init", "main"):
        inputs.extend(root / member / f for f in ("effects.count", "passes.tsv", "stages.tsv", "bindings.tsv"))
    if scarlett is not None:
        inputs.extend([scarlett / "live.tsv", scarlett / "ps5-pipelines.tsv"])
    def fingerprints():
        return {p: hashlib.sha256(p.read_bytes()).digest() for p in inputs}
    inputs.extend(sorted(p for p in Path(__file__).resolve().parent.glob("*.py")
                         if not p.name.startswith("test_")))
    if require_boundary:
        inputs.extend(mainview_sites.sources(repo))
        rust = native_failures.sources(repo)
        inputs.extend(p for p in rust if p not in inputs)
    before = fingerprints()
    data = archive.read_bytes()
    summary = {"sha256": hashlib.sha256(data).hexdigest(), "regions": partition_archive(data)}
    raw = read_archive(data)
    catalogs = {}
    for member in ("init", "main"):
        stages, passes, counts = verify_member(root / member, raw[member])
        code_index(root / member, member, data, stages)
        counts["vertex_modes"] = check_launch_modes(member, data, stages, passes)
        catalogs[member] = stages, passes
        summary[member] = counts
        print(member, counts)
    if (boundary.get("walk") or {}).get("direct_closure"):
        summary["closure_delta"] = closure_delta.write_delta(batch, boundary["walk"]["direct_closure"])
    summary["bindings"] = audit_bindings(root, catalogs, rows)
    summary["refusal_impact"] = refusal_impact.write_refusals(root, catalogs)
    print("Binding contracts", summary["bindings"])
    summary["operations"] = audit_operations(root, [*logs, *companion_logs])
    summary["image_gaps"] = audit_image_gaps(root, [*logs, *companion_logs], rows)
    summary["writer_gaps"] = audit_writers(root, [*logs, *companion_logs], catalogs, rows)
    print("Unresolved writers", summary["writer_gaps"])
    if logs:
        print("Latest operation markers", summary["operations"]["per_log"][logs[-1].name])
    summary["isa"] = inspect_isa(root, data, catalogs)
    summary["payload"] = payload_ledger.audit(root, catalogs, rows)
    summary["handouts"] = prioritize(root, catalogs, scarlett)
    print("ISA", summary["isa"])
    stages, passes = catalogs["main"]
    tests = routes(batch, stages, passes)
    summary["shader_integrity"] = shader_integrity.check_consumers(root, catalogs, rows, data, MEMBERS)
    summary["probe_failures"] = shader_integrity.write_failures(root, catalogs, tests)
    with (root / "draw_events.tsv").open("w", encoding="utf-8", newline="") as stream:
        out = csv.writer(stream, delimiter="\t", lineterminator="\n")
        out.writerow("log line offset kind effect pass".split())
        events = observations([*logs, *companion_logs], passes, stages, out)
    warm = read_shallow(logs, stages, passes, require_shallow)
    summary['require_shallow'] = require_shallow
    summary["evidence"] = write_evidence(root, catalogs, rows(root / "decode.tsv"),
                                         tests, events, warm, logs)
    summary["jobs"] = audit_jobs(repo, root, [*logs, *companion_logs])
    summary["writer_mentions"] = audit_writer_mentions(root, [*logs, *companion_logs])
    if boundary.get("walk"):
        summary["root_sources"] = root_sources.check_roots(batch, repo, rows)
    summary["patches"] = audit_patches(root, logs)
    summary["water"] = audit_water(root, logs)
    summary["producers"] = producer_contract.inventory(root, catalogs)
    streams = [*logs, *companion_logs]
    summary["ripples"] = producer_contract.check_markers(streams, ripple_contract.audit_ripples(root, streams))
    summary["recordings"] = audit_recordings(root, [*logs, *companion_logs])
    summary["runtime"] = audit_runtime(root, logs, single_event_lines(events, warm),
                                       companion_logs=companion_logs)
    print("Latest unjoined blocker candidates by priority", summary["runtime"]["last_blocker_candidates"])
    techniques(root, catalogs, tests, events)
    summary["observations"] = Counter(k for hits in events.values() for k, _, _ in hits)
    with (root / "draw_events.tsv").open(encoding="utf-8", newline="") as stream:
        accounted = Counter(r["kind"] for r in csv.DictReader(stream, delimiter="\t") if r["effect"] != "-")
    check(accounted == summary["observations"], "lost draw observations")
    mesh = [tests[key] for key, p in passes.items() if p["kind"] == "fast_launch"]
    summary["routes"] = {route: dict(tested=len(mesh),
        passed=sum(t.get(route) == success for t in mesh))
        for route,success in [("model","planned"), ("proxy","ok")]}
    summary["fast_launch"] = Counter(
        "both" if t["model"] == "planned" and t["proxy"] == "ok" else
        "model_only" if t["model"] == "planned" else
        "proxy_only" if t["proxy"] == "ok" else "neither" for t in mesh)
    if require_boundary:
        summary["window_logs"] = boot_window.check_window(logs)
    summary["scope"] = "archive accounting only"
    summary["untested"] = {route: sum(
        member != "main" or route not in tests.get(key, {})
        for member, (_, entries) in catalogs.items() for key in entries
    ) for route in ("model", "proxy")}
    def priority(key):
        hits = events.get(key, [])
        return (0 if any(h[0].endswith("refused") for h in hits) else 1 if hits else 2, key)
    with (root / "coverage.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None)
        writer.writerow(["member", "effect", "pass", "technique", "variation", "stages", "kind", "primary",
                         "fragment", "model", "proxy", "observations"])
        for member in ("main", "init"):
            passes = catalogs[member][1]
            for key in sorted(passes, key=priority):
                p = passes[key]
                t = tests.get(key, {})
                writer.writerow([member, *key, *(p[col] for col in ("technique","variation","stages","kind","primary","fragment")),
                    t.get("model","untested"), t.get("proxy","untested"),
                    ";".join(f"{kind}@{log}:{n}" for kind,log,n in events.get(key, [])) or "-"])
            events, tests = {}, {}
    if scarlett is not None:
        summary["scarlett_mesh_keys"] = scarlett_audit(batch, scarlett)
    summary["boundary"] = boundary
    summary["matrix"] = coverage_matrix.reconcile(root, catalogs, rows, logs, summary["handouts"])
    summary["families"] = coverage_matrix.technique_families(root, catalogs, rows, logs)
    summary["obligations"] = obligations.audit(root, catalogs, rows, [*logs, *companion_logs])
    print("Cross-check", summary["matrix"])
    reports = [batch / f"{route}.tsv" for route in ("model", "proxy")]
    reports.append(root / "payload_ledger.tsv")
    if require_boundary:
        summary["branches"] = mainview_branches.audit(root, repo)
        summary["native"] = native_failures.audit(root, repo, rust)
        reports.extend(root / name for name in ("mainview_branches.tsv", "native_sources.tsv", "native_failures.tsv"))
        summary["mainview"] = mainview_sites.audit(root, repo)
        reports.extend(root / name for name in ("mainview_sites.tsv", "mainview_transfers.tsv", "elf_transfers.tsv.gz"))
        summary["elf"] = elf_transfers.audit(batch, mainview_sites.sources(repo)[2],
                                             boundary["walk"]["direct_closure"], rows)
    if "root_sources" in summary:
        reports.append(root / "root_sources.tsv")
    if "closure_delta" in summary:
        reports.append(root / "closure_delta.tsv")
    reports.extend(root / f"{name}.tsv" for name in ("draw_events", "job_events", "writer_mentions", "descriptor_obligations", "compute_mentions", "image_gaps", "refusal_impact", "probe_failures", "technique_families", "binding_coverage", "writer_gaps", "operation_gaps", "priorities", "tessellation", "ui_draws", "shader_mentions", "isa_ranges", "pass_evidence", "stage_impact", "coverage", "jobs", "blockers", "runtime_gaps", "runtime_lines", "patch_receipts", "recording_order", "producer_contract", "ripple_contract", "water_receipts", "wet_packets", "decode", "isa_gaps", "stage_consumers", "techniques"))
    if boundary["status"] == "inventoried":
        reports.append(batch / "uncovered.tsv")
    for member in catalogs:
        reports.append(root / member / "effects.count")
        reports.extend(root / member / f"{name}.tsv" for name in ("bindings", "isa", "passes", "stages", "references"))
    if scarlett is not None:
        reports.extend([root / "handout_gaps.tsv", root / "all_handouts.tsv", root / "request_order.tsv"])
    summary["report_sha256"] = {p.relative_to(batch).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                                for p in reports}
    summary["manifest"] = coverage_receipt.build_manifest(batch, archive, logs, before, reports)
    check(summary["sha256"] == hashlib.sha256(archive.read_bytes()).hexdigest(),
          "archive changed during audit")
    check(before == fingerprints(), "boot or Scarlett input changed during audit")
    if require_boundary:
        check(rust == native_failures.sources(repo), "Rust source inventory changed")
        summary["open_questions"] = coverage_receipt.open_questions(summary)
        print("Open coverage questions (overlapping counts)", summary["open_questions"])
    coverage_receipt.require_contracts(summary)
    tmp = receipt.with_suffix(".tmp")
    tmp.write_text(json.dumps(coverage_receipt.seal_summary(summary), indent=2)+"\n", encoding="utf-8")
    tmp.replace(receipt)
    print("Archive accounting verified.", summary["routes"], summary["observations"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", type=Path)
    parser.add_argument("logs", nargs="*", type=Path)
    parser.add_argument("--archive", type=Path)
    parser.add_argument("--scarlett", type=Path, default=os.environ.get("SV_SCARLETT_CENSUS"))
    parser.add_argument("--require-shallow", action="store_true",
                        help="require complete per-variation prewarm receipts in the last log")
    parser.add_argument("--require-boundary", action="store_true", help="require a matching staged PE census")
    parser.add_argument("--boot-window", nargs=2, type=Path, metavar=("FIRST", "LAST"),
                        help="include all local world boots between these two logs by modification time")
    args = parser.parse_args()
    if args.boot_window:
        if args.logs:
            parser.error("choose either explicit logs or --boot-window")
        args.logs = boot_window.window(*args.boot_window)
    audit(args.batch, shader_argument(parser, args.archive), args.logs, args.scarlett, args.require_shallow, args.require_boundary)
