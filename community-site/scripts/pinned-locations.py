"""Map Engine Map VAs to the pinned ELF, preserving input order and program header indices."""

import hashlib
import json
import struct
import sys
from pathlib import Path


ELF = Path(__file__).resolve().parents[2] / "_decomp/ps5-retail/eboot.elf"
SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"


def load_segments(elf):
    if len(elf) < 64 or elf[:6] != b"\x7fELF\x02\x01":
        raise ValueError("Expected a little-endian ELF64 image")
    table, = struct.unpack_from("<Q", elf, 32)
    stride, count = struct.unpack_from("<HH", elf, 54)
    if stride < 56 or table + count * stride > len(elf):
        raise ValueError("Invalid program header table")
    segments = []
    for index in range(count):
        kind, _, offset, start, _, size, memory, _ = struct.unpack_from("<II6Q", elf, table + index * stride)
        if kind != 1 or not memory and not size:
            continue
        if size > memory or (size and offset + size > len(elf)) or start + memory > 1 << 64:
            raise ValueError(f"Invalid PT_LOAD segment {index}")
        segments.append((index, start, start + memory, offset, size))
    return segments


def pinned_locations(elf, entries):
    """Return [VA, phdr index, segment VA, file offset, length, digest] per entry.

    The zero-fill tail has a memory length but no file offset or digest.
    """
    if hashlib.sha256(elf).hexdigest() != SHA256:
        raise ValueError("Wrong PS5 retail ELF digest")
    if not isinstance(entries, list):
        raise ValueError("Expected an array of Engine Map entries")
    segments = load_segments(elf)
    result = []
    for number, entry in enumerate(entries):
        if (not isinstance(entry, dict) or type(entry.get("va")) is not int
                or not isinstance(entry.get("kind"), str) or not entry["kind"]):
            raise ValueError(f"Invalid Engine Map entry {number}")
        va = entry["va"]
        matches = [s for s in segments if s[1] <= va < s[2]]
        if not matches:
            raise ValueError(f"Unmapped ELF VA {va:#x}")
        if len(matches) != 1:
            raise ValueError(f"Ambiguous ELF VA {va:#x}")
        index, start, end, offset, size = matches[0]
        delta = va - start
        length = min(16, end - va)
        pos = digest = None
        if delta < size:
            length = min(length, size - delta)
            pos = offset + delta
            digest = hashlib.sha256(elf[pos:pos + length]).hexdigest()
        if any(va < other_start < va + length for _, other_start, *_ in segments):
            raise ValueError(f"Ambiguous ELF window at {va:#x}")
        result.append([va, index, start, pos, length, digest])
    return result


if __name__ == "__main__":
    json.dump(pinned_locations(ELF.read_bytes(), json.load(sys.stdin)), sys.stdout, separators=(",", ":"))
