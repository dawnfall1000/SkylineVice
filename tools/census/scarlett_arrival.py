"""Rank offline PS5 gaps by first Xbox pipeline handout and by affected stage sets.

Handout order covers the entire trace, including repeats and non-mesh keys.
Neither handouts nor offline plans prove shader execution.
"""
import argparse
import csv
import re
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path

import world_families


def normalize(reason):
    """Keep opcodes and dimensions, remove site, stage and register numbers."""
    reason = reason.rsplit("single-sample variant:", 1)[-1].strip()
    reason = re.sub(r"\b[0-9]+-[0-9]+\b|\b0x[0-9a-fA-F]+\b", "#", reason)
    reason = re.sub(r"\b([vs])[0-9]+\b", r"\1#", reason)
    return re.sub(r"\b[0-9]+\b", "#", reason)


@dataclass
class Gap:
    first: int
    stage: str
    effect_pass: str
    reasons: tuple
    keys: int = 0


def candidate_label(candidates, target):
    """First matching effect/pass as a lead. Shared stages can have other callers."""
    for candidate in candidates.split("|"):
        match = re.fullmatch(r"base/([^/]+)/[^/]+/[0-9]+@([0-9]+):(.+)", candidate)
        if match and f"base:{match[3]}" == target:
            return f"{match[1]}/{match[2]}"
    return "-"


def direct_results(path, failures):
    """Track translation only. Direct lowering does not exercise material binding."""
    lowered = set()
    with path.open(encoding="utf-8") as src:
        for row in csv.DictReader(src, delimiter="\t", quoting=csv.QUOTE_NONE):
            stage, pixel, result = row["stage"], row["fragment"], row["result"]
            if not result or not re.fullmatch(r"0-[0-9]+", stage) or not re.fullmatch(
                    r"None|Some\([0-9]+\)", pixel):
                raise ValueError(f"Invalid direct census row {row}")
            if result == "lowered":
                lowered.add((stage, pixel))
            else:
                failures[stage, pixel].setdefault(f"direct {normalize(result)}", f"{row['effect']}/{row['pass']}")
    return lowered


def arrivals(directory, live, inventory, emit_stages=None, direct=None):
    groups = world_families.collect(directory)
    passed = world_families.offline_pairs(groups)["union"]
    failures = defaultdict(dict)
    lowered = direct_results(direct, failures) if direct is not None else set()
    for (route, stage, pixel, _, _, result), entries in groups.items():
        name, ordinal = entries[0]
        failures[stage, pixel].setdefault(f"{route} {normalize(result)}", f"{name}/{ordinal}")

    lookup = {}
    with inventory.open(encoding="utf-8") as src:
        for row in csv.DictReader(src, delimiter="\t"):
            if row["key"] in lookup:
                raise ValueError(f"Duplicate key {row['key']} in inventory")
            lookup[row["key"]] = (row["stages"], row["classification"], row["ps5_stage_sets"],
                                  row.get("ps5_candidates") or "")

    seen, gaps, counts = set(), {}, Counter()
    ordered = {}
    with live.open(encoding="utf-8") as src:
        for index, line in enumerate(src, 1):
            key, _, stages, _ = line.split("\t", 3)
            if not re.search(r"(?:^|,)mesh=[^,]+", stages) or key in seen:
                continue
            seen.add(key)
            if key not in lookup:
                counts["missing_inventory"] += 1
                continue
            signature, status, target, candidates = lookup[key]
            if signature != stages:
                raise ValueError(f"Stage mismatch at handout {index} for {key}")
            if "|" in target or status == "ambiguous_stages":
                counts["ambiguous"] += 1
                continue
            match = re.fullmatch(r"base:(0-[0-9]+)(?:,1-([0-9]+))?", target)
            if not match or status not in ("single_pass", "shared_stages"):
                counts["unmapped"] += 1
                continue
            pair = target.removeprefix("base:")
            first = pair not in ordered
            ordered[pair] = None
            pixel = f"Some({match[2]})" if match[2] else "None"
            direct_ok = (match[1], pixel) in lowered
            if direct is not None:
                if target in passed:
                    counts["model_proxy_keys"] += 1
                    counts["model_proxy_sets"] += first
                if direct_ok:
                    counts["direct_keys"] += 1
                    counts["direct_sets"] += first
                counts["combined_sets"] += first and (direct_ok or target in passed)
            if target in passed or direct_ok:
                counts["offline_pass"] += 1
                continue
            if target not in gaps:
                reasons = failures.get((match[1], pixel), {})
                label = next(iter(reasons.values())) if reasons else candidate_label(candidates, target)
                gaps[target] = Gap(index, target, label, tuple(reasons.items()))
            gap = gaps[target]
            gap.keys += 1
            counts["blocked" if gap.reasons else "missing_census"] += 1
    if emit_stages is not None:
        with emit_stages.open("x", encoding="ascii", newline="") as out:
            out.writelines(f"{stage}\n" for stage in ordered)
    if direct is not None:
        counts["mapped_sets"] = len(ordered)
    return list(gaps.values()), counts


def report(gaps, counts, limit):
    print("Distinct Scarlett mesh keys by offline status (handouts only, execution unknown)")
    print(" ".join(f"{k}={counts[k]}" for k in (
        "offline_pass", "blocked", "missing_census", "ambiguous", "unmapped", "missing_inventory")))
    if "mapped_sets" in counts:
        print("Offline overlap with unambiguous handouts (PS5 stage sets and Scarlett keys)")
        print(f"Model/proxy checks: sets={counts['model_proxy_sets']} keys={counts['model_proxy_keys']}")
        print(f"Direct lowering (bindings untested): sets={counts['direct_sets']} keys={counts['direct_keys']}")
        print(f"Any route: sets={counts['combined_sets']}/{counts['mapped_sets']} keys={counts['offline_pass']}")
    print(f"Earliest gaps ({len(gaps)} PS5 stage sets), first handout is 1")
    print("first\tkeys\tstage\teffect/pass\treason")
    for gap in gaps[:limit]:
        reason = gap.reasons[0][0] if gap.reasons else "missing census"
        print(f"{gap.first}\t{gap.keys}\t{gap.stage}\t{gap.effect_pass}\t{reason[:160]}")
    buckets = defaultdict(list)
    for gap in gaps:
        for reason, label in gap.reasons:
            buckets[reason].append((gap, label))
    print("Offline blockers by stage sets (multiple reasons per set possible)")
    print("sets\tkeys\tfirst\tstage\teffect/pass\treason")
    ranking = [(len(rows), sum(g.keys for g, _ in rows), rows[0], reason)
               for reason, rows in buckets.items()]
    ranking.sort(key=lambda r: (-r[0], -r[1], r[2][0].first, r[3]))
    for sets, keys, (first, label), reason in ranking[:limit]:
        print(f"{sets}\t{keys}\t{first.first}\t{first.stage}\t{label}\t{reason[:160]}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="Mounted model.tsv and proxy.tsv directory")
    parser.add_argument("live", type=Path, help="Headerless Scarlett live.tsv")
    parser.add_argument("inventory", type=Path, help="Joined ps5-pipelines.tsv")
    parser.add_argument("--direct", type=Path, metavar="PATH", help="Include direct.tsv shader lowering results")
    parser.add_argument("--emit-stages", type=Path, metavar="PATH",
                        help="Create a SKYLINEVICE_DIRECT_STAGES list in first-handout order, including offline passes")
    parser.add_argument("--limit", type=int, default=12, help="Rows per section (1 to 100)")
    args = parser.parse_args()
    if not 1 <= args.limit <= 100:
        parser.error("--limit must be between 1 and 100")
    report(*arrivals(args.directory, args.live, args.inventory, args.emit_stages, args.direct), args.limit)
