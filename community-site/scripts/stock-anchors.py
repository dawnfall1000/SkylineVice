"""Verify pinned installer windows against the original ELF for the Engine Map."""

import csv
import hashlib
import json
import re
import struct
import sys
from collections import defaultdict
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
NAMES = ROOT / "_decomp-text/ps5-retail/names.tsv"
SYMBOLS = ROOT / "tools/title-startup/installers/retail-1.0-symbols.tsv"
# Match the generated-label families in import-ida-names.mjs.
GENERATED = re.compile(r"^(?:agc_(?:header|code|sample|query)|call|tail_jump|plt|reference|f_table_slot_descriptor_read|jpt|def)_")


def executable_segments(elf):
    """Return file-backed executable PT_LOAD intervals, including execute-only text."""
    if len(elf) < 64 or elf[:6] != b"\x7fELF\x02\x01":
        raise ValueError("Expected a little-endian ELF64 image")
    table, = struct.unpack_from("<Q", elf, 32)
    stride, count = struct.unpack_from("<HH", elf, 54)
    if stride < 56 or table + count * stride > len(elf):
        raise ValueError("Invalid program header table")
    segments = []
    for i in range(count):
        kind, flags, offset, va, _, size, memory, _ = struct.unpack_from("<II6Q", elf, table + i * stride)
        if kind != 1 or not flags & 1:
            continue
        if size > memory or offset + size > len(elf):
            raise ValueError("Invalid executable segment")
        segments.append((va, va + size, offset))
    return segments


def stock_anchors(elf, names, symbols):
    if hashlib.sha256(elf).hexdigest() != SHA256:
        raise ValueError("Wrong PS5 retail ELF digest")
    segments = executable_segments(elf)
    named = {int(row["va"], 16) for row in names
             if row["kind"] in {"function", "code"} and row["name"] and not GENERATED.match(row["name"])}
    by_va = defaultdict(set)
    by_window = defaultdict(set)
    for row in symbols:
        if not row["stock_bytes"]:
            continue
        va = int(row["va"], 16)
        window = bytes.fromhex(row["stock_bytes"])
        if len(window) != int(row["size"]):
            raise ValueError(f"Bad installer window size at {va:08X}")
        by_va[va].add(window)
        by_window[window].add(va)
    for va in sorted(named.intersection(by_va)):
        if len(by_va[va]) != 1:
            continue
        window, = by_va[va]
        size = len(window)
        if size < 12 or len(by_window[window]) != 1:
            continue
        # Exclude fill, alignment and low-variation windows.
        content = window.translate(None, b"\x00\x90\xcc\xff")
        if len(content) < 6 or len(set(content)) < 4:
            continue
        offsets = [offset + va - start for start, end, offset in segments if start <= va and va + size <= end]
        if len(offsets) != 1 or elf[offsets[0]:offsets[0] + size] != window:
            continue
        yield {
            "va": va,
            "type": "stock-window",
            "steps": [
                f"Read {size} bytes at VA 0x{va:08X} in the original PS5 ELF using its executable load segment.",
                f"Compare with the retail-1.0-symbols.tsv window at that VA. Both have SHA-256 {hashlib.sha256(window).hexdigest()}.",
            ],
        }


def main():
    with NAMES.open(encoding="utf-8", newline="") as names, SYMBOLS.open(encoding="utf-8", newline="") as symbols:
        anchors = list(stock_anchors(ELF.read_bytes(), csv.DictReader(names, delimiter="\t"),
                                     csv.DictReader(symbols, delimiter="\t")))
    if not anchors:
        raise ValueError("No matching installer windows")
    json.dump(anchors, sys.stdout)


if __name__ == "__main__":
    main()
