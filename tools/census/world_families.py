"""Join mounted model and proxy reports by shader pair within one retail batch.

A group is a discovery lead. Pass links, resources and actual engine use still
need their own checks. The model result 'planned' can have unclaimed bindings.
"""
import argparse
import csv
import re
from collections import Counter, defaultdict
from pathlib import Path


def banks(bindings):
    """Preserve stage, dimension and layering, including duplicate banks."""
    result = []
    for desc in bindings.split("; "):
        if "RuntimeSampledImageArray" not in desc:
            continue
        shape = re.search(r"SampledImage \{ dim: (\w+), arrayed: (true|false)", desc)
        if not shape:
            raise ValueError(f"Unknown sampled bank shape {desc}")
        result.append(desc.split()[0] + "." + shape[1] + ("Array" if shape[2] == "true" else ""))
    return "+".join(sorted(result)) or "none"


def collect(directory):
    groups = defaultdict(list)
    totals = Counter()
    for route in ("model", "proxy"):
        with (directory / f"{route}.tsv").open(encoding="utf-8") as src:
            for row in csv.DictReader(src, delimiter="\t", quoting=csv.QUOTE_NONE):
                result = row["result"]
                if not result:
                    raise ValueError(f"Incomplete {route} report")
                if route == "model" and row["variation"] != "None":
                    continue
                totals[route] += 1
                if route == "model":
                    stage = row["stage"]
                    layout = banks(row["bindings"]) if result == "planned" else "-"
                else:
                    stage = "0-" + row["vertex"]
                    layout = row["selection"] + "/" + row["queue"]
                key = (route, stage, row["fragment"], row["code_hash"], layout, result)
                groups[key].append((row["effect"], int(row["pass"])))
    if not totals["proxy"] or not totals["model"]:
        raise ValueError("Both mounted reports are required")
    return groups


def depth_evidence(logs):
    """Count boots, not draw calls. A depth pass cannot prove a later pass."""
    seen = Counter()
    for path in sorted({p.resolve() for p in logs}):
        names = set()
        with path.open(encoding="utf-8", errors="replace") as src:
            for line in src:
                if "observed job65 depth mesh slots:" in line:
                    names.update(re.findall(r"\blinks=\d+ (\S+) pass=\d+\b", line))
        seen.update(names)
    return seen


def offline_pairs(groups):
    """Only base graphics passes. The same stages can serve several layouts."""
    pairs = {"model": set(), "proxy": set()}
    for (route, stage, fragment, _, _, result) in groups:
        if result != {"model": "planned", "proxy": "ok"}[route]:
            continue
        if not re.fullmatch(r"0-[0-9]+", stage):
            raise ValueError(f"Unknown mesh stage {stage}")
        pair = f"base:{stage}"
        if fragment != "None":
            pixel = re.fullmatch(r"Some\(([0-9]+)\)", fragment)
            if not pixel:
                raise ValueError(f"Unknown fragment stage {fragment}")
            pair += f",1-{pixel[1]}"
        pairs[route].add(pair)
    pairs["union"] = pairs["model"] | pairs["proxy"]
    return pairs


def scarlett_coverage(path, pairs):
    """Count distinct Xbox mesh keys and compare only exact PS5 stage sets."""
    hashes, combinations, keys, mapped = set(), set(), set(), Counter()
    draws = Counter()
    ambiguous = 0
    with path.open(encoding="utf-8") as src:
        for row in csv.DictReader(src, delimiter="\t"):
            stages = row["stages"]
            mesh = next((s[5:] for s in stages.split(",") if s.startswith("mesh=")), None)
            if not mesh:
                continue
            if row["key"] in keys:
                raise ValueError(f"Duplicate pipeline key {row['key']}")
            keys.add(row["key"])
            hashes.add(mesh)
            combinations.add(stages)
            draws[row["draw_observed"]] += 1
            target = row["ps5_stage_sets"]
            if "|" in target or row["classification"] == "ambiguous_stages":
                ambiguous += 1
            elif row["classification"] in ("single_pass", "shared_stages") and re.fullmatch(
                    r"base:0-[0-9]+(?:,1-[0-9]+)?", target):
                mapped[target] += 1
    print(f"Scarlett mesh inventory: {len(hashes)} mesh hashes, {len(combinations)} stage combinations, "
          f"{len(keys)} pipeline keys, {draws['1']} draw keys, {draws['']} keys without draw data")
    print(f"Unambiguous PS5 base mapping: {len(mapped)} stage sets, {mapped.total()} keys, "
          f"{ambiguous} ambiguous keys excluded, {len(keys) - mapped.total() - ambiguous} other keys excluded")
    for route, candidates in pairs.items():
        common = candidates.intersection(mapped)
        print(f"{route} offline overlap: {len(common)} PS5 stage sets, "
              f"{sum(mapped[p] for p in common)} Scarlett pipeline keys")


def summarize(directory, logs=(), scarlett=None):
    groups = collect(directory)
    seen = depth_evidence(logs)

    def priority(item):
        key, entries = item
        # A frequent effect can use an unrelated program in another pass.
        # Rank the group, then list exactly which names supplied the evidence.
        depth = max((seen[n] for n, _ in entries), default=0) if key[0] == "model" else 0
        return -depth, -len(entries), key

    with (directory / "families.tsv").open("w", encoding="utf-8", newline="") as out:
        emit = csv.writer(out, delimiter="\t", lineterminator="\n").writerow
        emit(("uses", "route", "vertex", "fragment", "mesh_hash", "banks_or_offsets", "result", "effect_passes", "depth_boots_by_effect"))
        for key, entries in sorted(groups.items(), key=priority):
            names = sorted({n for n, _ in entries if seen[n]}) if key[0] == "model" else []
            emit((len(entries), *key, " ".join(f"{n}:{p}" for n, p in sorted(entries)),
                  " ".join(f"{n}:{seen[n]}" for n in names)))
    pairs = offline_pairs(groups)
    for route in ("model", "proxy"):
        tested = {key[1:3] for key in groups if key[0] == route}
        print(route, sum(len(v) for k, v in groups.items() if k[0] == route), "passes,",
              f"{len(pairs[route])}/{len(tested)} stage sets passed at least one offline check")
    print(f"Offline union: {len(pairs['union'])} PS5 stage sets. Live bindings and GPU execution unverified.")
    if scarlett:
        scarlett_coverage(scarlett, pairs)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--scarlett", type=Path, help="Scarlett ps5-pipelines.tsv from scarlett_pipelines.py")
    parser.add_argument("logs", nargs="*", type=Path, help="Prior normal boot .log.err files")
    args = parser.parse_args()
    summarize(args.directory, args.logs, args.scarlett)
