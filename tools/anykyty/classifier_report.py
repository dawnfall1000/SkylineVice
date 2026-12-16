"""Validate and summarize AnyKyTy classifier snapshots without exporting guest pointers."""
import argparse
import json
from pathlib import Path

SEMANTICS = {
    "B619": 0xCCDE6F6C, "A623": 0x8C2628F3, "A624": 0x6F7DC6B0, "B627": 0x1138CD9D,
    "D122": 0xB6B5539D, "D124": 0xF937ECB3, "D125": 0x7FE58838,
}


def summarize(lines):
    stages = {123: [], 124: []}
    for line in lines:
        if line.startswith("SVSLOT_ERROR"):
            raise ValueError(line.strip())
        if not line.startswith("SVSLOT "):
            continue
        row = json.loads(line[7:])
        stage = row["stage"]
        if stage not in stages or not row["ctx"] or not row["owner"] or set(row["slots"]) != set(SEMANTICS):
            raise ValueError("unrecognized classifier row")
        for key, hash_value in SEMANTICS.items():
            value = row["slots"][key]
            if (value["hash"] != hash_value or not 0 < value["id"] <= 0xffff
                    or value["id"] >> 2 != value["index"] or type(value["record"]) is not int
                    or not 0 <= value["record"] < 1 << 64):
                raise ValueError(f"unverified {key} binding")
        stages[stage].append(row)
    result = {}
    for stage, rows in stages.items():
        if not 1 <= len(rows) <= 4:
            raise ValueError(f"CS{stage} needs 1..4 hits, got {len(rows)}")
        slots = {}
        for label in SEMANTICS:
            observations = [row["slots"][label] for row in rows]
            slots[label] = {
                "indices": sorted({x["index"] for x in observations}),
                "null": sum(x["record"] == 0 for x in observations),
                "distinct_nonzero": len({x["record"] for x in observations if x["record"]}),
            }
        result[stage] = dict(hits=len(rows), contexts=len({r["ctx"] for r in rows}),
                             tail_enabled=sum(r["gate"] & 1 for r in rows), slots=slots)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    with args.log.open(encoding="utf-8", errors="replace") as stream:
        try:
            print(json.dumps(summarize(stream), indent=2))
        except (ValueError, KeyError, TypeError) as error:
            parser.error(str(error))
