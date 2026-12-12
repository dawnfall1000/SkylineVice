"""Index local Scarlett shader metadata and join Vodka creation keys to draw evidence."""
import argparse
import csv
import mmap
import re
import struct
import zlib
from collections import defaultdict
from pathlib import Path

from blake3 import blake3


def records(data):
    pos = 0
    while (pos := data.find(b"\xe7\xdc\x0d\x00", pos)) >= 0:
        at = pos
        pos += 4
        if at < 7 or at + 12 > len(data):
            continue
        length, _, repeat, size = struct.unpack_from("<4I", data, at - 4)
        if length != repeat or not 12 <= length <= 64 << 20 or not 0 < size <= 64 << 20:
            continue
        if at + length > len(data):
            raise ValueError(f"short SGD5 record at {at:#x}")
        end = at - 6
        name = ""
        if not data[end]:
            for start in range(max(0, end - 255), end):
                if data[start] == end - start and all(33 <= c <= 126 for c in data[start+1:end]):
                    name = data[start+1:end].decode("ascii")
                    break
        decoder = zlib.decompressobj(-15)
        blob = decoder.decompress(data[at+12:at+length], size + 1)
        if len(blob) != size or not decoder.eof:
            raise ValueError(f"invalid SGD5 stream at {at:#x}")
        yield blake3(blob).hexdigest()[:16], name, hex(at), hex(data[at-5]), size
        pos = at + length


def index(archive, output):
    with archive.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data, \
            output.open("x", encoding="utf-8", newline="") as dest:
        writer = csv.writer(dest, delimiter="\t", lineterminator="\n")
        writer.writerow(["hash", "name", "marker", "kind", "bytes"])
        writer.writerows(records(data))


def warm_entries(path):
    data = path.read_bytes()
    if data[:8] != b"VICMAN01" or len(data) < 40 or (len(data) - 40) % 32:
        raise ValueError("invalid warm manifest")
    return {key.hex(): blob.hex() for key, blob in struct.iter_unpack("16s16s", data[40:])}


def cache_names(path):
    with path.open("rb") as src:
        if src.read(8) != b"VICPSHD1":
            raise ValueError("invalid shader cache")
        while length := src.read(4):
            size, = struct.unpack("<I", length)
            if not 0 < size <= 64 << 20:
                raise ValueError("invalid shader size")
            blob = src.read(size)
            if len(blob) != size:
                raise ValueError("short shader")
            labels = re.findall(rb"[A-Za-z0-9_]+_Wrapped\x00", blob)
            if len(labels) == 1:
                yield blake3(blob).hexdigest()[:16], labels[0][:-1].decode("ascii")


def classify(options, builder, labels):
    if builder == "true":
        return "structure_builder", ""
    if not options:
        if labels in (["vertex=VS_Clear_f05fef9c_Wrapped", "pixel=PS_Clear_f05fef9c_Wrapped"],
                      ["vertex=VS_Clear_f05fef9c_Wrapped", "pixel=PS_ClearMulti4_f05fef9c_Wrapped"]):
            return "embedded_clear", ""
        return "unmatched", ""
    groups = {item.split("/", 1)[0] + ":" + item.rsplit(":", 1)[1] for item in options}
    status = "single_pass" if len(options) == 1 else "shared_stages" if len(groups) == 1 else "ambiguous_stages"
    return status, "|".join(sorted(groups))


def join(index_file, trace, drawn, output, passes=None, manifest=None, shader_list=None, compact=False, cache=None):
    blobs = warm_entries(manifest) if manifest else {}
    uses = defaultdict(set)
    kinds = defaultdict(set)
    candidates = defaultdict(set)
    if passes:
        with passes.open(encoding="utf-8") as src:
            for row in csv.DictReader(src, delimiter="\t"):
                if not row["ps5_pass"] or not row["hashes"] or "?" in row["hashes"]:
                    continue
                signature = tuple(sorted(row["hashes"].split(",")))
                candidates[signature].add(
                    f'{row["member"]}/{row["effect"]}/{row["technique"]}/{row["variation"]}'
                    f'@{row["ps5_pass"]}:{row["ps5_ids"]}'
                )
    names = defaultdict(set)
    with index_file.open(encoding="utf-8") as src:
        for row in csv.DictReader(src, delimiter="\t"):
            if row["name"]:
                names[row["hash"]].add(row["name"])
    if cache:
        for digest, label in cache_names(cache):
            if digest not in names:
                names[digest].add(label)
    bound = set(drawn.read_text().splitlines()) if drawn else set()
    seen, matched, shaders = set(), set(), set()
    with trace.open(encoding="utf-8") as src, output.open("x", encoding="utf-8", newline="") as dest:
        writer = csv.writer(dest, delimiter="\t", lineterminator="\n")
        writer.writerow(["key", "draw_observed", "builder", "stages", "names", "state_hash" if compact else "state", "ps5_candidates", "warm_blob", "classification", "ps5_stage_sets"])
        for line in src:
            key, builder, stages, state = line.rstrip("\r\n").split("\t", 3)
            # Vodka make::key_of hashes each stage/hash pair followed by GraphicsState::describe.
            payload = stages.replace("=", "").replace(",", "") + state
            if blake3(payload.encode()).hexdigest()[:32] != key:
                raise ValueError(f"pipeline key mismatch at {key}")
            if key in seen:
                continue
            seen.add(key)
            labels, signature = [], []
            for item in filter(None, stages.split(",")):
                stage, digest = item.split("=")
                signature.append(digest)
                uses[digest].add(key)
                kinds[digest].add(stage)
                shaders.add(digest)
                if digest in names:
                    matched.add(digest)
                labels.append(stage + "=" + "|".join(sorted(names.get(digest, ["?"]))))
            options = candidates.get(tuple(sorted(signature)), ())
            status, groups = classify(options, builder, labels)
            if compact:
                state = blake3(state.encode()).hexdigest()[:32] if state else ""
            writer.writerow([key, int(key in bound) if drawn else "", builder, stages, ",".join(labels), state,
                             "|".join(sorted(options)), blobs.get(key, ""), status, groups])
    if shader_list:
        with shader_list.open("x", encoding="utf-8", newline="") as out:
            writer = csv.writer(out, delimiter="\t", lineterminator="\n")
            writer.writerow(["hash", "stages", "names", "pipeline_keys", "draw_keys", "warm_keys"])
            for digest, keys in sorted(uses.items()):
                writer.writerow([digest, ",".join(sorted(kinds[digest])), "|".join(sorted(names[digest])),
                                 len(keys), len(keys & bound) if drawn else "", len(keys & blobs.keys()) if manifest else ""])
    print(f"{len(seen & blobs.keys())} warm manifest matches")
    print(f"{len(seen)} keys, {len(seen & bound)} draw matches, {len(matched)}/{len(shaders)} named shaders")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("index", type=Path)
    p.add_argument("--archive", type=Path)
    p.add_argument("--trace", type=Path)
    p.add_argument("--passes", type=Path)
    p.add_argument("--drawn", type=Path)
    p.add_argument("--cache", type=Path)
    p.add_argument("--manifest", type=Path)
    p.add_argument("--shader-list", type=Path)
    p.add_argument("--compact", action="store_true")
    p.add_argument("--output", type=Path)
    args = p.parse_args()
    if args.archive:
        index(args.archive, args.index)
    if args.trace and args.output:
        join(args.index, args.trace, args.drawn, args.output, args.passes,
             args.manifest, args.shader_list, args.compact, args.cache)
    elif args.trace or args.output or args.drawn or not args.archive:
        p.error("provide --archive or both --trace and --output")
