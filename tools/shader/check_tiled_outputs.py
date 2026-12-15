"""Verify the MV-14 attachment contract on the exact linked census modules."""
import argparse
import csv
import hashlib
import struct
from pathlib import Path


def outputs(data):
    """Return location -> (OpTypeFloat/OpTypeInt operands, vector width)."""
    words = struct.unpack(f"<{len(data) // 4}I", data)
    if len(words) < 5 or words[0] != 0x07230203:
        raise ValueError("invalid SPIR-V header")
    locations, scalars, vectors, pointers, variables = {}, {}, {}, {}, {}
    pc = 5
    while pc < len(words):
        size, op = divmod(words[pc], 65536)
        if not size or pc + size > len(words):
            raise ValueError(f"invalid instruction at word {pc}")
        args = words[pc + 1:pc + size]
        if op == 71 and args[1] == 30:  # OpDecorate Location
            locations[args[0]] = args[2]
        elif op in (21, 22):
            scalars[args[0]] = (op, *args[1:])
        elif op == 23:
            vectors[args[0]] = args[1:]
        elif op == 32 and args[1] == 3:  # Output pointer
            pointers[args[0]] = args[2]
        elif op == 59 and args[2] == 3:
            variables[args[1]] = args[0]
        pc += size
    result = {}
    for var, ptr in variables.items():
        if var in locations:
            location = locations[var]
            if location in result:
                raise ValueError(f"duplicate output at location {location}")
            scalar, width = vectors[pointers[ptr]]
            result[location] = scalars[scalar], width
    return result


def check(folder, census):
    checked = 0
    expected = {
        ("tiled_lighting_" + group, technique, tile)
        for group in ("standard", "wetness", "underwater", "global_glints")
        for technique in range(2)
        for tile in range(30)
    }
    for row in csv.DictReader(census, delimiter="\t"):
        recipe = row["effect"], int(row["technique"]), int(row["tile"])
        if recipe not in expected:
            raise ValueError(f"duplicate or unknown lighting recipe {recipe}")
        expected.remove(recipe)
        if row["result"] != "validated":
            continue
        # Both modules are keyed by the PS ordinal. The same VS can
        # produce different linked interfaces for different consumers.
        for stage in ("vs", "ps"):
            path = folder / f"{stage}-{int(row['ps'])}.spv"
            data = path.read_bytes()
            if hashlib.sha256(data).hexdigest() != row[f"{stage}_spv_sha256"]:
                raise ValueError(f"{path} differs from census")
            if stage == "ps":
                actual = outputs(data)
                if actual != {0: ((22, 32), 4), 1: ((21, 32, 0), 4)}:
                    raise ValueError(f"{path} incompatible with RGBA16F and R32_UINT: {actual}")
        checked += 1
    if expected:
        raise ValueError(f"missing {len(expected)} lighting recipes, first {min(expected)}")
    if not checked:
        raise ValueError("no validated pairs")
    print(f"Checked {checked} linked shader pairs and their pixel outputs")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("census", type=Path)
    args = parser.parse_args()
    with args.census.open(encoding="utf-8", newline="") as census:
        check(args.folder, census)
