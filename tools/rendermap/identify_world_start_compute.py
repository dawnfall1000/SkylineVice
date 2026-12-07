"""Verify the two x1-long InstanceCulling source identities from local bytes.

Offline evidence only. AnyPS5 cache artifacts are neither exported nor used by
SkylineVice at runtime. Requires Python 3.14 for the local journal's zstd frames.
"""

import argparse
from compression import zstd
from hashlib import sha256
from pathlib import Path
import struct


# Program address and word count from x1-long title.log; stage spans are
# relative to the mode-one FXDB at shaders.rpf+0x40000.
PROGRAMS = (
    (0x1064F96400, 449338, 634, "Slod", 18, 0x1D63F69627D8044A, 0x92D210A, 13728,
     "494e80b283c2a406c55718b93673b6ae", "f5742ee5cfa3fefcd2bdcdc6d50b378f",
     "3b50a96055a758988548b313dd46f4d66da844275ae1582a73e74ea35518b64e"),
    (0x1064F5D600, 549570, 619, "Prop", 0, 0xB1CB6DC5CF83A872, 0x9296D67, 21648,
     "b144ae4cedd3f9629f74ae2a41feaae0", "01b6ef506a96b67a812c702aad059561",
     "e253fa7292aa7d108dd077a63e349dc9ff8119cace16a2afa6c71f80a1009bcd"),
)
CACHE_HEADER = struct.Struct("<IIQQQQQ")
SOURCE_VERSION = 0x0DA464284ACEA5B3
FXDB_BASE = 0x40000
SPIRV_MAGIC = 0x07230203
MASK = (1 << 64) - 1


def require(value, message):
    if not value:
        raise ValueError(message)


def spv_digest(data, seed):
    """The provider's persisted SharedSpirv content hash, not a title key."""
    words = len(data) // 4
    factor = 0x9E3779B97F4A7C15
    mix = 0xFF51AFD7ED558CCD
    value = seed ^ ((words * factor) & MASK)
    even = words // 2 * 8
    for (chunk,) in struct.iter_unpack("<Q", memoryview(data)[:even]):
        chunk = (chunk * mix) & MASK
        value = ((value ^ chunk ^ (chunk >> 32)) * factor) & MASK
        value = ((value << 27) & MASK) | (value >> 37)
    if even != len(data):
        chunk = ((struct.unpack_from("<I", data, even)[0] ^ (1 << 63)) * mix) & MASK
        value = ((value ^ chunk ^ (chunk >> 32)) * factor) & MASK
        value = ((value << 27) & MASK) | (value >> 37)
    value = ((value ^ (value >> 33)) * mix) & MASK
    value = ((value ^ (value >> 33)) * 0xC4CEB9FE1A85EC53) & MASK
    return value ^ (value >> 33)


def cache_entry(directory, stem):
    raw = (directory / (stem + ".bin")).read_bytes()
    magic, version, source, key_size, payload_size, _, _ = CACHE_HEADER.unpack_from(raw)
    require((magic, version, source) == (0x43535041, 98, SOURCE_VERSION), "unexpected provider cache version")
    key_end = CACHE_HEADER.size + key_size
    payload_at = (key_end + 7) & ~7
    require(payload_at + payload_size == len(raw) and not any(raw[key_end:payload_at]), "invalid cache extents")
    return raw[CACHE_HEADER.size:key_end], raw[payload_at:]


def base_source(cache_key):
    require(cache_key.startswith(b"APSC") and cache_key[17:21] != b"PLAN", "not a base compiled artifact")
    fields, = struct.unpack_from("<Q", cache_key, 17)
    abi, stage, code_words, _ = struct.unpack_from("<QQQQ", cache_key, 25)
    offset = 25 + fields * 8
    words, = struct.unpack_from("<Q", cache_key, offset)
    offset += 8
    require(abi == 14 and stage == 0 and 0 < words == code_words and offset + words * 4 <= len(cache_key),
            "unexpected compute source extent")
    return cache_key[offset:offset + words * 4]


def modules(path, sizes):
    raw = path.read_bytes()
    require(struct.unpack_from("<IIIIQ", raw) == (0x4C4A5041, 19, 14, 0, SOURCE_VERSION), "unexpected journal header")
    index = {size: [] for size in sizes}
    cursor = 32
    while cursor < len(raw):
        kind, reserved, length, _ = struct.unpack_from("<IIQQ", raw, cursor)
        start = cursor + 24
        end = start + length
        require(reserved == 0 and end <= len(raw), "invalid journal extent")
        cursor = (end + 7) & ~7
        if kind != 1:
            continue
        _, _, stage, uncompressed = struct.unpack_from("<QQII", raw, start)
        if stage != 0 or uncompressed < min(sizes) * 4 + 12:
            continue
        module = zstd.decompress(raw[start + 24:end])
        abi, words, magic = struct.unpack_from("<IQI", module)
        require(len(module) == uncompressed and abi == 14 and magic == SPIRV_MAGIC, "invalid journal module")
        if words in index:
            index[words].append(sha256(module[12:12 + 4 * words]).hexdigest())
    return index


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, required=True, help="versioned cache directory containing pipelines.journal")
    parser.add_argument("--shaders-rpf", type=Path, required=True)
    args = parser.parse_args()
    journal = modules(args.cache / "pipelines.journal", {p[1] for p in PROGRAMS})
    with args.shaders_rpf.open("rb") as rpf:
        for program, count, ordinal, technique, fx_pass, fx_key, code, size, specialized, base, expected in PROGRAMS:
            specialized_key, specialized_spv = cache_entry(args.cache, specialized)
            digest = sha256(specialized_spv).hexdigest()
            require(len(specialized_spv) == count * 4 and journal[count] == [digest], "specialized module does not uniquely match journal")
            require(specialized_key.startswith(b"specialized-spirv"), "not a specialized module")
            wanted = struct.unpack_from("<QQ", specialized_key, 17)
            base_key, base_payload = cache_entry(args.cache, base)
            abi, words, magic = struct.unpack_from("<IQI", base_payload)
            base_spv = base_payload[12:12 + words * 4]
            require(abi == 14 and magic == SPIRV_MAGIC and len(base_spv) == words * 4, "bad base SPIR-V extent")
            found = tuple(spv_digest(base_spv, seed) for seed in (0x5EED5A1D00000001, 0x5EED5A1D00000002))
            require(found == wanted, "base content digest mismatch")
            rpf.seek(FXDB_BASE + code - 0x130 - 16)
            tag, header_bytes, code_bytes = struct.unpack("<8sII", rpf.read(16))
            require((tag, header_bytes, code_bytes) == (b"sgaProg\0", 0x130, size), "wrong mounted wrapper")
            header = rpf.read(header_bytes)
            source = rpf.read(code_bytes)
            mounted_key, = struct.unpack("<Q", rpf.read(8))
            require(mounted_key == fx_key and source == base_source(base_key) and sha256(source).hexdigest() == expected, "mounted stage mismatch")
            shader_regs = 0x20 + struct.unpack_from("<q", header, 0x20)[0]
            regs = dict(struct.iter_unpack("<II", header[shader_regs:shader_regs + 8 * header[0x5c]]))
            group = tuple(regs[n] & 0xFFFF for n in (0x207, 0x208, 0x209))
            require(group == (64, 1, 1), "unexpected original workgroup")
            print(f"{program:#x} {count} words: InstanceCulling/{technique}:0 pass={fx_pass} "
                  f"stage=5-{ordinal} FXDB-key={mounted_key:016x} group={group} source-sha256={expected}")


if __name__ == "__main__":
    main()
