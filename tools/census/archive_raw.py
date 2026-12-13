"""Independent raw PS5 SGD5 inventory. Return metadata only, without stage payloads."""
import hashlib
import struct

if __package__:
    from .r30_w4_programs import Cursor
else:
    from r30_w4_programs import Cursor


MEMBERS = {"main": (0x40000, 0xE900DBF), "init": (0xE980000, 0x1A433C)}
# Opaque regions in the mounted retail RPF. A different layout needs review
# even when the new data has neither an SGD5 nor a program signature.
OPAQUE = {
    "prefix": (0, 0x280, "93a3a2d94c8a16bd92675409a5bafe609ef943d73676f74f4cfba4de0ca1ee9f"),
    "suffix": (0xEB24340, 0x70, "c74b66178fa5b333fc3980d7996c9a73e82902e85f7842b533558d78c9ff0f70"),
}


def partition_archive(data, members=MEMBERS, opaque=OPAQUE):
    """Partition the file into parsed members, pinned opaque regions and zero fill."""
    regions = [(base, size, name, None) for name, (base, size) in members.items()]
    regions.extend((base, size, name, digest) for name, (base, size, digest) in opaque.items())
    cursor = 0
    result = []
    for base, size, name, digest in sorted(regions):
        end = base + size
        if base < cursor or size <= 0 or end > len(data):
            raise ValueError(f"invalid or overlapping archive region {name} at {base:#x}")
        if base > cursor:
            if data.count(b"\0", cursor, base) != base - cursor:
                raise ValueError(f"unclassified bytes in archive gap [{cursor:#x}, {base:#x})")
            result.append(dict(kind="zero", start=cursor, length=base - cursor))
        region = dict(name=name, start=base, length=size, kind="member")
        if digest is not None:
            if hashlib.sha256(memoryview(data)[base:end]).hexdigest() != digest:
                raise ValueError(f"changed opaque archive region {name}")
            region.update(kind="opaque", sha256=digest)
        result.append(region)
        cursor = end
    if cursor != len(data):
        raise ValueError(f"unclassified archive tail at {cursor:#x}")
    return result


PROGRAM = b"sgaProg\0"
REFERENCE = 0x80000000


class _Reader(Cursor):
    """Keep offsets member-relative and never allow a table to cross a member."""

    def __init__(self, data, base, size):
        if base < 0 or size < 0 or base + size > len(data):
            raise ValueError(f"short SGD5 member at {base:#x}, expected {size:#x} bytes")
        super().__init__(data, 0)
        self.base = base
        self.size = size

    def skip(self, count):
        start = self.at
        if count < 0 or start + count > self.size:
            raise ValueError(f"field +{start:#x} length {count:#x} exceeds member {self.size:#x}")
        self.at += count
        return start

    def get(self, n):
        start = self.base + self.skip(n)
        return self.data[start:start + n]

    def name(self):
        start = self.at
        raw = self.get(self.get(1)[0])
        if len(raw) < 2 or raw[-1] or b"\0" in raw[:-1] or not raw.isascii():
            raise ValueError(f"invalid record name at +{start:#x}")
        return raw[:-1].decode("ascii")


def _semantics(raw):
    if raw and (len(raw) < 8 or 8 + 24 * struct.unpack_from("<H", raw)[0] > len(raw)):
        raise ValueError("truncated semantic declaration table")


def _stage(r):
    name = r.name()
    r.skip(1)  # Keep the stage ordinal even when the adapter skips its flags.
    length = r.u32()
    start = r.skip(length)
    at = r.base + start
    if length < 16 or r.data[at:at + 8] != PROGRAM:
        raise ValueError(f"bad sgaProg wrapper at +{start:#x}")
    header, code = struct.unpack_from("<II", r.data, at + 8)
    if header < 0x60 or not code or code % 4 or 16 + header + code != length:
        raise ValueError(f"invalid sgaProg extents at +{start:#x}")
    if (r.data[at + 16:at + 24] != b"1234\x18\0\0\0"
            or struct.unpack_from("<II", r.data, at + 0x50) != (header, code)):
        raise ValueError(f"inconsistent sgaProg header at +{start:#x}")
    key, = struct.unpack("<Q", r.get(8))
    r.skip(0x90)
    r.skip(r.u32())
    return name, key, start, length


def _effect(r, families, side, shared):
    r.skip(4)  # CPU allocation size
    local = []
    for family, count in enumerate(families):
        indices = []
        for ordinal, in struct.iter_unpack("<I", r.array(4)):
            if ordinal >= count:
                raise ValueError(f"stage {family}-{ordinal} outside family of {count}")
            indices.append(f"{family}-{ordinal}")
        local.append(indices)
    r.skip(0x50)
    for stride in (0x10, 0x18, 0x44, 0x24):
        r.skip(stride * r.u32())
    techniques = r.array(4)
    count = r.u32()
    first_record = r.skip(count * 24)
    r.skip(4 * r.u32())
    length = r.u32()
    if length == REFERENCE:
        if not shared:
            raise ValueError("missing shared semantic table")
    else:
        _semantics(r.get(length))
    _semantics(r.sized())
    r.skip(r.u32())  # parameters
    for _ in range(r.u32() & 0xFFFFFF):
        length = r.u32()
        if length == REFERENCE:
            key = r.u32()
            if key not in side:
                raise ValueError(f"unresolved side record {key:#x}")
        else:
            r.skip(length)
    names = r.sized()
    seen = set()
    next_pass = 0
    for technique, (word,) in enumerate(struct.iter_unpack("<I", techniques)):
        offset, first, variants = word & 0x7FFF, (word >> 15) & 511, word >> 24
        end = names.find(b"\0", offset)
        if end <= offset:
            raise ValueError(f"technique {technique} invalid name offset {offset:#x}")
        name = names[offset:end].decode("ascii")
        if name.lower() in seen:
            raise ValueError(f"duplicate technique {name!r}")
        seen.add(name.lower())
        if not variants or first != next_pass or first + variants > count:
            raise ValueError(f"technique {technique} {name!r} invalid pass range "
                             f"{first}+{variants}, expected start {next_pass} of {count}")
        next_pass = first + variants
        for variation in range(variants):
            ordinal = first + variation
            record = first_record + ordinal * 24
            selected = []
            # Retain all six raw selectors even if readiness cannot lower the pass.
            for family, table in enumerate(local):
                selector = r.data[r.base + record + family]
                if selector > len(table):
                    raise ValueError(f"pass {ordinal} family {family} selector {selector} "
                                     f"exceeds {len(table)} local stages")
                if selector:
                    selected.append(table[selector - 1])
            yield ordinal, (technique, name, variation, ",".join(selected) or "-", record)
    if next_pass != count:
        raise ValueError(f"techniques cover {next_pass} of {count} passes")


def _member(data, base, size):
    r = _Reader(data, base, size)
    context = "header"
    try:
        if r.get(4) != b"SGD5":
            raise ValueError("missing SGD5")
        r.skip(8)
        side = {}
        for _ in range(r.u32()):
            record = r.sized()
            if len(record) < 20:
                raise ValueError("short side record")
            key, = struct.unpack_from("<I", record, 16)
            if side.setdefault(key, record) != record:
                raise ValueError(f"conflicting duplicate side record {key:#x}")
        shared = r.sized()
        _semantics(shared)
        stages, families = {}, []
        for family in range(6):
            count = r.u32()
            families.append(count)
            for ordinal in range(count):
                key = f"{family}-{ordinal}"
                context = f"stage {key}"
                stages[key] = _stage(r)
        context = "effect table"
        effects = r.u32()
        passes, seen = {}, set()
        for effect in range(effects):
            context = f"effect {effect}"
            name = r.name()
            context += f" {name!r}"
            if name.lower() in seen:
                raise ValueError("duplicate effect")
            seen.add(name.lower())
            for ordinal, row in _effect(r, families, side, shared):
                passes[effect, ordinal] = (name, *row)
        if r.get(5) != b"\x01\0\0\0\0" or r.at != size:
            raise ValueError("unexpected FXDB trailer or unparsed bytes")
        return {"stages": stages, "passes": passes, "effects": effects}
    except ValueError as exc:
        raise ValueError(f"SGD5 at {base:#x} {context} near +{r.at:#x}: {exc}") from exc


def _check_markers(data, marker, expected):
    remaining = set(expected)
    at = data.find(marker)
    while at >= 0:
        if at not in remaining:
            raise ValueError(f"unaccounted {marker!r} at archive offset {at:#x}")
        remaining.remove(at)
        at = data.find(marker, at + 1)
    if remaining:
        raise ValueError(f"missing {marker!r} at archive offset {min(remaining):#x}")


def read_archive(data: bytes) -> dict:
    """Account for every SGD5 directory and sgaProg wrapper in shaders.rpf."""
    _check_markers(data, b"SGD5", (base for base, _ in MEMBERS.values()))
    archive = {}
    wrappers = set()
    for name, (base, size) in MEMBERS.items():
        member = archive[name] = _member(data, base, size)
        for _, _, start, _ in member["stages"].values():
            if base + start in wrappers:
                raise ValueError(f"duplicate sgaProg offset {base + start:#x}")
            wrappers.add(base + start)
    _check_markers(data, PROGRAM, wrappers)
    return archive
