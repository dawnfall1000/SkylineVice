"""r54-p5: static binder census for the 33 exactly selected menu passes (and the hand-lowered passes).

Joins the stage side of `prim/startup_sv_binder.rs` without running the title or any Rust binary:
* reflected descriptors from a CPU lower_all report (sv-shader `Lowered::descriptors`, `--report` column),
* the stage header user-data layout (direct table, SRT size, user range) from the extracted sgaProg stages,
and classifies every descriptor with the same rule as `binder::classify`:
  Block(dword, field, class) | Static | Owner(reason) | Refuse(reason).

Usage: py -3.12 -B tools/census/r54_p5_binder_census.py D:/SkylineVice [out.tsv]
"""
import csv
import glob
import os
import re
import struct
import sys

ROOT = sys.argv[1] if len(sys.argv) > 1 else r"D:/SkylineVice"
OUT = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "target/census/r54-p5-binder-census.tsv")
CONTRACTS = os.path.join(ROOT, "target/census/r52-menu-pass-contracts-v7.tsv")
REPORTS = [  # first report that lowered the stage wins
    os.path.join(ROOT, "target/wk-r53-x2/lower-v6.tsv"),
    os.path.join(ROOT, "target/wk-r53-g5/full/report.tsv"),
    os.path.join(ROOT, "target/wk-r53-x2/lower-quad.tsv"),
]
STAGES_DIR = os.path.join(ROOT, "target/shader-cache/r43/in")
FAMILY = {"VS": 0, "PS": 1, "CS": 5}
HAND = [  # startup_sv_pixel_binding::HAND_LOWERED menu entries not in the contracts table
    ("scaleform_shaders_base_text", "SF_Solid", "0:188,1:187"),
]
DIRECT_MARK = 0xFFFFFFFF


def le16(b, o):
    return struct.unpack_from("<H", b, o)[0]


def header_layout(effect, family, ordinal):
    pats = glob.glob(os.path.join(STAGES_DIR, f"*-{family}-{ordinal}-*.sga"))
    manifest = layouts.get((effect, family, ordinal))
    if manifest:
        pats = [os.path.join(STAGES_DIR, manifest)]
    for p in pats:
        f = open(p, "rb").read()
        hl = struct.unpack_from("<I", f, 8)[0]
        h = f[0x10:0x10 + hl]
        rel = lambda field: field + struct.unpack_from("<q", h, field)[0]
        user = rel(0x08)
        spec = rel(0x28)
        direct = rel(user)
        d = {k: le16(h, direct + 2 * k) for k in range(le16(h, user + 0x2C)) if le16(h, direct + 2 * k) != 0xFFFF}
        return dict(user_end=le16(h, spec + 0x16), srt=le16(h, user + 0x2A), direct=d, blob=os.path.basename(p))
    return None


layouts = {}
with open(os.path.join(STAGES_DIR, "manifest.tsv"), newline="") as fh:
    for r in csv.DictReader(fh, delimiter="\t"):
        layouts[(r["effect"], int(r["family"]), int(r["ordinal"]))] = r["blob"]

reflections = {}
for path in reversed(REPORTS):
    if not os.path.exists(path):
        continue
    with open(path, newline="") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            fam = FAMILY.get(r["stage"])
            if fam is None or r["lower"] != "pass":
                continue
            reflections[(r["effect"], fam, int(r["ordinal"]))] = (r["reflection"], os.path.basename(path))


def split_top(s):
    out, depth, cur = [], 0, ""
    for ch in s:
        if ch in "{[(":
            depth += 1
        elif ch in "}])":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    if cur:
        out.append(cur)
    return out


PATH = re.compile(r"^USER\[(\d+)\]((?:\[0x[0-9a-f]+\]|\{0x[0-9a-f]+\})*)\+0x([0-9a-f]+)(\[\])?$")
HOP = re.compile(r"(\[|\{)0x([0-9a-f]+)(\]|\})")


def parse_desc(item):
    # set:binding:Kind:PATH[:detail]; Kind may contain ':' inside braces
    parts, depth, cur = [], 0, ""
    for ch in item:
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        if ch == ":" and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    parts.append(cur)
    s, b, kind, path = parts[0], parts[1], parts[2].strip(), parts[3].strip()
    detail = parts[4].strip() if len(parts) > 4 else "Single"
    return int(s), int(b), kind, path, detail


def classify(kind, path, detail):
    if kind.startswith("Sampler { static_words: Some"):
        return "static", "", "immutable sampler"
    contract = ""
    if detail.startswith("AtomicImageR32Uint") or detail.startswith("TexelStoreChannels"):
        contract = f" + bind check {detail}"
    elif detail != "Single":
        return "owner", "", f"{detail} (global descriptor-bank array; descriptor-table registry)"
    m = PATH.match(path)
    if not m:
        return "refuse", "", f"unparsed path {path}"
    dword, hops, byte, dyn = int(m.group(1)), HOP.findall(m.group(2)), int(m.group(3), 16), m.group(4)
    if dyn:
        return "owner", "", "runtime-indexed without array metadata"
    if hops and int(hops[0][1], 16) == DIRECT_MARK:
        return "refuse", "", "direct descriptor words in user dwords"
    buffer = kind in ("StorageBuffer", "UniformBuffer") or kind.startswith("TexelBuffer")
    image = kind.startswith("SampledImage") or kind.startswith("StorageImage")
    if not hops:
        if byte % 8:
            return "refuse", "", f"byte {byte:#x} not on an 8-byte field"
        if buffer:
            return "block", f"{dword}:{byte // 8}:A|C", "V# in block" + contract
        if image:
            return "block", f"{dword}:{byte // 8}:B|D", "T# in block" + contract
        if kind.startswith("Sampler"):
            return "owner", f"{dword}:{byte // 8}:S#", "S# in block; no engine sampler table: owner sampler"
        return "refuse", "", f"{kind} has no table class"
    if len(hops) == 1 and byte == 0:
        open_, h, _ = hops[0]
        h = int(h, 16)
        if h % 8:
            return "refuse", "", f"hop {h:#x} not on an 8-byte field"
        if open_ == "[" and kind in ("StorageBuffer", "UniformBuffer"):
            return "block", f"{dword}:{h // 8}:F", "address in block"
        if open_ == "{" and buffer:
            return "block", f"{dword}:{h // 8}:A|C", "buffer of V# in block"
    return "owner", "", "pointer chain beyond one pass-table hop"


rows = []
passes = []
with open(CONTRACTS, newline="") as fh:
    for r in csv.DictReader(fh, delimiter="\t"):
        passes.append((r["effect"], r["technique"], r["stages"], r["selector"], r["variation"]))
for effect, tech, stages in HAND:
    if not any(p[0] == effect and p[2] == stages for p in passes):
        passes.append((effect, tech, stages, "", ""))

for effect, tech, stages, selector, variation in passes:
    for st in stages.split(","):
        fam, ordinal = map(int, st.split(":"))
        lay = header_layout(effect, fam, ordinal)
        refl = reflections.get((effect, fam, ordinal))
        base = dict(effect=effect, technique=tech, selector=selector, variation=variation, stage=f"{fam}-{ordinal}")
        if lay:
            vt = [lay["direct"][k] for k in (8, 10) if k in lay["direct"]]
            base.update(user_end=lay["user_end"], srt=f"{lay['direct'].get(1, '-')}+{lay['srt']}", vertex_tables=",".join(map(str, vt)))
        if not refl:
            rows.append({**base, "binding": "-", "status": "refuse", "join": "", "note": "stage not lowered in the r53 reports"})
            continue
        text, report = refl
        m = re.search(r"push=(\d+)d", text)
        base["push_dwords"] = m.group(1) if m else ""
        dm = re.search(r"descriptors=\[(.*)\]$", text)
        items = split_top(dm.group(1)) if dm and dm.group(1) else []
        roots = set()
        if not items:
            rows.append({**base, "binding": "-", "status": "none", "join": "", "note": f"no descriptors ({report})"})
        for item in items:
            s, b, kind, path, detail = parse_desc(item)
            status, join, note = classify(kind, path, detail)
            pm = PATH.match(path)
            if pm and status in ("block", "owner"):
                roots.add(int(pm.group(1)) & ~1)
            rows.append({**base, "binding": f"{s}:{b}", "kind": kind, "path": path, "detail": detail, "status": status, "join": join, "note": note})
        if lay:
            vt = {d for v in (lay["direct"].get(8), lay["direct"].get(10)) if v is not None for d in (v, v + 1)}
            other = [d for d in range(lay["user_end"]) if d not in vt and (d & ~1) not in roots]
            if other:
                rows.append({**base, "binding": "user", "status": "pass-dependent", "join": ",".join(map(str, other)),
                             "note": "user dwords that are neither a descriptor root nor a vertex table: zero only if pass+0x50..0x5B names them, else a value dword (pass+0x56 path, 0009B5AA)"})

cols = ["effect", "technique", "selector", "variation", "stage", "user_end", "srt", "vertex_tables", "push_dwords", "binding", "kind", "path", "detail", "status", "join", "note"]
os.makedirs(os.path.dirname(OUT), exist_ok=True)
with open(OUT, "w", newline="") as fh:
    w = csv.DictWriter(fh, fieldnames=cols, delimiter="\t", extrasaction="ignore", lineterminator="\n")
    w.writeheader()
    for r in rows:
        w.writerow(r)
from collections import Counter
print(len(passes), "passes,", len(rows), "rows ->", OUT)
print(Counter(r["status"] for r in rows))
