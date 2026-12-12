"""Join the two local SGD5 catalogs by effect, named technique and variation."""
import argparse
import csv
import mmap
import struct
from collections import defaultdict
from pathlib import Path


def passes(data, base, hashes=None):
    if data[base:base+4] != b"SGD5":
        raise ValueError(f"no SGD5 at {base:#x}")
    pos = base + 12

    def take(n):
        nonlocal pos
        start = pos
        pos += n
        if pos > len(data):
            raise ValueError(f"short SGD5 at {start:#x}")
        return start

    def word():
        return struct.unpack_from("<I", data, take(4))[0]

    def name():
        size = data[take(1)]
        at = take(size)
        if not size or data[pos-1]:
            raise ValueError(f"bad name at {at:#x}")
        return data[at:pos-1].decode("ascii")

    for _ in range(word() + 1):
        take(word())
    families = []
    for family in range(6):
        stages = []
        for ordinal in range(word()):
            label = name()
            take(1)
            marker = take(word())
            take(152)
            take(word())
            stages.append((f"{family}-{ordinal}", label, (hashes or {}).get(marker, "?")))
        families.append(stages)
    for _ in range(word()):
        effect = name()
        take(4)
        local = []
        for stages in families:
            local.append([None] + [stages[word()] for _ in range(word())])
        take(0x50)
        for stride in (16, 24, 68, 36):
            take(word() * stride)
        techniques = [word() for _ in range(word())]
        count = word()
        rows = take(24 * count)
        take(word() * 4)
        shared = word()
        if shared != 0x80000000:
            take(shared)
        take(word())
        take(word())
        for _ in range(word() & 0xffffff):
            size = word()
            take(4 if size == 0x80000000 else size)
        names = take(word())
        for entry in techniques:
            at = names + (entry & 0x7fff)
            end = data.find(b"\0", at, pos)
            first, variants = (entry >> 15) & 511, entry >> 24
            if end < 0 or first + variants > count or not variants:
                raise ValueError(f"bad technique in {effect}")
            technique = data[at:end].decode("ascii")
            for variation in range(variants):
                ordinal = first + variation
                at = rows + ordinal * 24
                active = [5] if data[at+5] else range(5)
                selected = [local[k][data[at+k]] for k in active if data[at+k]]
                yield (effect, technique, variation), ordinal, selected


def catalog(path, base, hashes=None):
    with path.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        yield from passes(data, base, hashes)


def crosswalk(ps5, xbox, index, output):
    with index.open(encoding="utf-8") as src:
        hashes = {int(r["marker"], 16): r["hash"] for r in csv.DictReader(src, delimiter="\t")}
    with output.open("x", encoding="utf-8", newline="") as dest:
        writer = csv.writer(dest, delimiter="\t", lineterminator="\n")
        writer.writerow(["member", "effect", "technique", "variation", "xbox_pass", "xbox_ids", "xbox_names",
                         "hashes", "ps5_pass", "ps5_ids", "ps5_names"])
        # These are separate catalog namespaces. Stage ordinals restart at zero.
        for member, pbase, xbase in (("base", 0x40000, 0x9000), ("init", 0xe980000, 0x10287000)):
            lookup = defaultdict(list)
            for key, ordinal, stages in catalog(ps5, pbase):
                lookup[key].append((ordinal, stages))
            for key, ordinal, stages in catalog(xbox, xbase, hashes):
                for other, ps in lookup.get(key, [("", [])]):
                    writer.writerow([member, *key, ordinal, *(",".join(s[i] for s in stages) for i in range(3)),
                                     other, *(",".join(s[i] for s in ps) for i in range(2))])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("ps5", "xbox", "index", "output"):
        p.add_argument(arg, type=Path)
    args = p.parse_args()
    crosswalk(args.ps5, args.xbox, args.index, args.output)
