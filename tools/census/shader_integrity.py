"""Cross-check every selector against its exact mounted payload and rank probe failures."""
import csv
import hashlib
from collections import Counter, defaultdict


def check_consumers(root, catalogs, rows, data, members):
    programs = {}
    for member, (stages, _) in catalogs.items():
        base, length = members[member]
        for r in rows(root / member / "isa.tsv"):
            key = member, r["stage"]
            start, size = int(r["archive_code_start"]), int(r["length"])
            stage = stages[r["stage"]]
            wrapper = base + int(stage["wrapper_start"])
            if (key in programs or size <= 0 or
                    not base <= wrapper < start < start + size <= wrapper + int(stage["wrapper_len"]) <= base + length
                    or start + size > len(data)
                    or hashlib.sha256(memoryview(data)[start:start+size]).hexdigest() != r["sha256"]):
                raise ValueError(f"invalid mounted payload {key}")
            programs[key] = r["sha256"]
    expected = {(m, s) for m, (stages, _) in catalogs.items() for s in stages}
    if programs.keys() != expected:
        raise ValueError("missing mounted payload")
    decoded = {}
    for r in rows(root / "decode.tsv"):
        key = r["member"], r["stage"]
        if key in decoded or programs.get(key) != r["sha256"]:
            raise ValueError(f"stale decode {key}")
        decoded[key] = r["status"], r["detail"]
    if decoded.keys() != expected:
        raise ValueError("missing decode")
    edges = Counter()
    for m, (stages, passes) in catalogs.items():
        for (effect, ordinal), p in passes.items():
            for s in p["stages"].split(","):
                if s != "-":
                    edges[m, effect, str(ordinal), p["technique"], p["variation"], s,
                          programs[m, s], stages[s]["state"], *decoded[m, s]] += 1
    count = edges.total()
    for r in rows(root / "stage_consumers.tsv"):
        identity = tuple(r[k] for k in "member effect pass technique variation stage sha256 loader decode detail".split())
        if edges[identity] <= 0:
            raise ValueError(f"unexpected shader consumer {identity}")
        edges[identity] -= 1
    if edges.total():
        raise ValueError(f"missing {edges.total()} shader consumers")
    return dict(stages=len(programs), unique_payloads=len(set(programs.values())), references=count)


def write_failures(root, catalogs, tests):
    groups = defaultdict(list)
    affected = set()
    counts = Counter()
    for member, (_, passes) in catalogs.items():
        for key, p in passes.items():
            probes = [("primary", p["primary"], "lowered")]
            if p["fragment"] != "-":
                probes.append(("fragment", p["fragment"], "pixel lowered"))
            if member == "main" and p["kind"] == "fast_launch":
                probes.extend((route, tests[key][route], success)
                              for route, success in (("model", "planned"), ("proxy", "ok")))
            for route, result, success in probes:
                if result != success:
                    affected.add((member, *key))
                    counts[route] += 1
                    groups[route, result].append((member, p))
    with (root / "probe_failures.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None)
        writer.writerow("route passes techniques stage_sets member effect pass variation stages detail".split())
        for (route, detail), entries in sorted(groups.items(), key=lambda item: (-len(item[1]), item[0])):
            member, p = entries[0]
            families = {(m, q["effect_id"], q["technique_id"]) for m, q in entries}
            sets = {(m, q["stages"]) for m, q in entries}
            writer.writerow([route, len(entries), len(families), len(sets), member,
                             p["effect"], p["pass"], p["variation"], p["stages"], detail])
    return dict(diagnostics=len(groups), passes=len(affected), by_route=dict(counts))
