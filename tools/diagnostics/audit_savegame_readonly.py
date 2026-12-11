"""Read-only ASAV audit. No application imports, save writes, or world-schema guesses.

Usage: py -3.12 -B tools/diagnostics/audit_savegame_readonly.py LIVE_ROOT ORIGINAL_ROOT
Prints metadata, complete-file SHA-256, header validation and original/live differences.
World dimensions, entity counts and player position stay null until semantically decoded.
"""
from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
from pathlib import Path
import struct
import zlib

HEADER = 0x170
MAX_FILE = 32 * 1024 * 1024
REVISIONS = (3, 1, 1, 1, 1, 1, 1, 1, 2, 1)
FILES = (
    "SAVEDATASARC0000/SARC0000",
    "SAVEDATASARC0001/SARC0001",
    "sce_sdmemory/1000/memory.dat",
    "SAVEDATAPlayer/Player",
    "SAVEDATASettingsProfileSettings/SettingsProfileSettings",
)


def hash_header(data: bytes) -> int:
    data = data[:0x160] + bytes(4) + data[0x164:HEADER]
    h = 0x4BF672ED
    for b in data:
        h = (h + (b if b < 128 else b - 256)) & 0xFFFFFFFF
        h = (h + (h << 10)) & 0xFFFFFFFF
        h ^= h >> 6
    h = (h + (h << 3)) & 0xFFFFFFFF
    h ^= h >> 11
    return (h + (h << 15)) & 0xFFFFFFFF


def inspect(root: Path, rel: str) -> dict:
    p = root / rel
    before = p.stat()
    if not HEADER <= before.st_size <= MAX_FILE:
        raise ValueError(f"{rel}: size outside audit bounds")
    with p.open("rb") as f:
        b = f.read(MAX_FILE + 1)
    after = p.stat()
    if len(b) != before.st_size or (before.st_size, before.st_mtime_ns) != (after.st_size, after.st_mtime_ns):
        raise ValueError(f"{rel}: changed during read; retry against a quiescent copy")
    kind, revision = struct.unpack_from("<II", b, 8)
    stored = struct.unpack_from("<I", b, 0x168)[0]
    stamp = struct.unpack_from("<Q", b, 0x20)[0]
    header_hash = struct.unpack_from("<I", b, 0x160)[0]
    checks = {
        "magic": b[:4] == b"ASAV",
        "kind_revision": 1 <= kind <= 10 and revision == REVISIONS[kind - 1],
        "reserved_zero": b[0x153] == 0 and b[0x16C:HEADER] == bytes(4),
        "header_hash": header_hash == hash_header(b),
        "header_size": struct.unpack_from("<I", b, 0x14)[0] == HEADER,
        "stored_length_in_file": HEADER <= stored <= len(b),
    }
    # Only tests the actual header-following boundary; does not brute-force an offset/codec.
    # A rejected zlib frame does NOT establish encryption or rule out another codec.
    probe = None
    if kind == 1:
        try:
            dec = zlib.decompressobj()
            output = dec.decompress(b[HEADER:stored], MAX_FILE)
            probe = {"status": "accepted" if dec.eof else "incomplete", "decoded_bytes": len(output)}
        except zlib.error as e:
            probe = {"status": "rejected", "error": str(e)}
    return {
        "relative_path": rel,
        "file_bytes": len(b),
        "sha256": hashlib.sha256(b).hexdigest(),
        "kind": kind,
        "revision": revision,
        "display_name": b[0x28:0x128].decode("utf-16-le").split("\0")[0],
        "slot": b[0x128:0x153].split(b"\0")[0].decode("ascii"),
        "timestamp_utc": dt.datetime.fromtimestamp(stamp, dt.timezone.utc).isoformat(),
        "stored_bytes": stored,
        "field_1c_not_world_size": struct.unpack_from("<I", b, 0x1C)[0],
        "header_hash": f"{header_hash:08x}",
        "checks": checks,
        "zlib_at_170": probe,
        "world_expectations": {
            "map_dimensions": None,
            "entity_counts_by_type": None,
            "player_position": None,
            "reason": "Story body not semantically decoded; ASAV header is not a world summary.",
        } if kind == 1 else None,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("live", type=Path)
    ap.add_argument("original", type=Path)
    args = ap.parse_args()
    result = {"audit_utc": dt.datetime.now(dt.timezone.utc).isoformat(), "roots": {}, "differences": []}
    for label, root in (("live", args.live), ("original", args.original)):
        result["roots"][label] = {"path": str(root), "files": [inspect(root, rel) for rel in FILES]}
    for live, original in zip(result["roots"]["live"]["files"], result["roots"]["original"]["files"], strict=True):
        result["differences"].append({
            "relative_path": live["relative_path"],
            "same_complete_file": live["sha256"] == original["sha256"],
            "live_time": live["timestamp_utc"], "original_time": original["timestamp_utc"],
        })
    result["all_headers_accepted"] = all(
        all(f["checks"].values()) for r in result["roots"].values() for f in r["files"]
    )
    print(json.dumps(result, indent=2))
    return 0 if result["all_headers_accepted"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
