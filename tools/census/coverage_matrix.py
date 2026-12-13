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
    ranked, totals = [], Counter()
    for r in evidence:
        key = r["member"], r["effect"], r["pass"]
        group, p = passes[key]
        arrival, xbox, label = first.get(group, (None, "-", "-"))
        if "refused" in r["current_draw"] or "failed" in r["current_prewarm"]:
            priority = 0
        elif ui[key] or leads[key] or r["current_draw"] != "unknown" or r["current_prewarm"] != "unknown":
            priority = 1
        elif arrival:
            priority = 2
        else:
            priority = 3
        totals[str(priority)] += 1
        ranked.append((priority, arrival or float("inf"), key,
                       [priority, *key, p["technique"], p["variation"], group, len(groups[group]),
                        arrival or "-", xbox, label, leads[key], ui[key], r["gaps"], r["current_prewarm"],
                        r["current_draw"], r["submit"], r["completion"], r["consumer"], r["retirement"]]))
    with (root / "priorities.tsv").open("w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, delimiter="\t", lineterminator="\n")
        w.writerow(("priority member effect pass technique variation stage_set siblings_including_self "
                    "first_candidate key classification last_log_mentions last_ui_reports gaps last_prewarm last_draw "
                    "submit completion consumer retirement").split())
        w.writerows(item[-1] for item in sorted(ranked))
    return dict(passes=len(passes), references=refs.total(), stage_sets=len(groups),
                priority=totals, mentions=counts, ui_reports=ui_total, last_ui_passes=len(ui), execution_verified=False)
