"""Census of visible RAGE sgaProg records in the PS5 shaders.rpf. Metadata only."""

import argparse
from collections import Counter
import hashlib
import json
import mmap
from pathlib import Path
import re
import struct


MAGIC = b"1234\x18\x00\x00\x00"
STAGES = ("Cs", "Ps", "Gs", "Hs", "GsFront", "HsFront", "GsBack", "HsBack", "Fs")
SOURCE_TAG = re.compile(r"(CS|PS|VS|GS|HS|DS|MS|MSNC|MSR|MST|MSTS|AS|FS)_", re.I)


def require(test, message):
    if not test:
        raise ValueError(message)


def read_name(data, marker):
    # One-byte inclusive length, printable name and NUL, then a tag and u32 size.
    end = marker - 6
    require(data[end] == 0, "missing source name terminator")
    start = data.rfind(b"\x00", max(0, end - 256), end) + 1
    name = data[start + 1 : end]
    require(name and data[start] == len(name) + 1, "invalid source name length")
    require(all(32 <= c < 127 for c in name), "non-printable source name")
    return name.decode("ascii")


def read_record(data, marker):
    require(marker >= 7 and data[marker : marker + 8] == b"sgaProg\x00", "bad wrapper")
    h = marker + 16
    require(data[h : h + 8] == MAGIC, "bad Shader magic or version")
    hsize, size = struct.unpack_from("<II", data, marker + 8)
    require((hsize, size) == struct.unpack_from("<II", data, h + 0x40), "size copies differ")
    require(hsize >= 0x60 and size > 0 and size % 4 == 0, "bad extent")
    end = h + hsize
    require(end + size <= len(data), "out-of-archive extent")
    require(struct.unpack_from("<I", data, marker - 4)[0] == 16 + hsize + size, "bad outer size")
    require(struct.unpack_from("<Q", data, h + 0x10)[0] == 0, "unexpected linked code pointer")

    def relative(field, count):
        field += h
        offset = struct.unpack_from("<q", data, field)[0]
        if not offset:
            require(count == 0, "missing required header pointer")
            return None
        pos = field + offset
        require(h + 0x60 <= pos <= pos + count <= end, "array outside shader header")
        return pos

    def registers(field, count):
        start = relative(field, count * 8)
        if not count:
            return []
        return list(struct.iter_unpack("<II", data[start : start + count * 8]))

    def register_value(pairs, offset):
        values = [value for key, value in pairs if key == offset]
        require(len(values) == 1, f"expected one register {offset:#x}, found {len(values)}")
        return values[0]

    special_size, type_id, ncx, nsh = struct.unpack_from("<HBBB", data, h + 0x58)
    require(type_id < len(STAGES) and special_size == 48, "unknown type or specials layout")
    stage = STAGES[type_id]
    specials = relative(0x28, special_size)
    cx = registers(0x18, ncx)
    sh = registers(0x20, nsh)
    target = struct.unpack_from("<I", data, h + 0x4c)[0]
    name = read_name(data, marker)
    tag = SOURCE_TAG.match(name.rsplit(":", 1)[-1])
    record = {
        "marker": hex(marker),
        "name": name,
        "source_tag": tag[1].upper() if tag else "other",
        "type": stage,
        "target": target,
        "payload_start": hex(end),
        "payload_bytes": size,
        "payload_sha256": hashlib.sha256(data[end : end + size]).hexdigest(),
        "wave": None,
    }
    if stage == "Cs":
        modifier = struct.unpack_from("<I", data, specials + 16)[0]
        record.update(wave=32 if modifier & (1 << 15) else 64,
                      dispatch_modifier=hex(modifier), modifier_offset=hex(specials + 16))
        sizes = [register_value(sh, reg) & 0xffff for reg in (0x207, 0x208, 0x209)]
        require(all(sizes), "zero full workgroup dimension")
        record["group"] = sizes
    elif stage == "Ps":
        record["wave"] = 32 if register_value(cx, 0x1b6) & (1 << 15) else 64
    elif stage in ("Gs", "GsFront", "GsBack", "Hs", "HsFront", "HsBack"):
        offset, stages_en = struct.unpack_from("<II", data, specials + 8)
        require(offset == 0x2d5, "unexpected stage-enable register")
        bit = 22 if stage.startswith("Gs") else 21
        record["wave"] = 32 if stages_en & (1 << bit) else 64
    return record


def census(data):
    stages = Counter()
    targets = Counter()
    groups = Counter()
    tags = Counter()
    threads = Counter()
    names = set()
    payloads = set()
    collectors = []
    headers = set()
    previous_end = 0
    for match in re.finditer(b"sgaProg", data):
        marker = match.start()
        try:
            require(marker >= previous_end, "overlap with earlier declared payload")
            r = read_record(data, marker)
        except (ValueError, struct.error) as error:
            raise ValueError(f"{marker:#x}: {error}") from error
        headers.add(marker + 16)
        previous_end = int(r["payload_start"], 16) + r["payload_bytes"]
        width = r["wave"] or "unknown"
        stages[(r["type"], width)] += 1
        targets[r["target"]] += 1
        tags[(r["type"], r["source_tag"])] += 1
        names.add(r["name"])
        payloads.add(r["payload_sha256"])
        if r["type"] == "Cs":
            x, y, z = r["group"]
            groups[(x, y, z, width)] += 1
            threads[x*y*z] += 1
        if "CollectTriangles" in r["name"]:
            collectors.append(r)
    standalone = {m.start() for m in re.finditer(MAGIC, data)}
    require(headers and headers == standalone, "literal header census differs from wrapper census")

    def width_counts(counts, prefix):
        return {str(w): counts[(*prefix, w)] for w in (32, 64, "unknown")}

    return {
        "archive_sha256": hashlib.sha256(data).hexdigest(),
        "archive_bytes": len(data),
        "records": len(headers),
        "distinct_names": len(names),
        "distinct_declared_payloads": len(payloads),
        "header_targets": dict(sorted(targets.items())),
        "stage_wave": {s: width_counts(stages, (s,)) for s in STAGES if any(k[0] == s for k in stages)},
        "source_tags_by_binary_type": {
            s: {tag: n for (stage, tag), n in sorted(tags.items()) if stage == s}
            for s in STAGES if any(k[0] == s for k in stages)
        },
        "compute_group_wave": {
            f"{x}x{y}x{z}": width_counts(groups, (x, y, z))
            for x, y, z in sorted({k[:3] for k in groups})
        },
        "compute_threads_per_group": dict(sorted(threads.items())),
        "collectors": collectors,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    with args.archive.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        print(json.dumps(census(data), indent=2))
