"""Publish only counts at original ELF addresses, never captured argument values."""
import argparse
import csv
import json
from collections import Counter
from pathlib import Path

if __package__:
    from .import_samples import SHA
else:
    from import_samples import SHA


def coverage(rows):
    counts = Counter()
    seen = set()
    for row in rows:
        if row["status"] != "decoded-call":
            continue
        if row["module"] != "app.exe":
            raise ValueError("Unexpected module in decoded call")
        key = (row["library"], row["name"], int(row["return_address"], 16))
        if key in seen:
            raise ValueError("Duplicate sample")
        seen.add(key)
        site, owner = (int(row[k], 16) for k in ("site_elf", "producer_elf"))
        calls = int(row["calls"])
        if not 0 <= owner <= site < 2**32 or not 0 < calls < 2**53:
            raise ValueError("Invalid call record")
        counts[site, owner] += calls
    if not counts:
        raise ValueError("No decoded title calls")
    return {"sha256": SHA, "calls": [[site, owner, n] for (site, owner), n in sorted(counts.items())]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.samples.open(encoding="utf-8", newline="") as stream:
        result = coverage(csv.DictReader(stream, delimiter="\t"))
    args.output.write_text(json.dumps(result, separators=(",", ":")).replace("],[", "],\n[") + "\n",
                           encoding="utf-8", newline="\n")
