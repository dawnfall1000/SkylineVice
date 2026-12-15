"""Generate separate stock Kyty svtrace spec files for the pinned Engine Map.

py -3.12 -B tools/kyty/trace/map_probes.py target/map-probes

Use one file per capture. The index lists planned probes only. Check Kyty's
install report and actual hits separately. At internal sites the six register
values are machine state and may have no relation to function arguments.
"""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct


ROOT = Path(__file__).resolve().parents[3]
MAP = ROOT / "community-site/src/generated/data.json"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BUILD = "ps5-1.00"
SHA = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
REGISTERS = "rdi=rdi rsi=rsi rdx=rdx rcx=rcx r8=r8 r9=r9"


def plan(data, elf, maximum=64):
    if not 1 <= maximum <= 64:
        raise ValueError("batch size must be between 1 and 64")
    if [b.get("sha256") for b in data["builds"] if b["id"] == BUILD] != [SHA]:
        raise ValueError("Engine Map build mismatch")
    if hashlib.sha256(elf).hexdigest() != SHA:
        raise ValueError("Original ELF digest mismatch")
    table, = struct.unpack_from("<Q", elf, 32)
    stride, count = struct.unpack_from("<HH", elf, 54)
    segments = []
    for i in range(count):
        ty, flags, _, start, _, size, memory, _ = struct.unpack_from("<II6Q", elf, table + i * stride)
        if ty == 1:
            segments.append((start, start + memory, start + size if flags & 1 else start))

    entries = []
    ids = set()
    for item in data["entries"]:
        name, kind = item["id"], item["kind"]
        if not name or name in ids:
            raise ValueError(f"Missing or duplicate entry ID {name!r}")
        ids.add(name)
        va = int(item["addresses"][BUILD]["va"], 16)
        ends = [code_end for start, end, code_end in segments if start <= va < end]
        if len(ends) != 1:
            raise ValueError(f"Unmapped or ambiguous entry {name} at {va:08X}")
        executable = kind in ("function", "site") and va < ends[0]
        entries.append((va, name, kind, executable))
    entries.sort()
    # Aliases share a probe. The widest 32-byte cluster sets a lower bound
    # on the batch count. At this spacing, round-robin assignment of sorted
    # addresses separates every pair in the cluster and balances file sizes.
    code = sorted({va for va, _, _, executable in entries if executable})
    batches = (len(code) + maximum - 1) // maximum
    left = 0
    for right, va in enumerate(code):
        while va - code[left] >= 32:
            left += 1
        batches = max(batches, right - left + 1)
    files = {f"map-{i:04d}.txt": [] for i in range(batches)}
    by_address = {}
    for i, va in enumerate(code):
        filename = f"map-{i % batches:04d}.txt"
        by_address[va] = filename
        files[filename].append(f"map_{va:08X} main:{va:08X} limit=1 when=always chain {REGISTERS}")
    index = [(name, f"{va:08X}", kind, by_address[va] if executable else "not-executable")
             for va, name, kind, executable in entries]
    return files, index


def generate(output, maximum=64):
    files, index = plan(json.loads(MAP.read_text(encoding="utf-8")), ELF.read_bytes(), maximum)
    # Refuse stale shards from another map revision or batch size.
    output.mkdir(parents=True, exist_ok=False)
    for filename, lines in files.items():
        (output / filename).write_text("\n".join(lines) + "\n", encoding="ascii", newline="\n")
    with (output / "index.tsv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(["id", "va", "kind", "file"])
        writer.writerows(index)
    print(f"{len(index)} entries, {sum(map(len, files.values()))} planned probes, {len(files)} batches")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory for probe specs and index.tsv")
    parser.add_argument("--batch-size", type=int, default=64)
    args = parser.parse_args()
    try:
        generate(args.output, args.batch_size)
    except (OSError, KeyError, TypeError, ValueError, struct.error) as error:
        parser.error(str(error))
