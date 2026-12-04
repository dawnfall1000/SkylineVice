#!/usr/bin/env python3
"""Join the round-47 topology refusals to the original blobs and classify offline."""
import argparse
import csv
import re
import subprocess
from collections import Counter
from pathlib import Path


def read_tsv(path):
    with path.open(encoding="utf-8-sig", newline="") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def write_tsv(path, rows):
    with path.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, rows[0], delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def identity(row):
    return tuple(row[k] for k in ("key", "ordinal", "program", "archive_offset"))


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--manifest", type=Path, required=True)
    cli.add_argument("--baseline", type=Path, required=True)
    cli.add_argument("--selection-evidence", type=Path, required=True)
    cli.add_argument("--probe", type=Path, required=True)
    cli.add_argument("--out", type=Path, required=True)
    args = cli.parse_args()
    reports = [r for r in read_tsv(args.baseline) if "non-passthrough NGG creates/compacts primitives via LDS" in r["lower"]]
    needed = {identity(r) for r in reports}
    if len(needed) != len(reports) or not needed:
        raise ValueError("empty or duplicate topology-refusal identity")
    originals = [r for r in read_tsv(args.manifest) if identity(r) in needed]
    if len(originals) != len(needed) or {identity(r) for r in originals} != needed:
        raise ValueError("manifest/refusal key mismatch")

    args.out.mkdir(parents=True, exist_ok=True)
    selected = {
        stage
        for row in read_tsv(args.selection_evidence)
        if row["basis"] == "exact-selection"
        for stage in row["stages"].split(",")
    }
    by_path = {}
    for row in originals:
        if row["family"] != "0":
            raise ValueError(f"not a vertex-facing stage: {identity(row)}")
        for key in ("blob", "vertex_blob"):
            if row[key]:
                row[key] = (args.manifest.parent / row[key]).resolve().as_posix()
        if row["blob"] in by_path:
            raise ValueError(f"shared blob path: {row['blob']}")
        by_path[row["blob"]] = row
    write_tsv(args.out / "topology-manifest.tsv", originals)

    # Keep Windows command lines short even with longer workspace paths.
    checked = set()
    ledger = []
    for start in range(0, len(originals), 32):
        blobs = [r["blob"] for r in originals[start:start + 32]]
        text = subprocess.check_output([args.probe, "classify", *blobs], encoding="utf-8")
        for line in text.splitlines():
            blob, *facts = line.split("\t")
            if blob in checked:
                raise ValueError(f"duplicate probe response: {blob}")
            checked.add(blob)
            row = by_path[blob]
            evidence = dict(zip(("lds_write_pc", "lds_read_pc", "alloc_pc", "prim_exp_pc", "class"),
                                facts if len(facts) == 5 else ["", "", "", "", *facts], strict=True))
            evidence["class"] = re.sub(r"\b(load_pc|second_barrier_pc): (\d+)",
                lambda m: f"{m[1]}: {int(m[2]):#x}", evidence["class"])
            ledger.append({**{k: row[k] for k in ("key", "ordinal", "effect", "program", "archive_offset")},
                           "exact_selection": str(int(f"0:{row['ordinal']}" in selected)), **evidence})
    if checked != by_path.keys():
        raise ValueError("partial probe result")
    write_tsv(args.out / "topology-stages.tsv", ledger)
    print(len(ledger), dict(Counter(r["class"].split(" {")[0] for r in ledger)),
          "exact selection:", sum(int(r["exact_selection"]) for r in ledger))


if __name__ == "__main__":
    main()
