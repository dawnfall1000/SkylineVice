"""Join the first complete MV-14 report to mounted_lighting_pairs' SV_TILE_ROUTES.

    py -3.12 -B tools/census/tile_semantics.py routes.tsv run.log.err

The mounted linker uses synthetic slots. Only the diagnostic supplies live slots.
"""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import re
import sys

if __package__:
    from . import tile_binding_delta as delta
else:
    import tile_binding_delta as delta


# tile_graphics::GROUPS in Draw.group order, independent of submission order.
GROUPS = (
    "tiled_lighting_standard",
    "tiled_lighting_wetness",
    "tiled_lighting_underwater",
    "tiled_lighting_global_glints",
)
HEADER = "effect variant tile binding stage table byte class semantic kind".split()
DRAW = re.compile(r"t(\d+)g([0-3])v([01])@")
FAILURE = re.compile(
    r"(\d+) \w+ Some\(SlotKey \{ stage: (\d+), table: ([A-F]), slot: (\d+), dword: (\d+) \}\): "
)


def load_routes(path):
    routes = {}
    with Path(path).open(encoding="utf-8", newline="") as stream:
        rows = csv.reader(stream, delimiter="\t")
        if next(rows, None) != HEADER:
            raise ValueError(f"{path}: expected SV_TILE_ROUTES header")
        for line, row in enumerate(rows, 2):
            where = f"{path}:{line}"
            if len(row) != len(HEADER):
                raise ValueError(f"{where}: malformed route")
            effect, variant, tile, binding, stage, table, byte, cls, semantic, kind = row
            if (effect not in GROUPS or variant not in ("0", "1")
                    or not all(v.isdecimal() for v in (tile, binding, stage, cls))
                    or int(tile) >= 30 or table not in set("ABCDF")
                    or not re.fullmatch(r"0x[0-9a-fA-F]+", byte) or int(byte, 16) % 8
                    or not re.fullmatch(r"[0-9a-fA-F]{8}", semantic) or not kind):
                raise ValueError(f"{where}: invalid mounted route {row!r}")
            key = effect, int(variant), int(tile), int(binding)
            if key in routes:
                raise ValueError(f"{where}: duplicate route for {key}")
            routes[key] = (int(stage), table, int(byte, 16)), semantic.upper(), kind
    return routes


def failures(path):
    # first_report validates the lists and summary but its counters discard
    # binding, stage and field. Recover only the leading SlotKey of each error.
    occurrences = Counter()
    with Path(path).open(encoding="utf-8", errors="replace") as stream:
        for line in stream:
            _, marker, body = line.partition(delta.ROW)
            if not marker:
                continue
            if body.startswith("groups"):
                return
            omission = delta.OMITTED.fullmatch(body.rstrip())
            if not omission:
                continue
            _, marker, payload = omission[3].partition("incoming bindings ")
            if not marker:
                continue
            errors, _ = json.JSONDecoder().raw_decode(payload)
            for draw in omission[2].split():
                match = DRAW.match(draw)
                if not match:
                    raise ValueError(f"unknown tile draw {draw}")
                tile, group, variant = map(int, match.groups())
                occurrences[draw] += 1
                for error in errors:
                    demand = FAILURE.match(error)
                    if not demand:
                        raise ValueError(f"{draw}: malformed incoming binding")
                    binding, stage, table, slot, dword = demand.groups()
                    key = GROUPS[group], variant, tile, int(binding)
                    yield (draw, occurrences[draw]), key, (int(stage), table, int(dword) * 8), int(slot)
    raise ValueError(f"{path}: missing row 234 summary")


def join(routes_path, log_path):
    routes = load_routes(routes_path)
    report = delta.first_report(log_path)
    seen = Counter()
    groups = {}
    for draw, key, location, slot in failures(log_path):
        route = routes.get(key)
        if route is None or route[0] != location:
            raise ValueError(f"{draw}: missing or stale route for {key}, expected {location}, got {route}")
        _, semantic, kind = route
        _, table, byte = location
        seen[draw, (table, slot)] += 1
        group = groups.setdefault((table, slot, semantic), dict(count=0, kinds=set(), offsets=set()))
        group["count"] += 1
        group["kinds"].add(kind)
        group["offsets"].add(byte)
    if seen != report.missing:
        raise ValueError(f"{log_path}: incoming counts changed during join")
    return {
        "report": delta.totals(report),
        "groups": [
            dict(table=table, slot=slot, semantic=semantic, count=data["count"],
                 kinds=sorted(data["kinds"]), offsets=[hex(byte) for byte in sorted(data["offsets"])])
            for (table, slot, semantic), data in sorted(groups.items())
        ],
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("routes", type=Path)
    parser.add_argument("log", type=Path)
    args = parser.parse_args(argv)
    try:
        result = join(args.routes, args.log)
    except (OSError, ValueError, csv.Error) as exc:
        print(exc, file=sys.stderr)
        return 2
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
