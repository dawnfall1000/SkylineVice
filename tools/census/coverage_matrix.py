"""Reconcile independent scan outputs and prioritize every mounted pass."""
import csv
import hashlib
import json
import re
from collections import Counter, defaultdict


def exact(expected, records, fields, label):
    """Compare identities, including multiplicity. Equal row counts are insufficient."""
    remaining = Counter(expected)
    for row in records:
        key = tuple(row[f] for f in fields.split())
        if remaining[key] <= 0:
            raise ValueError(f"{label}: duplicate, changed or unexpected {key}")
        remaining[key] -= 1
    if remaining.total():
        raise ValueError(f"{label}: missing {remaining.total()} including {next(k for k in remaining if remaining[k])}")


def boundary(batch, rows):
    receipt = batch / "boundary.json"
    if not receipt.exists():
        return {"status": "unscanned"}
    data = json.loads(receipt.read_bytes())
    tables = ["edges.tsv", "addresses.tsv", "frontier.tsv"]
    if "walk" in data:
        tables.append("walk.tsv")
        if "direct_closure" in data["walk"]:
            tables.append("direct_closure.tsv.gz")
        if "possible_patch_interiors" in data["walk"]:
            tables.append("patch_interiors.tsv")
    for name in tables:
        if hashlib.sha256((batch / name).read_bytes()).hexdigest() != data["report_sha256"][name]:
            raise ValueError(f"boundary report changed: {name}")
    if "walk" in data:
        seen, counts = defaultdict(set), defaultdict(Counter)
        for row in rows(batch / "walk.tsv"):
            seen[row["image"]].add(row["root"])
            counts[row["image"]][row["kind"]] += 1
        walk = data["walk"]
        if (seen.keys() != {"stock", "staged"} or seen["stock"] != seen["staged"]
                or len(seen["stock"]) != walk["roots"] or counts != walk["images"]):
            raise ValueError("stock and staged walk inventories disagree")
    stage = batch.with_name(batch.name + "-stage") / "retail.exe"
    if hashlib.sha256(stage.read_bytes()).hexdigest() != data["staged_sha256"]:
        raise ValueError("boundary census does not match staged PE")
    edges = list(rows(batch / "edges.tsv"))
    if Counter(r["status"] for r in edges) != data["statuses"]:
        raise ValueError("boundary status counts disagree")
    exact(((r["caller"], r["site"], r["target"], r["kind"]) for r in edges if r["status"] == "UNCOVERED"),
          rows(batch / "uncovered.tsv"), "caller call_site callee kind", "uncovered sites")
    return {"status": "inventoried", "walk": data.get("walk"), "receipt_sha256": hashlib.sha256(receipt.read_bytes()).hexdigest(),
            "staged_sha256": data["staged_sha256"], "uncovered": data["statuses"].get("UNCOVERED", 0),
            "direct_candidates": data["additional_candidates"],
            "address_candidates": sum(data["address_candidates"].values())}


def arrivals(root, rows, summary, groups):
    first = {}
    if not summary:
        return first
    metadata = {}
    for r in rows(root / "all_handouts.tsv"):
        key = r["key"]
        options = r["stage_sets"].split("|") if r["stage_sets"] else []
        if key in metadata or any(t not in groups for t in options):
            raise ValueError(f"invalid handout {key}")
        count = sum(len(groups[t]) for t in options)
        if count != int(r["pass_candidates"]):
            raise ValueError(f"wrong candidate count {key}")
        metadata[key] = r
    seen = Counter()
    for n, r in enumerate(rows(root / "request_order.tsv"), 1):
        key = r["key"]
        info = metadata[key]
        seen[key] += 1
        if (int(r["arrival"]) != n or int(r["occurrence"]) != seen[key]
                or any(info[f] != r[f] for f in ("classification", "stage_sets"))):
            raise ValueError(f"wrong request {n} for {key}")
        if seen[key] == 1:
            if info["first"] != str(n):
                raise ValueError(f"wrong first arrival {key}")
            for t in filter(None, r["stage_sets"].split("|")):
                first.setdefault(t, (n, key, r["classification"]))
    if (len(metadata), len(seen), seen.total()) != (summary["keys"], summary["observed"], summary["requests"]):
        raise ValueError("incomplete handout trace")
    for key, info in metadata.items():
        if int(info["requests"]) != seen[key] or (not seen[key] and info["first"] != "-"):
            raise ValueError(f"wrong request total {key}")
    return first


# These are leads only. A log ordinal need not identify a unique member or pass.
TOKEN = re.compile(r"\b(CS|MS|VS|PS)(\d+)(?:\.\.(\d+))?\b")
FAMILY = {"CS": 5, "MS": 0, "VS": 0, "PS": 1}


UI = re.compile(r"sf-hal draw #(\d+): (\S+) technique (\d+)\.(\d+) "
                r"\(key \w+, row \d+, pass (\d+), VS (0-\d+) / PS (1-\d+)\)")


def ui_draws(root, logs, passes):
    """Match the init member explicitly. UI draw diagnostics are sampled."""
    current = Counter()
    total = 0
    with (root / "ui_draws.tsv").open("w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, delimiter="\t", lineterminator="\n")
        w.writerow("log line draw member effect pass technique_id variation stages".split())
        for log in logs:
            with log.open(encoding="utf-8", errors="replace") as src:
                for n, line in enumerate(src, 1):
                    if "sf-hal draw #" not in line:
                        continue
                    matches = list(UI.finditer(line))
                    if len(matches) != line.count("sf-hal draw #"):
                        raise ValueError(f"unparsed UI draw {log}:{n}")
                    for match in matches:
                        draw, effect, technique, variation, ordinal, vs, ps = match.groups()
                        key = "init", effect, ordinal
                        p = passes.get(key, (None, {}))[1]
                        identity = (technique, variation, f"{vs},{ps}")
                        if identity != tuple(p.get(k) for k in ("technique_id", "variation", "stages")):
                            raise ValueError(f"wrong UI pass or stages {log}:{n} {key}")
                        w.writerow([log.name, n, draw, *key, *identity])
                        total += 1
                        if log == logs[-1]:
                            current[key] += 1
    return total, current


def mentions(root, logs, consumers):
    counts, leads = Counter(), Counter()
    with (root / "shader_mentions.tsv").open("w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, delimiter="\t", lineterminator="\n")
        w.writerow("log line char token stage candidate_passes status".split())
        for log in logs:
            with log.open(encoding="utf-8", errors="replace") as src:
                for n, line in enumerate(src, 1):
                    for match in TOKEN.finditer(line):
                        start = int(match[2])
                        end = int(match[3] or match[2])
                        if not start <= end <= start + 65535:
                            raise ValueError(f"invalid shader range {log}:{n}")
                        for ordinal in range(start, end + 1):
                            stage = f"{FAMILY[match[1]]}-{ordinal}"
                            keys = consumers.get(stage, set())
                            state = "unmapped" if not keys else "unique_lead" if len(keys) == 1 else "ambiguous"
                            counts[state] += 1
                            if log == logs[-1]:
                                leads.update(keys)
                            w.writerow([log.name, n, match.start(), match[0], stage, len(keys), state])
    return counts, leads


def tessellation(root, logs, passes):
    """Match both directions by engine identity. Ordinal adjacency is not evidence."""
    sides = {"meshlets": defaultdict(list), "setup": defaultdict(list)}
    for key, (_, p) in passes.items():
        member, effect, _ = key
        for suffix, groups in sides.items():
            name = p["technique"].casefold()
            if name.endswith("tessellated" + suffix):
                groups[member, effect, name[:-len(suffix)], p["variation"]].append(key)
    draws, setups = sides.values()
    flush = ("main", "meshlet_tessellation", "1")
    if draws or setups:
        p = passes.get(flush, (None, {}))[1]
        if (p.get("technique"), p.get("variation"), p.get("stages")) != ("BuildTessellationGroups", "1", "5-674"):
            raise ValueError("unverified CS674 flush identity")
    observed = defaultdict(list)
    stops, bins = [], []
    material = re.compile(r"observed meshlet material recorded: (\S+) CS(\d+) pass=(\d+) bin=(\d+)\b")
    flushed = re.compile(r"observed meshlet flush recorded: CS674 first bin=(\d+) bins=(\d+) groups=(\d+)\b")
    if logs:
        with logs[-1].open(encoding="utf-8", errors="replace") as src:
            for n, line in enumerate(src, 1):
                for match in material.finditer(line):
                    key = "main", match[1], match[3]
                    if passes.get(key, (None, {}))[1].get("stages") != "5-" + match[2]:
                        raise ValueError(f"wrong setup stage at line {n}")
                    observed[key].append((n, int(match[4])))
                for match in flushed.finditer(line):
                    start, count, groups = map(int, match.groups())
                    if count == 0 or groups == 0 or start + count > 4096:
                        raise ValueError(f"invalid flush at line {n}")
                    bins.append((n, start, start + count))
                if "native model phase" in line and "model mesh tier 12 needs the indirect producer" in line:
                    stops.append(n)
    counts, leads = Counter(), set()
    with (root / "tessellation.tsv").open("w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, delimiter="\t", lineterminator="\n")
        w.writerow(("member effect family variation mesh_passes setup_passes status "
                    "setup_line_bin flush_line_first_end tier12_stop_lines same_log_candidate "
                    "generation_match command_abi indirect_consumption").split())
        for family in sorted(draws.keys() | setups.keys()):
            d, s = draws[family], setups[family]
            state = "paired"
            if not d or not s:
                state = "missing_draw" if not d else "missing_setup"
            elif len(d) != 1 or len(s) != 1:
                state = "ambiguous"
            elif passes[d[0]][1]["kind"] != "fast_launch" or passes[s[0]][1]["kind"] != "compute":
                state = "unexpected_route"
            samples = [sample for k in s for sample in observed[k]]
            matches = [(n, a, b) for n, a, b in bins if any(i < n and a <= v < b for i, v in samples)]
            candidate = bool(matches and stops and matches[0][0] < stops[-1])
            if candidate:
                leads.update(d + s + [flush])
            counts[state] += 1
            counts["draws"] += len(d)
            counts["setups"] += len(s)
            counts["candidates"] += int(candidate)
            w.writerow([*family, ",".join(k[2] for k in d), ",".join(k[2] for k in s), state,
                        ",".join(f"{n}:{v}" for n, v in samples), ",".join(f"{n}:{a}:{b}" for n, a, b in matches),
                        ",".join(map(str, stops)), int(candidate), "unknown", "unknown", "unknown"])
    counts["tier12_stops"] = len(stops)
    return counts, leads


def producer_leads(logs, families):
    """Rank the family even if selection stopped before a pass was available."""
    hits = defaultdict(set)
    if not logs:
        return hits
    by_name = defaultdict(list)
    for family in families:
        if len(family[4]) >= 6:
            by_name[family[4]].append(family)
    water = re.compile(r"water scene needs native draw at 065143DD slot88=0x9062d9fd0 .*?technique=(\d+)\b")
    token = re.compile(r"[A-Za-z_][A-Za-z_0-9]{5,}")
    with logs[-1].open(encoding="utf-8", errors="replace") as stream:
        for n, line in enumerate(stream, 1):
            for name in set(token.findall(line)):
                for family in by_name.get(name, ()):
                    hits[family].add(n)
            for match in water.finditer(line):
                family = ("main", "850", "water_micro_geom_renderer", match[1], "WMG_RasterizeHW")
                if family not in families:
                    raise ValueError(f"unmatched water draw selector at {logs[-1]}:{n}")
                hits[family].add(n)
    return hits


def technique_families(root, catalogs, rows, logs=()):
    """Expand each lead to its complete technique, preserving sibling-specific gaps."""
    families = defaultdict(list)
    pending = {(m, effect, str(n)): p for m, (_, entries) in catalogs.items()
               for (effect, n), p in entries.items()}
    for row in rows(root / "priorities.tsv"):
        key = row["member"], row["effect"], row["pass"]
        p = pending.pop(key, None)
        prefix = "init:" if key[0] == "init" else "base:"
        if (p is None or row["stage_set"] != prefix + p["stages"]
                or row["variation"] != p["variation"] or row["technique"] != p["technique"]):
            raise ValueError(f"duplicate or mismatched ranked pass {key}")
        family = key[0], p["effect_id"], key[1], p["technique_id"], p["technique"]
        families[family].append(row)
    if pending:
        raise ValueError(f"missing ranked pass {min(pending)}")
    hits = producer_leads(logs, families)
    output, counts = [], Counter()
    for family, siblings in families.items():
        siblings.sort(key=lambda r: (int(r["variation"]), int(r["pass"])))
        rank = min(int(r["priority"]) for r in siblings)
        first = min((int(r["first_candidate"]) for r in siblings if r["first_candidate"] != "-"), default=None)
        gaps = defaultdict(list)
        for r in siblings:
            for reason in r["gaps"].split(","):
                if reason != "-":
                    gaps[reason].append(r["pass"])
            for field in ("submit", "completion", "consumer", "retirement"):
                if r[field] == "unknown":
                    gaps[field + "_unknown"].append(r["pass"])
        counts.update(gaps.keys())
        family_rank = min(rank, 1) if hits.get(family) else rank
        output.append((family_rank, first or float("inf"), family,
                       [family_rank, first or "-", *family, len(siblings),
                        ",".join(map(str, sorted(hits.get(family, ())))) or "-",
                        ",".join(r["pass"] for r in siblings),
                        ",".join(r["variation"] for r in siblings),
                        ",".join(r["pass"] for r in siblings if int(r["priority"]) == rank),
                        ";".join(k + "=" + ",".join(v) for k, v in sorted(gaps.items())) or "-"]))
    with (root / "technique_families.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("priority first_candidate member effect_id effect technique_id technique count last_log_lines passes variations lead_passes affected_passes".split())
        writer.writerows(r[-1] for r in sorted(output))
    return dict(families=len(families), passes=sum(map(len, families.values())), affected_families=counts)


def reconcile(root, catalogs, rows, logs, handouts):
    passes, groups, consumers = {}, defaultdict(list), defaultdict(set)
    refs = Counter()
    for member, (stages, entries) in catalogs.items():
        for (effect, ordinal), p in entries.items():
            key = member, effect, str(ordinal)
            group = ("base:" if member == "main" else "init:") + p["stages"]
            groups[group].append(key)
            passes[key] = (group, p)
            for s in p["stages"].split(","):
                if s != "-":
                    refs[(*key, s)] += 1
                    consumers[s].add(key)
        expected = Counter()
        for (m, _, _, s), count in refs.items():
            if m == member:
                expected[s] += count
        exact(((s, str(expected[s])) for s in stages), rows(root / member / "references.tsv"),
              "stage pass_count", member)
    exact(refs, rows(root / "stage_consumers.tsv"), "member effect pass stage", "consumer edges")
    identities = [(*key, p["stages"], p["variation"]) for key, (_, p) in passes.items()]
    evidence = list(rows(root / "pass_evidence.tsv"))
    for name, records in (("coverage", rows(root / "coverage.tsv")), ("evidence", evidence)):
        exact(identities, records, "member effect pass stages variation", name)
    first = arrivals(root, rows, handouts, groups)
    counts, leads = mentions(root, logs, consumers)
    ui_total, ui = ui_draws(root, logs, passes)
    dependencies, candidates = tessellation(root, logs, passes)
    ranked, totals = [], Counter()
    for r in evidence:
        key = r["member"], r["effect"], r["pass"]
        group, p = passes[key]
        arrival, xbox, label = first.get(group, (None, "-", "-"))
        if "refused" in r["current_draw"] or "failed" in r["current_prewarm"]:
            priority = 0
        elif key in candidates or ui[key] or leads[key] or r["current_draw"] != "unknown" or r["current_prewarm"] != "unknown":
            priority = 1
        elif arrival:
            priority = 2
        else:
            priority = 3
        totals[str(priority)] += 1
        ranked.append((priority, arrival or float("inf"), key,
                       [priority, *key, p["technique"], p["variation"], group, len(groups[group]),
                        arrival or "-", xbox, label, int(key in candidates), leads[key], ui[key], r["gaps"], r["current_prewarm"],
                        r["current_draw"], r["submit"], r["completion"], r["consumer"], r["retirement"]]))
    with (root / "priorities.tsv").open("w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, delimiter="\t", lineterminator="\n")
        w.writerow(("priority member effect pass technique variation stage_set siblings_including_self "
                    "first_candidate key classification tier12_candidate last_log_mentions last_ui_reports gaps last_prewarm last_draw "
                    "submit completion consumer retirement").split())
        w.writerows(item[-1] for item in sorted(ranked))
    return dict(passes=len(passes), references=refs.total(), stage_sets=len(groups),
                priority=totals, tessellation=dependencies, mentions=counts, ui_reports=ui_total, last_ui_passes=len(ui), execution_verified=False)
