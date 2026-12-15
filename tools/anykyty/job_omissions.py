"""Match logged native job omissions to stock AnyKyty executing entries.

Samples belong to the stock entry. A producer-lead match only links a skipped
job to a backwalk candidate. Neither match proves an individual edge executed.
"""
import argparse
import csv
import re
import sys
from pathlib import Path

if __package__:
    from .join_boundary import rows
else:
    from join_boundary import rows


SKIP = re.compile(r"unowned render job skipped \(logged once\): type (\d+) fn ([0-9a-fA-F]{8})\b")
FIELDS = "entry name executing_samples stack_samples".split()


def matches(stderr, joined):
    with stderr.open(encoding="utf-8", errors="replace") as stream:
        jobs = {(int(m[1]), int(m[2], 16)) for line in stream for m in SKIP.finditer(line)}
    entries = {}
    for row in rows(joined, [*FIELDS, "evidence", "producer_leads"]):
        if row["evidence"] != "executing":
            continue
        entry = int(row["entry"], 16)
        if entry in entries:
            raise ValueError(f"duplicate entry {entry:08X}")
        # Some producer labels contain descriptive text. Only whole VAs qualify.
        leads = {int(label, 16) for label in row["producer_leads"].split(" | ")
                 if re.fullmatch(r"[0-9a-fA-F]{8}", label)}
        entries[entry] = (leads, [row[k] for k in FIELDS])
    for job_type, fn in sorted(jobs):
        if fn in entries:
            yield (job_type, f"{fn:08X}", "entry", *entries[fn][1])
        for entry, (leads, data) in entries.items():
            if entry != fn and fn in leads:
                yield (job_type, f"{fn:08X}", "producer-lead", *data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stderr", type=Path, help="native title stderr log")
    parser.add_argument("joined", type=Path, help="join_boundary.py output TSV")
    args = parser.parse_args()
    result = list(matches(args.stderr, args.joined))
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(["job_type", "job_va", "match_basis", *FIELDS])
    writer.writerows(result)


if __name__ == "__main__":
    main()
