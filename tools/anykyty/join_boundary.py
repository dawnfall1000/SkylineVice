"""Compare run5final executing entries with boundary_coverage.py stdout.

The RIP sample proves that a body executed. Individual site samples can be stale
stack words. Absence from the new list only means the census no longer reports
that exact edge. Producer leads do not confer ownership.
"""
import argparse
import csv
import sys
from collections import defaultdict
from pathlib import Path


REFERENCE = Path(__file__).resolve().parents[2] / "docs/engine/boundary-coverage/live-anykyty"
ENTRY_FIELDS = "executing_samples stack_samples live_sites uncovered_sites entry name evidence".split()


def rows(path, required):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream, delimiter="\t")
        missing = set(required).difference(reader.fieldnames or ())
        if missing:
            raise ValueError(f"{path}: missing columns {sorted(missing)}")
        for row in reader:
            if None in row or None in row.values():
                raise ValueError(f"{path}:{reader.line_num}: malformed row")
            yield row


def sites(path, current=False):
    fields = ("caller", "call_site" if current else "site", "callee")
    result = defaultdict(dict)
    for row in rows(path, (*fields, "status" if current else "site_samples")):
        if current and row["status"] != "UNCOVERED":
            raise ValueError(f"{path}: expected uncovered-only census stdout")
        key = tuple(int(row[field], 16) for field in fields)
        group = result[key[2]]
        if key in group:
            raise ValueError(f"{path}: duplicate edge {key}")
        group[key] = None if current else int(row["site_samples"])
    return result


def join(current, reference=REFERENCE):
    original = sites(reference / "run5final-uncovered-sites.tsv")
    now = sites(current, current=True)
    leads = defaultdict(set)
    for row in rows(reference / "backwalk/producers.tsv", ("producer", "target_funcs")):
        for target in row["target_funcs"].split(","):
            group = leads[int(target, 16)]
            if row["producer"] in group:
                raise ValueError(f"duplicate producer link for {target}")
            group.add(row["producer"])

    seen = set()
    for row in rows(reference / "run5final-uncovered-entries.tsv", ENTRY_FIELDS):
        entry = int(row["entry"], 16)
        if entry in seen:
            raise ValueError(f"duplicate entry {entry:08X}")
        seen.add(entry)
        if row["evidence"] != "executing":
            continue
        old, new = original[entry], now[entry]
        if len(old) != int(row["uncovered_sites"]) or sum(bool(n) for n in old.values()) != int(row["live_sites"]):
            raise ValueError(f"inconsistent reference sites for {entry:08X}")
        remaining = old.keys() & new.keys()
        yield dict(row, remaining_sites=len(remaining), new_sites=len(new.keys() - old.keys()),
                   remaining_live_sites=sum(bool(old[k]) for k in remaining),
                   remaining_site_samples=sum(old[k] for k in remaining),
                   producer_leads=" | ".join(sorted(leads[entry])))


def with_briefs(entries, directory):
    briefs = {}
    for path in sorted(directory.glob("*.tsv")):
        for row in rows(path, "entry producer status evidence brief".split()):
            key = row.pop("entry")
            if (key in briefs or row["status"] not in {"owned", "partial", "open", "stock"}
                    or not all(v.strip() for v in row.values())):
                raise ValueError(f"{path}: invalid or duplicate brief {key}")
            row["owner_evidence"] = row.pop("evidence")
            briefs[key] = row
    expected = {entry["entry"] for entry in entries}
    if expected != briefs.keys():
        raise ValueError(f"executing entries and briefs differ: {sorted(expected ^ briefs.keys())}")
    return [dict(entry, **briefs[entry["entry"]]) for entry in entries]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("current", type=Path, help="TSV stdout from boundary_coverage.py")
    parser.add_argument("--reference", type=Path, default=REFERENCE)
    parser.add_argument("--briefs", action="store_true", help="append the reviewed live3o ownership map")
    args = parser.parse_args()
    result = list(join(args.current, args.reference))
    fields = ENTRY_FIELDS + ["remaining_sites", "new_sites", "remaining_live_sites",
                             "remaining_site_samples", "producer_leads"]
    if args.briefs:
        result = with_briefs(result, args.reference / "briefs")
        fields.extend("producer status owner_evidence brief".split())
    writer = csv.DictWriter(sys.stdout, fields, delimiter="\t", lineterminator="\n")
    writer.writeheader()
    writer.writerows(result)


if __name__ == "__main__":
    main()
