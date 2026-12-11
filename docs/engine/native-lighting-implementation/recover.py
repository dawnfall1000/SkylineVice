"""Offline lighting FXDB evidence; never a title/GPU test.

extract --archive <local shaders.rpf> --out target/lighting-closure
join --out target/lighting-closure   (after the current lower_all tool)

Raw FXDB metadata/blobs are written ONLY below this worktree's ignored target.
No original shader payload or generated SPIR-V belongs in git.
"""
from __future__ import annotations

import argparse
import csv
import json
from pathlib import Path
import re
import struct
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools"), str(ROOT / "tools/census"), str(ROOT / "tools/shader")]
from dump_path import map_readonly
from r30_w4_programs import Cursor, parse
from extract_inventory import extract_inventory

EFFECTS = ("deferred_lighting", "deferred_tiled", "cascadeshadows_classify",
           "cascadeshadows_processing", "cascadeshadows_rendering")
FIELDS = "effect effect_ordinal technique selector variation pass family ordinal program key header_fnv code_fnv code_len local".split()
ROLES = {
    0x738C9838: "C036AA8_light_records",
    0x4A536606: "C036AAC_depth_bins",
    0xD539CE53: "classifier_owner+0x18_indirect_view",
    0x7BBDA276: "classifier_owner+0x28_list_view",
}


def extract(archive: Path, out: Path) -> None:
    with map_readonly(archive) as data:
        rows = parse(data, 0x40000, dict.fromkeys(EFFECTS))
        r = Cursor(data, 0x40000)
        assert r.get(4) == b"SGD5"
        r.get(8)
        shared_sides = [r.sized() for _ in range(r.u32())]
        shared_semantics = r.sized()
        stages = {}
        for family in range(6):
            for ordinal in range(r.u32()):
                name = r.name()
                r.get(1)
                r.sized()
                r.get(8)
                metadata = r.get(0x90)
                r.sized()
                stages[f"{family}:{ordinal}"] = {"name": name, "metadata": metadata.hex()}
        effects = {}
        for _ in range(r.u32()):
            name = r.name()
            r.u32()
            for _ in range(6):
                r.array(4)
            r.get(0x50)
            for stride in (0x10, 0x18, 0x44, 0x24):
                r.array(stride)
            r.array(4)
            passes = r.array(24)
            lists = r.array(4)
            size = r.u32()
            shared = shared_semantics if size == 0x80000000 else r.get(size)
            primary, params = r.sized(), r.sized()
            sides = []
            for _ in range(r.u32() & 0x00FFFFFF):
                n = r.u32()
                sides.append(r.get(4 if n == 0x80000000 else n).hex())
            r.sized()
            if name in EFFECTS:
                effects[name] = {"side": sides, "shared": shared.hex(), "primary": primary.hex(),
                                 "params": params.hex(), "lists": lists.hex(),
                                 "passes": [passes[i:i + 24].hex() for i in range(0, len(passes), 24)]}
    for name, value in (("stage-metadata.json", stages), ("params.json", effects),
                        ("shared-sides.json", [s.hex() for s in shared_sides])):
        (out / name).write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
    with (out / "inventory.tsv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(FIELDS)
        writer.writerows(rows)
    extract_inventory(archive, out / "in", [], all_effects=EFFECTS)
    print(f"base-member links: {len(rows)}")


def join(out: Path) -> None:
    params = json.loads((out / "params.json").read_text())
    meta = json.loads((out / "stage-metadata.json").read_text())
    shared = [bytes.fromhex(s) for s in json.loads((out / "shared-sides.json").read_text())]
    by_key = {int.from_bytes(s[16:20], "little"): s for s in shared}
    with (out / "lower-report.tsv").open(encoding="utf-8") as f:
        reflected = {(r["effect"], r["stage"], r["ordinal"]): r for r in csv.DictReader(f, delimiter="\t")}
    with (out / "inventory.tsv").open(encoding="utf-8") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    joined = []
    for row in rows:
        # Compute table selection comes from stage metadata +58, not the
        # graphics pass row. Graphics linking is outside this bounded join.
        if row["family"] != "5":
            continue
        effect = row["effect"]
        metadata = bytes.fromhex(meta[f'5:{row["ordinal"]}']["metadata"])
        flags = int.from_bytes(metadata[8:16], "little")
        register = 2 if flags >> 62 else 0
        for table, side_index in enumerate(metadata[0x58:0x5C]):
            if side_index == 255:
                continue
            side = bytes.fromhex(params[effect]["side"][side_index])
            side = by_key[int.from_bytes(side, "little")] if len(side) == 4 else side
            at = 24
            for kind, count in zip("ABCDF", (side[10], side[11], side[12], side[13], side[15])):
                for _ in range(count):
                    entry = side[at:at + 8]
                    at += 8
                    semantic = int.from_bytes(entry[:4], "little")
                    if semantic not in ROLES:
                        continue
                    offset = (int.from_bytes(entry[6:8], "little") & 0x3FF) * 8
                    path = f"USER[{register}]+{offset:#x}"
                    result = reflected.get((effect, "CS", row["ordinal"]), {})
                    live = bool(re.search(re.escape(":" + path) + r"(?=[:,\]])", result.get("reflection", "")))
                    joined.append([effect, row["technique"], row["variation"], row["ordinal"], table,
                                   kind, f"{semantic:08X}", ROLES[semantic], path,
                                   "reflected-descriptor-load" if live else "declaration-only",
                                   result.get("lower", "missing")])
            register += 2
    with (out / "semantic-routes.tsv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow("effect technique variation stage table kind semantic role ResourcePath evidence lower".split())
        writer.writerows(joined)
    print(f"compute routes: {len(joined)}, reflected descriptor loads: "
          f"{sum(r[-2] == 'reflected-descriptor-load' for r in joined)}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("extract", "join"))
    parser.add_argument("--archive", type=Path)
    parser.add_argument("--out", type=Path, default=ROOT / "target/lighting-closure")
    args = parser.parse_args()
    out = args.out.resolve()
    if not out.is_relative_to((ROOT / "target").resolve()):
        parser.error("raw evidence output must be below this worktree's ignored target")
    out.mkdir(parents=True, exist_ok=True)
    if args.phase == "extract":
        if args.archive is None:
            parser.error("extract requires --archive")
        extract(args.archive, out)
    else:
        join(out)


if __name__ == "__main__":
    main()
