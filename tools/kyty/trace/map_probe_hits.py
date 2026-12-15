"""Join one generated Engine Map shard to one Kyty installation and capture.

py -3.12 -B tools/kyty/trace/map_probe_hits.py index.tsv map-0000.txt probes.jsonl boot.log.err > hits.tsv

The generated spec limits each probe to one event. Observations count emitted
records, not calls. Aliases share a VA and its evidence. Use fresh files from
one run without probe reloads. No register or stack values enter the report.
"""

import argparse
import csv
import json
from pathlib import Path
import re
import sys

if __package__:
    from .map_probes import REGISTERS
else:
    from map_probes import REGISTERS


STATUS = re.compile(r"svtrace probe (\S+): (installed|refused) \(")


def planned(index, spec):
    if not re.fullmatch(r"map-[0-9]{4}\.txt", spec.name):
        raise ValueError("Expected map-XXXX.txt")
    entries = []
    ids = set()
    with index.open(encoding="utf-8-sig", newline="") as stream:
        rows = csv.reader(stream, delimiter="\t", strict=True)
        if next(rows, []) != ["id", "va", "kind", "file"]:
            raise ValueError("Unexpected index header")
        for key, va, kind, shard in rows:
            if not key or key in ids:
                raise ValueError(f"Missing or duplicate entry ID {key!r}")
            ids.add(key)
            if shard != spec.name:
                continue
            if kind not in ("function", "site") or not re.fullmatch("[0-9A-F]{8}", va):
                raise ValueError(f"Invalid probe entry {key!r}")
            entries.append((key, va))

    expected = {f"map_{va} main:{va} limit=1 when=always chain {REGISTERS}" for _, va in entries}
    lines = spec.read_text(encoding="ascii").splitlines()
    if not expected or len(lines) != len(expected) or set(lines) != expected:
        raise ValueError(f"{spec.name} does not match the generated plan")
    return entries


def report(index, spec, probes, log):
    entries = planned(index, spec)
    addresses = {f"map_{va}": va for _, va in entries}
    status = {}

    def install(name, result):
        if result == "removed":
            return
        if result not in ("installed", "refused"):
            raise ValueError(f"Unknown installation status for {name}")
        if status.setdefault(name, result) != result:
            raise ValueError(f"Conflicting installation reports for {name}")

    with log.open(encoding="utf-8-sig", errors="replace") as stream:
        for line in stream:
            for name, result in STATUS.findall(line):
                if name in addresses:
                    install(name, result)

    seen = set()
    with probes.open(encoding="utf-8-sig") as stream:
        for number, line in enumerate(stream, 1):
            if not line.strip():
                continue
            event = json.loads(line)
            if isinstance(event, dict) and event.get("k") == "mark" and "name" not in event:
                continue
            if not isinstance(event, dict) or not isinstance(event.get("name"), str):
                raise ValueError(f"Missing probe name on line {number}")
            name = event["name"]
            if name not in addresses:
                continue
            if event.get("k") == "probe.status":
                install(name, event.get("status"))
                continue
            at = event.get("at")
            hit = event.get("hit")
            if (event.get("k") != "probe" or not isinstance(at, dict)
                    or type(at.get("m")) is not int or at["m"] != 0
                    or not isinstance(at.get("va"), str) or at["va"].upper() != addresses[name]
                    or type(hit) is not int or hit != 1):
                raise ValueError(f"Invalid first hit for {name} on line {number}")
            if name in seen:
                raise ValueError(f"Unexpected repeated probe {name} on line {number}")
            seen.add(name)

    for name in seen:
        if status.get(name) == "refused":
            raise ValueError(f"Refused probe {name} has a hit")
    results = {va: (status.get(name, "unreported"), int(name in seen))
               for name, va in addresses.items()}
    return [(key, va, *results[va]) for key, va in entries]


def write_report(rows, stream):
    writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
    writer.writerow(["id", "va", "installation", "observed"])
    writer.writerows(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("index", type=Path)
    parser.add_argument("spec", type=Path)
    parser.add_argument("probes", type=Path)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    try:
        write_report(report(args.index, args.spec, args.probes, args.log), sys.stdout)
    except (OSError, ValueError, csv.Error) as error:
        parser.error(str(error))
