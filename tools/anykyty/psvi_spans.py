"""Map local AnyKyty PSVI submissions and rewind releases to retail callers.

py -3.12 -B tools/anykyty/psvi_spans.py INPUT.tsv --log RUN.log > target/psvi-decoded.tsv

The sequence orders forwarded events. A decoded site identifies the call
that pushed the return address. It does not establish GPU completion.
"""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import shutil
import sys
import tempfile

if __package__:
    from .import_samples import CallSites
else:
    from import_samples import CallSites


INPUT = ["seq", "kind", "thread", "queue", "address", "dwords", "return_rva"]
OUTPUT = [*INPUT, "return_elf", "site_elf", "producer_elf", "site_id", "producer_id", "status"]


def unsigned(value, field, bits, base=10):
    pattern = r"0x[0-9a-fA-F]+" if base == 16 else r"[0-9]+"
    if not re.fullmatch(pattern, value) or int(value, base) >= 1 << bits:
        raise ValueError(f"invalid {field} {value!r}")
    return int(value, base)


def decode_spans(stream, resolver):
    rows = csv.reader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)
    if next(rows, None) != INPUT:
        raise ValueError("Unexpected PSVI span header")
    for expected, fields in enumerate(rows, 1):
        try:
            row = dict(zip(INPUT, fields, strict=True))
            if unsigned(row["seq"], "seq", 64) != expected:
                raise ValueError(f"expected seq {expected}")
            unsigned(row["thread"], "thread", 32)
            unsigned(row["address"], "address", 64, 16)
            queue = unsigned(row["queue"], "queue", 32)
            words = unsigned(row["dwords"], "dwords", 32)
            if row["kind"] == "release":
                if queue != 0 or words != 6:
                    raise ValueError("release requires queue 0 and six dwords")
            elif row["kind"] == "submit":
                if queue != 0 and not 32 <= queue <= 87:
                    raise ValueError(f"invalid submit queue {queue}")
                if not words:
                    raise ValueError("empty submission")
            else:
                raise ValueError(f"invalid kind {row['kind']!r}")
            rva = 0 if row["return_rva"] == "0" else unsigned(row["return_rva"], "return_rva", 32, 16)
        except ValueError as exc:
            raise ValueError(f"PSVI line {rows.line_num}: {exc}") from exc

        if rva < 0x10000:
            row["status"] = "unknown-origin" if not rva else "invalid-rva"
        else:
            ret = rva - 0x10000
            row["return_elf"] = f"0x{ret:08X}"
            row.update(resolver.locate(ret))
        yield row


def check_receipts(log, events, releases):
    required = {"spans": {"forwarded", "incomplete"},
                "shutdown": {"enqueued", "processed", "dropped", "depth", "frames", "releases"}}
    receipts = {}
    with log.open(encoding="utf-8", errors="replace") as lines:
        for line in lines:
            if not line.startswith(("[anypsvi] spans ", "[anypsvi] shutdown ")):
                continue
            _, kind, *fields = line.split()
            if kind in receipts:
                raise ValueError(f"duplicate PSVI {kind} receipt")
            counters = {}
            for field in fields:
                key, sep, value = field.partition("=")
                if not sep or not key or key in counters:
                    raise ValueError(f"invalid PSVI {kind} counter {field!r}")
                counters[key] = unsigned(value, key, 64)
            if not required[kind] <= counters.keys():
                raise ValueError(f"incomplete PSVI {kind} receipt")
            receipts[kind] = counters
    for kind in required:
        if kind not in receipts:
            raise ValueError(f"missing PSVI {kind} receipt")
    spans, shutdown = receipts["spans"], receipts["shutdown"]
    if spans["incomplete"] or shutdown["dropped"]:
        raise ValueError("incomplete span capture or dropped PSVI events")
    if shutdown["depth"] or shutdown["enqueued"] != shutdown["processed"]:
        raise ValueError("PSVI queue did not drain")
    # The PSVI queue also carries shader, flip and suspend events.
    if spans["forwarded"] != events or shutdown["releases"] != releases:
        raise ValueError(f"decoded {events} spans and {releases} releases, receipts show "
                         f"{spans['forwarded']} forwarded and {shutdown['releases']} releases")


def write_rows(stream, resolver, output):
    writer = csv.DictWriter(output, OUTPUT, delimiter="\t", lineterminator="\n")
    counts = Counter()
    writer.writeheader()
    for row in decode_spans(stream, resolver):
        writer.writerow(row)
        counts[row["kind"], int(row["queue"]), row.get("site_elf", ""), row["status"]] += 1
    return counts


def report(stream, resolver, output, summary, log=None):
    if log is None:
        counts = write_rows(stream, resolver, output)
    else:
        # Withhold the output until the full trace is checked, even for long runs.
        with tempfile.SpooledTemporaryFile(max_size=8 << 20, mode="w+", encoding="utf-8", newline="") as staged:
            counts = write_rows(stream, resolver, staged)
            releases = sum(n for group, n in counts.items() if group[0] == "release")
            check_receipts(log, counts.total(), releases)
            staged.seek(0)
            shutil.copyfileobj(staged, output)
    print("kind\tqueue\tsite_elf\tstatus\tevents", file=summary)
    for group, count in sorted(counts.items()):
        print(*group, count, sep="\t", file=summary)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("spans", type=Path)
    parser.add_argument("--log", type=Path, help="Require matching span and shutdown receipts from this run")
    args = parser.parse_args()
    try:
        with args.spans.open(encoding="utf-8", newline="") as stream:
            report(stream, CallSites.retail(), sys.stdout, sys.stderr, args.log)
    except (OSError, ValueError, csv.Error) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
