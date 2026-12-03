#!/usr/bin/env python3
"""Parse an r25 witness boot log into a TSV keyed by (pkg, site_elf).

Reads every ``R25W pkg=.. site=.. tag=.. k=v ...`` line written by
``tools/boot/r25-witness.cdb`` (CDB stdout, ``<log>``) and by the native owners
under ``SKYLINEVICE_TRACE_WITNESS=1`` (stderr, ``<log>.err``), plus the
``R25W_NOT_ARMED`` lines. Joins them with the generator manifest (to report
armed sites that never fired) and with the r24 gate tables (to say which open
gate each value answers).

Usage:
  py -3.12 -I tools/boot/r25_witness_parse.py D:/SkylineVice/target/ps5-menu-r25-witness.log \
      [--err <log>.err] [--manifest tools/boot/r25-witness-manifest.tsv] \
      [--gates "D:/SkylineVice/target/census/r24-gates-g*.tsv"] \
      [--elf D:/SkylineVice/_decomp/ps5-retail/eboot.elf] \
      [--out D:/SkylineVice/target/census/r25-witness-values.tsv]

Output columns: pkg, site_elf, tag, status, lines, tids, first, distinct,
unreadable, call_site, r24_open_rows, r24_kinds, r24_note.
status: observed | armed-silent | not-armed | native | native-silent.
Silence does not prove a site is unreachable; check how far the boot got.
"""
from __future__ import annotations

import argparse
import csv
import glob
import re
import struct
import sys
from collections import OrderedDict, defaultdict
from pathlib import Path

LINE = re.compile(r"^\s*R25W\s+pkg=(\S+)\s+site=([0-9A-Fa-f]{8})\s+tag=(\S+)(.*)$")
NOT_ARMED = re.compile(r"^\s*R25W_NOT_ARMED\s+pkg=(\S+)\s+site=([0-9A-Fa-f]{8})\s+tag=(\S+)(.*)$")
ARMED = re.compile(r"^\s*R25W_WITNESS_ARMED\s*$")
STATE = re.compile(r"[0-9A-Fa-f]{1,8}")
FIELD = re.compile(r"(\w+)=(\S*)")
HEX8 = re.compile(r"\b(?:0x)?([0-9A-Fa-f]{8})\b")
# Fields that identify a value (others are context such as tid/hit).
CONTEXT = {"tid", "hit", "src", "at"}


def parse_fields(rest: str) -> "OrderedDict[str, str]":
    out: OrderedDict[str, str] = OrderedDict()
    rest = rest.strip()
    # 'key=' (native pipeline keys) swallows the rest of the line.
    m = re.search(r"(?:^|\s)key=(.*)$", rest)
    if m:
        out_key = m.group(1).strip()
        rest = rest[:m.start()]
    else:
        out_key = None
    for k, v in FIELD.findall(rest):
        out[k] = v.replace("`", "")
    if out_key is not None:
        out["key"] = out_key
    for k in list(out):
        if k.endswith("_f32"):
            try:
                out[k[:-4] + "_float"] = repr(struct.unpack("<f", struct.pack("<I", int(out[k], 16) & 0xFFFFFFFF))[0])
            except ValueError:
                pass
    return out


class Elf:
    def __init__(self, path: Path):
        self.b = path.read_bytes()
        phoff, = struct.unpack_from("<Q", self.b, 0x20)
        ent, num = struct.unpack_from("<HH", self.b, 0x36)
        self.segs = []
        for i in range(num):
            t, fl, off, va, pa, fsz, msz, al = struct.unpack_from("<IIQQQQQQ", self.b, phoff + i * ent)
            if t == 1:
                self.segs.append((va, off, fsz))

    def read(self, va: int, n: int):
        for v, o, fs in self.segs:
            if v <= va and va + n <= v + fs:
                return self.b[o + va - v:o + va - v + n]
        return None


def call_site_of(elf: Elf | None, ret: int) -> str:
    """Map a return word to the call instruction that pushed it (direct or common indirect forms)."""
    if elf is None or ret == 0:
        return ""
    for back, ok in ((5, lambda b: b[0] == 0xE8),
                     (6, lambda b: b[0] == 0xFF and b[1] in (0x15, 0x90, 0x91, 0x92, 0x93, 0x95, 0x96, 0x97)),
                     (7, lambda b: b[0] == 0x41 and b[1] == 0xFF and 0x90 <= b[2] <= 0x97),
                     (3, lambda b: b[0] == 0xFF and 0x50 <= b[1] <= 0x57),
                     (4, lambda b: b[0] == 0x41 and b[1] == 0xFF and 0x50 <= b[2] <= 0x57),
                     (2, lambda b: b[0] == 0xFF and (0xD0 <= b[1] <= 0xD7 or 0x10 <= b[1] <= 0x17)),
                     (3, lambda b: b[0] == 0x41 and b[1] == 0xFF and 0xD0 <= b[2] <= 0xD7)):
        b = elf.read(ret - back, back)
        if b and ok(b):
            return f"{ret - back:08X}"
    return ""


def load_gates(pattern: str):
    """(pkg, site) -> list of open r24 rows."""
    csv.field_size_limit(1 << 30)
    rows = defaultdict(list)
    for path in sorted(glob.glob(pattern)):
        if re.search(r"r24-gates-g12\.tsv$", path):
            continue  # census-completeness table, not a witness source
        with open(path, encoding="utf-8", errors="replace", newline="") as fh:
            for r in csv.DictReader(fh, delimiter="\t"):
                if (r.get("fix_status") or "").strip() != "open":
                    continue
                pkg = (r.get("pkg") or "").strip()
                m = re.search(r"r24-gates-(g\d+)", path)
                pkg = pkg if re.fullmatch(r"g\d+", pkg) else (m.group(1) if m else pkg)
                for site in HEX8.findall(r.get("site_elf") or ""):
                    rows[(pkg, site.upper())].append(r)
    return rows


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("log", type=Path)
    ap.add_argument("--err", type=Path)
    here = Path(__file__).resolve().parent
    ap.add_argument("--manifest", type=Path, default=here / "r25-witness-manifest.tsv")
    ap.add_argument("--gates", default="D:/SkylineVice/target/census/r24-gates-g*.tsv")
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--out", type=Path, default=Path("D:/SkylineVice/target/census/r25-witness-values.tsv"))
    args = ap.parse_args()

    logs = [args.log]
    err = args.err or Path(str(args.log) + ".err")
    if err.exists():
        logs.append(err)

    hits: "OrderedDict[tuple, list]" = OrderedDict()
    not_armed: dict[tuple, str] = {}
    armed_marker = False
    for path in logs:
        text = path.read_text(encoding="utf-8", errors="replace")
        for raw in text.splitlines():
            if raw.strip() == "R25W_WITNESS_ARMED":
                armed_marker = True
            m = NOT_ARMED.search(raw)
            if m and ".echo" not in raw[:m.start()]:
                not_armed[(m.group(1), m.group(2).upper(), m.group(3))] = m.group(4).strip()
                continue
            m = LINE.search(raw)
            # CDB's `bl` prints the breakpoint's literal command, including
            # an R25W format string. That is not an executed breakpoint. Do
            # not require column 0: native stderr can interleave with R25W.
            if m and ".printf" not in raw[:m.start()]:
        data = path.read_bytes()
        if data.startswith((b"\xff\xfe", b"\xfe\xff")):
            encoding = "utf-16"
        elif data[1:2] == b"\0":
            encoding = "utf-16-le"
        else:
            encoding = "utf-8-sig"
        for raw in data.decode(encoding, errors="replace").splitlines():
            # CDB prints the literal .printf template in its breakpoint listing.
            if ARMED.fullmatch(raw):
                armed_marker = True
            m = NOT_ARMED.match(raw)
            if m:
                not_armed[(m.group(1), m.group(2).upper(), m.group(3))] = m.group(4).strip()
                continue
            m = LINE.match(raw)
            if m:
                key = (m.group(1), m.group(2).upper(), m.group(3))
                fields = parse_fields(m.group(4))
                if key == ("g7", "0449A4A3", "game_state") and not STATE.fullmatch(fields.get("state", "")):
                    continue
                hits.setdefault(key, []).append(fields)

    manifest = []
    if args.manifest.exists():
        with open(args.manifest, encoding="utf-8", newline="") as fh:
            manifest = list(csv.DictReader(fh, delimiter="\t"))
    elf = Elf(args.elf) if args.elf and args.elf.exists() else None
    gates = load_gates(args.gates) if args.gates else {}

    keys: "OrderedDict[tuple, str]" = OrderedDict()
    for r in manifest:
        tag = r["tag"] + ("_ret" if r["role"] == "return" and not r["tag"].endswith("_ret") else "")
        origin = "native" if r["role"] == "native" else "armed"
        keys.setdefault((r["pkg"], r["site_elf"].upper(), tag), origin)
    for k in hits:
        keys.setdefault(k, "unlisted")
    for k in not_armed:
        keys.setdefault(k, "armed")

    out_rows = []
    for (pkg, site, tag), origin in keys.items():
        lines = hits.get((pkg, site, tag), [])
        if lines:
            status = "native" if all(l.get("src") == "native" for l in lines) else "observed"
        elif (pkg, site, tag) in not_armed:
            status = "not-armed"
        elif origin == "native":
            status = "native-silent"
        else:
            status = "armed-silent"
        first = lines[0] if lines else {}
        distinct: "OrderedDict[str, int]" = OrderedDict()
        unreadable = 0
        tids = OrderedDict()
        for l in lines:
            if "unreadable" in l:
                unreadable += 1
            if "tid" in l:
                tids[l["tid"]] = 1
            value = " ".join(f"{k}={v}" for k, v in l.items() if k not in CONTEXT)
            distinct[value] = distinct.get(value, 0) + 1
        dist = " | ".join(f"{v} (x{n})" if n > 1 else v for v, n in list(distinct.items())[:8])
        if len(distinct) > 8:
            dist += f" | ... {len(distinct) - 8} more"
        ret_word = first.get("ret") if first else None
        call_site = call_site_of(elf, int(ret_word, 16)) if ret_word and re.fullmatch(r"[0-9A-Fa-f]{1,8}", ret_word) else ""
        g_rows = gates.get((pkg, site), []) or (gates.get((pkg, call_site), []) if call_site else [])
        if not g_rows:
            # Native rows keyed by return word may belong to another package's gate row.
            for (gp, gs), rows in gates.items():
                if gs in (site, call_site) and rows:
                    g_rows = rows
                    break
        kinds = sorted({(r.get("kind") or "").strip() for r in g_rows})
        note = ""
        if g_rows:
            note = (g_rows[0].get("note") or g_rows[0].get("condition") or "").replace("\t", " ").replace("\n", " ")[:300]
        out_rows.append([pkg, site, tag, status, str(len(lines)), ",".join(tids)[:120],
                         " ".join(f"{k}={v}" for k, v in first.items())[:600], dist[:1500], str(unreadable),
                         call_site, str(len(g_rows)), ",".join(kinds), note])

    args.out.parent.mkdir(parents=True, exist_ok=True)
    cols = ["pkg", "site_elf", "tag", "status", "lines", "tids", "first", "distinct", "unreadable", "call_site",
            "r24_open_rows", "r24_kinds", "r24_note"]
    with open(args.out, "w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(cols)
        w.writerows(out_rows)

    by_status = defaultdict(int)
    for r in out_rows:
        by_status[r[3]] += 1
    print(f"wrote {args.out}: {len(out_rows)} rows {dict(by_status)}; witness armed marker: {armed_marker}")
    # Run context for interpreting armed-silent rows.
    states = [l.get("state") for l in hits.get(("g7", "0449A4A3", "game_state"), [])]
    begin = hits.get(("g2", "0113C928", "regular_begin_result"), [])
    begins = [l["al"] for l in begin if "al" in l]
    decisions = [l["status"] for l in begin if l.get("phase") == "owner_return" and "status" in l]
    print(f"game states seen: {states}")
    print(f"regular begin AL sequence: {begins}")
    if decisions:
        print(f"regular begin native decisions (before stock tail): {decisions}")
    if not armed_marker:
        print("WARNING: R25W_WITNESS_ARMED not seen; the profile did not load completely", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
