"""Independent per-pass obligations. Never merge lifecycle events between boots."""
import csv
from collections import Counter, defaultdict


def binding_gaps(root, catalogs):
    """Require one reflection summary for every exact mounted selection."""
    expected = {(member, p["effect_id"], effect, str(ordinal), p["technique_id"],
                 p["variation"], p["stages"])
                for member, (_, passes) in catalogs.items()
                for (effect, ordinal), p in passes.items()}
    fields = "member effect_id effect pass technique_id variation stages".split()
    result = {}
    with (root / "binding_coverage.tsv").open(encoding="utf-8", newline="") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            identity = tuple(row[k] for k in fields)
            if identity not in expected:
                raise ValueError(f"duplicate or unexpected binding selection {identity}")
            expected.remove(identity)
            refs = 0 if row["stages"] == "-" else len(row["stages"].split(","))
            bound, empty, refused = (int(row[k]) for k in ("bound_refs", "empty_refs", "refused_refs"))
            incomplete = not refs or refused > 0
            if (min(bound, empty, refused) < 0 or bound + empty + refused != refs
                    or row["reflection"] != ("incomplete" if incomplete else "reflected")
                    or row["native_ownership"] != ("unknown" if bound or incomplete else "no_descriptors")):
                raise ValueError(f"inconsistent binding summary {identity}")
            gaps = set()
            if refused:
                gaps.add("reflection_refused")
            if row["native_ownership"] == "unknown":
                gaps.add("native_ownership_unknown")
            result[row["member"], row["effect"], int(row["pass"])] = gaps
    if expected:
        raise ValueError(f"missing binding selection {min(expected)}")
    return result


def write_evidence(root, catalogs, decode, tests, events, prewarm, logs):
    last = logs[-1].name if logs else None
    status = {}
    for row in decode:
        key = row["member"], row["stage"]
        if key in status:
            raise ValueError(f"duplicate decoder result {key}")
        status[key] = row["status"]
    if status.keys() != {(m, s) for m, (stages, _) in catalogs.items() for s in stages}:
        raise ValueError("decoder/catalog stage sets disagree")
    bindings = binding_gaps(root, catalogs)
    counts = Counter()
    affected = defaultdict(set)
    with (root / "pass_evidence.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("member effect pass technique_id variation stages gaps prewarm current_prewarm current_draw submit completion consumer retirement".split())
        for member, (stages, passes) in catalogs.items():
            for key, p in passes.items():
                gaps = bindings[member, *key]
                ids = p["stages"].split(",")
                if ids == ["-"]:
                    gaps.add("no_stages")
                    ids = []
                for stage in ids:
                    for state in (stages[stage]["state"], status[member, stage]):
                        if state not in ("ready", "claimed"):
                            gaps.add(state)
                            affected[member, stage, state].add(key)
                if p["kind"] in ("unlowered", "adapter_error"):
                    gaps.add("adapter")
                if p["primary"] != "lowered":
                    gaps.add("generic_primary")
                if p["fragment"] not in ("-", "pixel lowered"):
                    gaps.add("generic_fragment")
                if p["kind"] == "fast_launch":
                    probes = tests.get(key, {}) if member == "main" else {}
                    for route, success in (("model", "planned"), ("proxy", "ok")):
                        if probes.get(route) != success:
                            gaps.add(route + ("_failed" if route in probes else "_untested"))
                warm = prewarm.get(key, []) if member == "main" else []
                hits = events.get(key, []) if member == "main" else []
                def current(records):
                    return ",".join(sorted({k for k, log, _ in records if log == last})) or "unknown"
                built, draw = current(warm), current(hits)
                counts["passes"] += 1
                counts.update(gaps)
                counts["prewarm_" + built] += 1
                counts["draw_" + draw] += 1
                writer.writerow([member, *key, p["technique_id"], p["variation"], p["stages"],
                                 ",".join(sorted(gaps)) or "-", ";".join(
                                     f"{s}@{log}:{n}" for s, log, n in warm) or "-",
                                 built, draw, *(["unknown"] * 4)])
    with (root / "stage_impact.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("member stage gap passes effects".split())
        for key in sorted(affected, key=lambda k: (-len(affected[k]), k)):
            writer.writerow([*key, len(affected[key]), len({k[0] for k in affected[key]})])
    return {"current_log": last, "counts": counts, "lifecycle_verified": 0}
