"""Report stock slot contents immediately before the two raster classifier dispatches."""
import argparse
import json
from pathlib import Path

SITES = {"tile123": "0643BDD9", "tile124": "0643C53D"}
SLOTS = ("B619", "A623", "A624", "B627", "D122", "D124", "D125")


def classification(slot, values):
    pointer = values[slot]
    # D124 has no known owner word. This is the physical slot observed for
    # F937ECB3 on the pinned build. Do not infer a semantic ID from its contents.
    if slot != "D124":
        word = values["id" + slot[1:]]
        if word is None:
            return "unreadable"
        if type(word) is not int or not 0 <= word <= 0xffff:
            raise ValueError(f"invalid {slot} semantic word")
        if word >> 2 != int(slot[1:]):
            return "id_mismatch"
    if pointer is None:
        return "unreadable"
    if type(pointer) is not int or not 0 <= pointer < 1 << 64:
        raise ValueError(f"invalid {slot} pointer")
    return "bound" if pointer else "null"


def summarize(events):
    counts = {name: {s: dict(null=0, unreadable=0, bound=0, id_mismatch=0)
                     for s in SLOTS} for name in SITES}
    installed, seen, sequences = set(), set(), set()
    for event in events:
        name = event.get("name")
        if name not in SITES or event.get("k") not in ("probe", "probe.status"):
            continue
        seq = event.get("seq")
        if type(seq) is not int or seq in sequences:
            raise ValueError(f"{name} missing or duplicate sequence")
        sequences.add(seq)
        if event["k"] == "probe.status":
            if event.get("status") != "installed" or name in installed:
                raise ValueError(f"{name} refused or reinstalled")
            installed.add(name)
            continue
        at = event.get("at") or {}
        if name not in installed or at.get("m") != 0 or str(at.get("va")).upper() != SITES[name]:
            raise ValueError(f"{name} missing installation or wrong guest address")
        values = event.get("vals") or {}
        if not values.get("ctx") or not values.get("owner"):
            raise ValueError(f"{name} no live context or owner")
        for slot in SLOTS:
            try:
                counts[name][slot][classification(slot, values)] += 1
            except KeyError as exc:
                raise ValueError(f"{name} missing field {exc}") from exc
        seen.add(name)
    if seen != set(SITES):
        raise ValueError(f"missing classifier hits {sorted(set(SITES) - seen)}")
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path, help="stock probes.jsonl with installation records")
    args = parser.parse_args()
    with args.log.open(encoding="utf-8") as stream:
        try:
            print(json.dumps(summarize(json.loads(line) for line in stream if line.strip()), indent=2))
        except ValueError as exc:
            parser.error(str(exc))


if __name__ == "__main__":
    main()
