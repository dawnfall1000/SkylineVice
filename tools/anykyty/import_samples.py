"""Join local AnyKyty imports-mode snapshots. Keep the output under target/.

py -3.12 -B tools/anykyty/import_samples.py RUN.calls.sites RUN.calls.args.tsv

The six values are the first integer register sample, not typed parameters.
A decoded call identifies the instruction that pushed the return address.
Tail transfers between it and the traced import are still possible.
"""
import argparse
from bisect import bisect_left
import csv
import hashlib
import json
from pathlib import Path
import struct
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_64

ROOT = Path(__file__).resolve().parents[2]
BUILD = "ps5-1.00"
SHA = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
REGISTERS = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"]
ARGS = ["library", "name", "return_address", "calls", *REGISTERS]
OUTPUT = [*ARGS, "module", "return_rva", "return_elf", "site_elf", "producer_elf",
          "site_id", "producer_id", "status"]


def engine_ids(data):
    if [b["sha256"] for b in data["builds"] if b["id"] == BUILD] != [SHA]:
        raise ValueError("Engine Map build does not match the pinned ELF")
    result = {}
    for entry in data["entries"]:
        addr = entry["addresses"].get(BUILD)
        if not addr or entry["kind"] not in ("site", "function"):
            continue
        key = (entry["kind"], int(addr["va"], 16))
        if key in result:
            raise ValueError(f"Ambiguous Engine Map entry {key}")
        result[key] = entry["id"]
    return result


def executable_segments(elf):
    if hashlib.sha256(elf).hexdigest() != SHA:
        raise ValueError("Wrong PS5 retail ELF digest")
    table, = struct.unpack_from("<Q", elf, 32)
    stride, count = struct.unpack_from("<HH", elf, 54)
    segments = []
    for i in range(count):
        kind, flags, offset, start, _, size, _, _ = struct.unpack_from("<II6Q", elf, table + i * stride)
        if kind == 1 and flags & 1:
            segments.append((start, start + size, offset))
    return segments


class CallSites:
    def __init__(self, elf, segments, functions, ids):
        self.elf, self.segments, self.ids = elf, segments, ids
        self.functions = sorted(functions)
        self.starts = []
        self.max_ends = []
        for start, end in self.functions:
            if end <= start:
                raise ValueError(f"Invalid function range {start:x}..{end:x}")
            self.starts.append(start)
            self.max_ends.append(max(end, self.max_ends[-1] if self.max_ends else 0))
        self.decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        self.cache = {}

    @classmethod
    def retail(cls):
        elf = (ROOT / "_decomp/ps5-retail/eboot.elf").read_bytes()
        segments = executable_segments(elf)
        data = json.loads((ROOT / "community-site/src/generated/data.json").read_text(encoding="utf-8"))
        with (ROOT / "target/rmap/modules/dump/funcs.tsv").open(encoding="utf-8") as rows:
            functions = [(int(a, 16), int(b, 16)) for a, b, *_ in csv.reader(rows, delimiter="\t")]
        return cls(elf, segments, functions, engine_ids(data))

    def calls(self, start, end):
        if start not in self.cache:
            offsets = [offset + start - base for base, limit, offset in self.segments
                       if base <= start < end <= limit]
            if len(offsets) != 1:
                return {}
            code = self.elf[offsets[0]:offsets[0] + end - start]
            # Capstone stops at the first undecodable byte. Never restart inside a function.
            self.cache[start] = {ip + size: ip for ip, size, mnemonic, _ in
                                 self.decoder.disasm_lite(code, start) if mnemonic.split()[-1] == "call"}
        return self.cache[start]

    def locate(self, ret):
        # A call may be the final instruction of a function.
        index = bisect_left(self.starts, ret) - 1
        owners = []
        while index >= 0 and self.max_ends[index] >= ret:
            if self.functions[index][1] >= ret:
                owners.append(self.functions[index])
            index -= 1
        if len(owners) != 1:
            return {"status": "ambiguous-owner" if owners else "no-owner"}
        start, end = owners[0]
        site = self.calls(start, end).get(ret)
        if site is None:
            return {"status": "no-decoded-call"}
        return {"site_elf": f"0x{site:08X}", "producer_elf": f"0x{start:08X}",
                "site_id": self.ids.get(("site", site), ""),
                "producer_id": self.ids.get(("function", start), ""), "status": "decoded-call"}


def number(text, base=16):
    value = int(text, base)
    if not 0 <= value < 1 << 64:
        raise ValueError("Expected an unsigned 64-bit value")
    return value


def join_samples(sites, arguments, resolver):
    addresses = {}
    for line, raw in enumerate(sites, 1):
        calls, library, name, module, rva, absolute = raw.split()
        key = library, name, number(absolute)
        if key in addresses:
            raise ValueError(f"Duplicate site on line {line}")
        addresses[key] = number(calls, 10), module, number(rva)
    samples = csv.DictReader(arguments, delimiter="\t", quoting=csv.QUOTE_NONE)
    if samples.fieldnames != ARGS:
        raise ValueError("Unexpected import argument header")
    seen = set()
    for row in samples:
        if None in row or None in row.values():
            raise ValueError(f"Incomplete or invalid sample on line {samples.line_num}")
        key = row["library"], row["name"], number(row["return_address"])
        if key in seen:
            raise ValueError(f"Duplicate argument sample on line {samples.line_num}")
        seen.add(key)
        count = number(row["calls"], 10)
        for reg in REGISTERS:
            number(row[reg])
        site = addresses.get(key)
        if site is None:
            yield dict(row, status="no-matching-site")
            continue
        calls, module, rva = site
        if count != calls:
            raise ValueError(f"Snapshot count mismatch on line {samples.line_num}. Copy both files after the same flush.")
        row.update(module=module, return_rva=hex(rva))
        if module != "app.exe":
            row["status"] = "other-module"
        elif rva < 0x10000 or rva > key[2]:
            row["status"] = "invalid-rva"
        else:
            ret = rva - 0x10000
            row["return_elf"] = f"0x{ret:08X}"
            row.update(resolver.locate(ret))
        yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sites", type=Path)
    parser.add_argument("arguments", type=Path)
    options = parser.parse_args()
    try:
        resolver = CallSites.retail()
        with options.sites.open(encoding="utf-8") as sites, options.arguments.open(encoding="utf-8", newline="") as args:
            rows = list(join_samples(sites, args, resolver))
    except (OSError, ValueError, csv.Error) as error:
        parser.error(str(error))
    writer = csv.DictWriter(sys.stdout, OUTPUT, delimiter="\t", lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
