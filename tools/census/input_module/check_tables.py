"""Re-derive the tables quoted in docs/engine/ps5-input-module.md from the retail 1.0 ELF.

Usage: py -3.12 tools/census/input_module/check_tables.py [path/to/eboot.elf]
Default path: _decomp/ps5-retail/eboot.elf. GPU-free, read-only. Exits 1 on any mismatch.
"""
import collections
import hashlib
import struct
import sys
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file())
path = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "_decomp/ps5-retail/eboot.elf"
d = path.read_bytes()
sha = hashlib.sha256(d).hexdigest()
if not sha.startswith("8864ed04"):
    sys.exit(f"not the retail 1.0 ELF (sha256 {sha[:16]})")

phoff = struct.unpack_from("<Q", d, 0x20)[0]
phnum = struct.unpack_from("<H", d, 0x38)[0]
segs, dyn = [], None
for i in range(phnum):
    t, _fl, off, va, _pa, fs, _ms, _al = struct.unpack_from("<IIQQQQQQ", d, phoff + i * 56)
    if t in (1, 0x61000010):
        segs.append((va, off, fs))
    if t == 2:
        dyn = (off, fs)


def o(va):
    for v, off, fs in segs:
        if v <= va < v + fs:
            return off + va - v
    raise KeyError(hex(va))


tags = {}
for i in range(0, dyn[1], 16):
    t, v = struct.unpack_from("<qQ", d, dyn[0] + i)
    tags.setdefault(t, v)

# vtables: R_X86_64_RELATIVE addends (the file cells are zero)
RANGES = {"pad_physical": (0x0A3B2B20, 0x0A3B2C20), "pad_base": (0x0A3B2C20, 0x0A3B2D18),
          "keyboard": (0x0A3B2D18, 0x0A3B2D98)}
vt = collections.defaultdict(dict)
ro, n = o(tags[7]), tags[8] // 24
for i in range(n):
    r_off, info, add = struct.unpack_from("<QQq", d, ro + i * 24)
    if info & 0xFFFFFFFF != 8:
        continue
    for name, (a, b) in RANGES.items():
        if a <= r_off < b:
            vt[name][r_off - a] = add

EXPECT = {
    ("pad_physical", 0x18): 0x084123B0, ("pad_physical", 0x38): 0x01685C30,
    ("pad_physical", 0x40): 0x08413730, ("pad_physical", 0x50): 0x08413040,
    ("pad_physical", 0x88): 0x008B8330, ("pad_physical", 0xD8): 0x084135E0,
    ("pad_base", 0x08): 0x084136D0, ("pad_base", 0x20): 0x084135D0,
    ("keyboard", 0x18): 0x08411390, ("keyboard", 0x50): 0x084118C0,
}
bad = 0
for name in RANGES:
    print(name, " ".join(f"{k:X}:{v:08X}" for k, v in sorted(vt[name].items())))
for (name, slot), want in EXPECT.items():
    if vt[name].get(slot) != want:
        print(f"MISMATCH {name}+{slot:#x}: {vt[name].get(slot)} != {want:#x}")
        bad += 1

key = d[o(0x09E632C4):o(0x09E632C4) + 256]
print("hid->vk nonzero", sum(1 for x in key if x),
      " ".join(f"{h:02X}>{key[h]:02X}" for h in (0x04, 0x1E, 0x28, 0x29, 0x2C, 0x3A, 0x4F, 0x52, 0x58)))
bad += key[0x04] != 0x41 or key[0x28] != 0x0D or key[0x3A] != 0x70

print("trigger state table", struct.unpack_from("<9I", d, o(0x09E633C4)))
for va, want in ((0x09C7CBC8, 1 / 255), (0x09C7AE6C, 1 / 127), (0x09C7E6C0, -1.003937),
                 (0x09C7CC08, 0.13), (0x09C7E508, 65535.0)):
    got = struct.unpack_from("<f", d, o(va))[0]
    print(f"{va:08X} {got!r}")
    bad += abs(got - want) > 1e-5 * max(1.0, abs(want))

# button transform at 0841262B: mov eax,[rbp-0A0h] ... mov [rbx+30h],eax
xform = d[o(0x0841262B):o(0x08412660)]
want = bytes.fromhex("8b8560ffffff0fb74b3289c2c1e11083e202c1e20809ca89c125fcff0000"
                     "66c1c008c1e90c81e1000100000fb7c009c809d0894330")
print("button transform bytes", "ok" if xform == want else "MISMATCH")
bad += xform != want

sys.exit(1 if bad else 0)
