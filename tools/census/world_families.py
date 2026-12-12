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


def summarize(directory, logs=()):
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
    for route in ("model", "proxy"):
        pairs = {key[1:4] for key in groups if key[0] == route}
        print(route, sum(len(v) for k, v in groups.items() if k[0] == route), "passes,", len(pairs), "stage pairs")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("logs", nargs="*", type=Path, help="Prior normal boot .log.err files")
    args = parser.parse_args()
    summarize(args.directory, args.logs)
