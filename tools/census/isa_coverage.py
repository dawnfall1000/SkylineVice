"""Cross-check reachable ISA against every mounted stage and propagate gaps to consumers."""
import csv
import hashlib
import os
import re
from pathlib import Path
import subprocess
from collections import Counter, defaultdict


def check_sites(key, row, holes):
    sites = row.get("unclaimed_sites")
    if row["status"] != "unclaimed":
        expected = "" if row["status"] == "claimed" else "-"
        if sites != expected:
            raise ValueError(f"inconsistent ISA sites {key}")
        return
    by_op = defaultdict(list)
    end = count = size = 0
    for site in (sites or "").split(","):
        match = re.fullmatch(r"([^@,*: ]+)@(0x[0-9a-f]+):([1-9][0-9]*)", site)
        if not match:
            raise ValueError(f"invalid ISA site {key} {site}")
        op, pc, width = match.groups()
        pc, width = int(pc, 16), int(width)
        if (pc < end or pc % 4 or width % 4 or pc + width > int(row["code_span"])
                or any(pc < b and pc + width > a for a, b in holes)):
            raise ValueError(f"unreachable or overlapping ISA site {key} {site}")
        end = pc + width
        count += 1
        size += width
        by_op[op].append(pc)
    remaining = int(row["instructions"]) - count
    left = int(row["reachable_bytes"]) - size
    if remaining < 0 or left < remaining * 4 or (remaining == 0 and left):
        raise ValueError(f"inconsistent ISA site totals {key}")
    summary = ",".join(f"{op}*{len(pcs)}@{pcs[0]:#x}" for op, pcs in sorted(by_op.items()))
    if summary != row["detail"]:
        raise ValueError(f"ISA site summary mismatch {key}")


def reconcile(index, records):
    result = {}
    payloads = {}
    for row in records:
        key = row["member"], row["stage"]
        if None in row or None in row.values() or "unreached_ranges" not in row:
            raise ValueError(f"malformed ISA row {key}")
        if key in result or key not in index or index[key]["sha256"] != row["sha256"]:
            raise ValueError(f"duplicate, unknown or stale ISA result {key}")
        holes = []
        status = row["status"]
        if status in ("claimed", "unclaimed"):
            if not (0 < int(row["blocks"]) <= int(row["instructions"])
                    <= int(row["reachable_bytes"]) // 4
                    and int(row["reachable_bytes"]) <= int(row["code_span"]) <= int(index[key]["length"])):
                raise ValueError(f"invalid reachable span {key}")
            span = int(row["code_span"])
            cursor = missing = 0
            gap = row["unreached_ranges"]
            if gap:
                for interval in gap.split(","):
                    start, end = map(int, interval.split(":"))
                    if not cursor <= start < end <= span or start % 4 or end % 4:
                        raise ValueError(f"invalid ISA gap {key} {interval}")
                    holes.append((start, end))
                    missing += end - start
                    cursor = end
            if missing + int(row["reachable_bytes"]) != span:
                raise ValueError(f"ISA intervals disagree with reachable bytes {key}")
        elif status not in ("decode_error", "cfg_error"):
            raise ValueError(f"unknown ISA status {key}")
        elif row["unreached_ranges"] != "-":
            raise ValueError(f"failed ISA scan reports intervals {key}")
        check_sites(key, row, holes)
        evidence = {k: v for k, v in row.items() if k not in ("member", "stage")}
        if payloads.setdefault(row["sha256"], evidence) != evidence:
            raise ValueError(f"inconsistent ISA results for identical bytes {key}")
        if (status != "claimed") != bool(row["detail"]):
            raise ValueError(f"inconsistent ISA detail {key}")
        result[key] = row
    if index.keys() != result.keys():
        raise ValueError(f"missing ISA results {len(index.keys()-result.keys())}")
    return result


def write_isa_ranges(root, index, results):
    """Partition each mounted payload once, independently of opcode support.

    See decode.tsv for exact stage-relative gaps in the decoded span.
    The contents of the tail are unknown.
    """
    if index.keys() != results.keys():
        raise ValueError("ISA range stage sets disagree")
    columns = ("payload_bytes", "reachable_bytes", "unreached_span_bytes",
               "tail_bytes", "unresolved_bytes")
    totals = dict.fromkeys(columns, 0)
    with (root / "isa_ranges.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["member", "stage", "sha256", "status", *columns])
        for key, entry in index.items():
            row = results[key]
            if (row["member"], row["stage"]) != key or row["sha256"] != entry["sha256"]:
                raise ValueError(f"stale ISA range {key}")
            # The packed archive start can be unaligned. Dword alignment
            # applies to the lengths measured from the program's own start.
            size = int(entry["length"])
            status = row["status"]
            if size <= 0 or size % 4:
                raise ValueError(f"invalid ISA payload length {key}")
            if status in ("claimed", "unclaimed"):
                span = int(row["code_span"])
                reachable = int(row["reachable_bytes"])
                if not 0 < reachable <= span <= size or span % 4 or reachable % 4:
                    raise ValueError(f"invalid ISA byte span {key}")
                parts = (size, reachable, span - reachable, size - span, 0)
            elif status in ("cfg_error", "decode_error"):
                if any(row[k] != "-" for k in ("reachable_bytes", "instructions", "blocks")):
                    raise ValueError(f"failed ISA scan reports reachable code {key}")
                if status == "cfg_error":
                    span = int(row["code_span"])
                    if not 0 <= span <= size or span % 4:
                        raise ValueError(f"invalid failed ISA span {key}")
                elif row["code_span"] != "-":
                    raise ValueError(f"failed decode reports a span {key}")
                parts = (size, 0, 0, 0, size)
            else:
                raise ValueError(f"unknown ISA status {key}")
            writer.writerow([*key, entry["sha256"], status, *parts])
            for name, count in zip(columns, parts, strict=True):
                totals[name] += count
    if totals["payload_bytes"] != sum(totals[name] for name in columns[1:]):
        raise ValueError("incomplete ISA byte partition")
    return totals


def inspect_isa(root, data, catalogs):
    repo = Path(__file__).resolve().parents[2]
    target = Path(os.environ.get("CARGO_TARGET_DIR", repo / "target/wk-r57")).resolve()
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "sv-shader",
                    "--bin", "archive_isa"], cwd=repo, env=env, check=True)
    exe = target / "release" / ("archive_isa.exe" if os.name == "nt" else "archive_isa")
    report = root / "decode.tsv"
    with report.open("wb") as out:
        subprocess.run([exe, root], input=data, stdout=out, check=True)
    index = {}
    for member, (stages, _) in catalogs.items():
        with (root / member / "isa.tsv").open(encoding="utf-8") as src:
            for row in csv.DictReader(src, delimiter="\t"):
                key = member, row["stage"]
                if key in index or key[1] not in stages:
                    raise ValueError(f"unexpected ISA index {key}")
                index[key] = row
        if sum(k[0] == member for k in index) != len(stages):
            raise ValueError(f"incomplete ISA index {member}")
    with report.open(encoding="utf-8") as src:
        results = reconcile(index, csv.DictReader(src, delimiter="\t", quoting=csv.QUOTE_NONE))
    totals = Counter(r["status"] for r in results.values())
    impacted = Counter()
    with (root / "stage_consumers.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["member","effect","pass","technique","variation","stage","sha256",
                         "loader","decode","detail"])
        for member, (stages, passes) in catalogs.items():
            for (name, ordinal), p in passes.items():
                gaps = set()
                for stage in p["stages"].split(","):
                    if stage == "-":
                        continue
                    row = results[member, stage]
                    state = stages[stage]["state"]
                    if state != "ready":
                        gaps.add(state)
                    if row["status"] != "claimed":
                        gaps.add(row["status"])
                    writer.writerow([member,name,ordinal,p["technique"],p["variation"],stage,
                                     row["sha256"],state,row["status"],row["detail"]])
                impacted.update(gaps)
                if gaps:
                    impacted["any"] += 1
    return dict(statuses=totals, affected_passes=impacted,
                byte_accounting=write_isa_ranges(root, index, results),
                distinct_payloads=len({r["sha256"] for r in results.values()}),
                reachable_instructions=sum(int(r["instructions"]) for r in results.values()
                                           if r["status"] in ("claimed","unclaimed")),
                unclaimed_instructions=sum(r["unclaimed_sites"].count("@") for r in results.values()),
                scanner_sha256=hashlib.sha256(exe.read_bytes()).hexdigest())


def handouts(directory, product, targets):
    """Preserve every key, repeated request and ambiguous stage set without picking a pass."""
    keys, first, counts = {}, {}, Counter()
    inventory = directory / "ps5-pipelines.tsv"
    live = directory / "live.tsv"
    with inventory.open(encoding="utf-8") as src:
        for r in csv.DictReader(src, delimiter="\t", quoting=csv.QUOTE_NONE):
            key = r["key"]
            if not key or key in keys:
                raise ValueError(f"duplicate or empty inventory key {key}")
            keys[key] = r
    with live.open(encoding="utf-8") as src, product.with_name("request_order.tsv").open(
            "w", encoding="utf-8", newline="") as trace:
        writer = csv.writer(trace, delimiter="\t", lineterminator="\n")
        writer.writerow(["arrival","key","occurrence","classification","stage_sets"])
        for n, line in enumerate(src, 1):
            key, _, stages, _ = line.split("\t", 3)
            if key not in keys or keys[key]["stages"] != stages:
                raise ValueError(f"unknown or mismatched handout {n} {key}")
            first.setdefault(key, n)
            counts[key] += 1
            writer.writerow([n,key,counts[key],keys[key]["classification"],keys[key]["ps5_stage_sets"]])
    arrivals, states = {}, Counter()
    with product.open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["key","first","requests","classification","stage_sets","pass_candidates"])
        for key in sorted(keys, key=lambda k: first.get(k, float("inf"))):
            row = keys[key]
            label = row["classification"]
            options = row["ps5_stage_sets"].split("|") if row["ps5_stage_sets"] else []
            possible = sum(len(targets.get(t, ())) for t in options)
            if (not all(t in targets for t in options) or len(set(options)) != len(options)
                    or not (label in ("single_pass","shared_stages") and len(options) == 1
                            or label == "ambiguous_stages" and len(options) > 1
                            or label in ("embedded_clear","structure_builder") and not options)):
                raise ValueError(f"invalid stage mapping {key}: {label} {options}")
            if len(options) == 1 and key in first:
                arrivals.setdefault(options[0], first[key])
            states[label] += 1
            writer.writerow([key,first.get(key,"-"),counts[key],label,row["ps5_stage_sets"],possible])
    return arrivals, dict(keys=len(keys), observed=len(first), requests=counts.total(),
                          classifications=states, inputs={f.name: hashlib.sha256(f.read_bytes()).hexdigest()
                                                         for f in (inventory, live)})


def reasons(row):
    if row["status"] == "claimed":
        return []
    if row["status"] == "unclaimed":
        return [s.split("*")[0] for s in row["detail"].split(",")]
    op = re.search(r"(\w+ opcode 0x[\da-f]+)", row["detail"])
    return [op[1] if op else re.sub(r"0x[0-9a-f]+", "#", row["detail"])]


def prioritize(root, catalogs, scarlett):
    targets = defaultdict(list)
    for member, (_, passes) in catalogs.items():
        prefix = {"main":"base:", "init":"init:"}[member]
        for key, p in passes.items():
            targets[prefix+p["stages"]].append((member,*key))
    arrivals, summary = {}, {}
    if scarlett is not None:
        arrivals, summary = handouts(scarlett, root / "all_handouts.tsv", targets)
    by_stage = defaultdict(set)
    for target, consumers in targets.items():
        for stage in target.split(":")[1].split(","):
            by_stage[consumers[0][0], stage].add(target)
    families = defaultdict(set)
    with (root / "decode.tsv").open(encoding="utf-8") as src:
        for row in csv.DictReader(src, delimiter="\t", quoting=csv.QUOTE_NONE):
            for reason in reasons(row):
                families[row["status"], reason].add((row["member"],row["stage"]))
    lines = []
    for (status, reason), stages in families.items():
        sets = {t for s in stages for t in by_stage[s]}
        first = min((arrivals[t] for t in sets if t in arrivals), default=None)
        lines.append([first or "-", status, reason, len(stages), len(sets),
                      sum(len(targets[t]) for t in sets), sum(t in arrivals for t in sets)])
    with (root / "isa_gaps.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["first","status","cause","stages","sets","passes","seen_sets"])
        writer.writerows(sorted(lines, key=lambda r: (r[0] == "-", r[0], -r[5], r[2])))
    return summary
