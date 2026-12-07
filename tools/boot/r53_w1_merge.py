#!/usr/bin/env python3
"""r53 w1: merge the per-profile witness logs into ONE value table keyed by (pkg, site_elf, tag).

Input per profile <name> (the driver r53-w1-boot.ps1 names the batches `<prefix>-<name>`):
  <targetdir>/ps5-menu-<prefix>-<name>.log (+ .log.err)   cdb stdout and native R25W lines
  <profiles>/<name>.manifest.tsv                          what that profile armed
It reuses the r25 line grammar (`R25W pkg=.. site=.. tag=.. k=v`) and also reads the lines of the five small extras
(R50R4, R51_S6, R52U6, R51_PAD_ENGINE, SCALEFORM_STORE_LOAD_*), mapped onto the pkg/site of the gate they feed.

Outputs (--outdir, default D:/SkylineVice/target/census):
  r53-w1-values.tsv      pkg, site_elf, tag, status, profiles, lines, tids, first, distinct, call_site, decision
                         status precedence: observed > native > armed-silent > native-silent > not-armed
                         (a site armed in one profile and unarmed in another is armed-silent, not not-armed)
  r53-w1-rows.tsv        startup-group rows in retirement order (tid, pending count before, row label/hash/callback),
                         then every row of r52-u7-rows.tsv / r52-scheduler-rows-u8.tsv that never retired
  r53-w1-decisions.tsv   the decisive values with the rule each one decides

Silence never proves a site unreachable: read the run context (how far the boot got) from the same log.

  py -3.12 -I tools/boot/r53_w1_merge.py --prefix r53w1 --profiles D:/SkylineVice/target/wk-r53-w1/profiles
"""
from __future__ import annotations

import argparse
import csv
import re
import sys
from collections import OrderedDict, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import r25_witness_parse as P  # noqa: E402

RANK = {"observed": 5, "native": 4, "armed-silent": 3, "native-silent": 2, "not-armed": 1}
# extras: line prefix -> (pkg, builder of (site, tag) from the line text)
R4 = re.compile(r"^\s*R50R4 site=([0-9A-Fa-f]{8}) (\S+)(.*)$")
S6 = re.compile(r"^\s*R51_S6 (\S+)(.*)$")
U6 = re.compile(r"^\s*R52U6 (\S+)(.*)$")
PAD = re.compile(r"^\s*R51_PAD_ENGINE site=([0-9A-Fa-f]{8})(.*)$")
SF = re.compile(r"^\s*SCALEFORM_STORE_LOAD_(ENTRY|SOURCE|NAME)(.*)$")
S6_SITE = {"primary": "01207180", "raw": "01207180", "child": "01207180", "closed": "000C44E0",
           "direct_child": "01326EF0", "worker_slot": "08BE1E8E", "worker_credit": "08BE1E87",
           "worker_close": "08BE240F"}
U6_SITE = {"def_dispatch": "08CF3FF0", "def_vtarget": "08CF3FF0", "instance_context": "02635DB0",
           "instance_context_target": "02635DB0", "instance_child": "02635DB0", "instance_child_target": "02635DB0",
           "backing_reuse": "01A2B411", "backing_reuse_target": "01A2B411", "upload": "01A2B580",
           "source_decode": "01A2B743", "source_decode_target": "01A2B743", "raw_update": "01A1BE06",
           "raw_update_target": "01A1BE06", "txd_geometry": "00AC41E9", "txd_shape": "00AC41E9",
           "color_alias": "01A2B334", "color_alias_req": "01A2B334", "definition_publish": "08CF42CB"}
PE_DELTA = 0x10000


def read_text(path: Path) -> list[str]:
    data = path.read_bytes()
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        enc = "utf-16"
    elif data[1:2] == b"\0":
        enc = "utf-16-le"
    else:
        enc = "utf-8-sig"
    return data.decode(enc, errors="replace").splitlines()


def parse_log(paths: list[Path]):
    hits: "OrderedDict[tuple, list]" = OrderedDict()
    not_armed: dict[tuple, str] = {}
    armed = loaded = False
    for path in paths:
        for raw in read_text(path):
            if P.ARMED.fullmatch(raw):
                armed = True
            if "R53W1_PROFILE_ARMED" in raw and not raw.lstrip().startswith("0:"):
                loaded = True
            m = P.NOT_ARMED.match(raw)
            if m:
                not_armed[(m.group(1), m.group(2).upper(), m.group(3))] = m.group(4).strip()
                continue
            m = P.LINE.match(raw)
            if m:
                key = (m.group(1), m.group(2).upper(), m.group(3))
                hits.setdefault(key, []).append(P.parse_fields(m.group(4)))
                continue
            for rx, pkg, fn in ((R4, "r4", lambda m: (m.group(1).upper(), m.group(2), m.group(3))),
                                (S6, "s6", lambda m: (S6_SITE.get(m.group(1), "00000000"), m.group(1), m.group(2))),
                                (U6, "u6", lambda m: (U6_SITE.get(m.group(1), "00000000"), m.group(1), m.group(2))),
                                (PAD, "s10", lambda m: (m.group(1).upper(), "pad_engine", m.group(2))),
                                (SF, "u6", lambda m: ("08CF3FF0" if m.group(1) != "NAME" else "08CF40FB",
                                                      "scaleform_store_" + m.group(1).lower(), m.group(2)))):
                m = rx.match(raw)
                if m:
                    site, tag, rest = fn(m)
                    hits.setdefault((pkg, site, tag), []).append(P.parse_fields(rest))
                    break
    return hits, not_armed, armed, loaded


def num(fields, key):
    try:
        return int(fields[key], 16)
    except (KeyError, ValueError):
        return None


def first_of(hits, pkg, site, tag, need=None):
    """First line of the key that carries the decisive field (an `unreadable=` line only proves the site was reached)."""
    for l in hits.get((pkg, site, tag), []):
        if "unreadable" not in l and (need is None or need in l):
            return l
    return None


def decisions(hits, not_armed):
    """(id, site, rule, observed value, verdict). The verdict is only what the value proves."""
    out = []

    def add(site, rule, value, verdict):
        out.append((site, rule, value, verdict))

    f = first_of(hits, "s11", "03C5E153", "stage_03C5E130_key_lookup", "eax_masked")
    if f is None:
        add("03C5E153", "stage value eax&3FFFFF decides the 251 row-189 stage rows", "no sample",
            "unobserved (stage entry 03C5E130 hit: %s)" % bool(hits.get(("s11", "03C5E130", "stage_03C5E130_entry"))))
    else:
        v = num(f, "eax_masked")
        add("03C5E153", "!=3FFFFF is a lookup hit (E7912B0 published, no descendant row runs); ==3FFFFF is a miss "
            "(descendants run)", f"eax_masked={f.get('eax_masked')}",
            "HIT: close the 251 stage-gated rows" if v not in (None, 0x3FFFFF) else "MISS: the 251 rows run")
    f = first_of(hits, "w1", "019654D4", "row238_camera_cell", "cell")
    g = first_of(hits, "w1", "01963F7B", "row238_camera_714", "b714")
    add("019654D4", "[0DCCA190] must be nonzero for 019654B0 to evaluate the camera (else exit 01965A14)",
        f"cell={f.get('cell') if f else 'no sample'}",
        "unobserved" if f is None else ("gate open" if num(f, "cell") else "gate CLOSED (early exit)"))
    add("01963F7B", "copied camera +0x714 must equal 1", f"b714={g.get('b714') if g else 'no sample'}",
        "unobserved" if g is None else ("gate open" if num(g, "b714") == 1 else "gate CLOSED (jne 01964824)"))
    for site, tag, label in (("05449920", "row238_callback_entry", "row 238 callback ran"),
                             ("01964ED6", "row238_rollover_edge", "rollover edge reached"),
                             ("0196DAF4", "row238_sibling_call", "sibling retire reached")):
        f = first_of(hits, "w1", site, tag)
        add(site, label, "hit" if f else "no sample", "observed" if f else "unobserved")
    # lifecycle
    ls = [l for l in hits.get(("w1", "01848C99", "lifecycle_step_state"), []) if "stage" in l]
    st = first_of(hits, "w1", "01848D4E", "lifecycle_stage4_store", "prev_stage")
    gf = [l for l in hits.get(("w1", "01848D73", "lifecycle_gate_fail"), []) if "flag_5F4" in l]
    add("01848C99", "lifecycle step stages seen ([rdi+0x12] changes)",
        ",".join(l.get("stage", "?") for l in ls[:12]) or "no sample",
        "observed" if ls else "unobserved")
    add("01848D4E", "lifecycle transition to stage 4 stored", f"prev_stage={st.get('prev_stage') if st else 'none'}",
        "TRANSITION STORED" if st else "not reached")
    if gf:
        l = gf[0]
        add("01848D73", "admission refused", f"flag_5F4={l.get('flag_5F4')} ctx_1b3={l.get('ctx_1b3')}",
            "gate byte decides: need flag_5F4==1 and ctx_1b3==1")
    # group
    ret = first_of(hits, "w1", "0449C70B", "startup_group_main_return", "pending_b0")
    add("0449C70B", "main-thread return of the startup group", ("pending_b0=%s" % ret.get("pending_b0")) if ret else "no sample",
        "unobserved (the group never returned on the main thread)" if ret is None else
        ("every counted row retired" if num(ret, "pending_b0") == 0 else "RETURNED WITH ROWS PENDING"))
    # water
    w0 = first_of(hits, "w1", "0386F249", "water_views_after_derive", "view0")
    writes = [(k, l) for (p, s, t), ls2 in hits.items() if (p, t) == ("w1", "water_view_cpu_write") for k, l in [(t, x) for x in ls2]]
    sam = first_of(hits, "w1", "01158EE0", "water_sampler_first_read", "v0_d0")
    if w0 is not None:
        add("0386F249", "CPU views derived (nonzero pointer = native backing carried +0x18)",
            "view0=%s view5=%s view9=%s" % (w0.get("view0"), w0.get("view5"), w0.get("view9")),
            "views published" if num(w0, "view0") else "view0 is NULL (r50-r1 cut not effective)")
    else:
        add("0386F249", "CPU views derived", "no sample", "unobserved")
    add("0386F249", "CPU write to a water view after the memset (hardware watch)",
        "%d write lines" % len(writes), "CPU WRITER: see rip/ret0..2 of water_view_cpu_write" if writes else
        "no CPU write seen on views 0/5/9 (GPU writes or not simulated yet)")
    if sam is not None:
        add("01158EE0", "sampler read of the views", "v0_d0=%s v0_mid=%s v5_d0=%s" % (sam.get("v0_d0"), sam.get("v0_mid"), sam.get("v5_d0")),
            "views still zero at the first CPU read" if not any(num(sam, k) for k in ("v0_d0", "v0_d1", "v0_mid", "v5_d0")) else "views carry data")
    else:
        add("01158EE0", "sampler read of the views", "no sample", "unobserved")
    return out


def row_tables(hits, target: Path):
    """Join the startup_row_retire lines with the u7/u8 row tables."""
    labels: dict[str, tuple] = {}   # hash -> (row, label/registrar, callback_elf, source)
    cb_to_hash: dict[int, str] = {}
    for fn, hcol, rcol, ccol, lcol in (("r52-u7-rows.tsv", "hash", "true_row", "callback", "label"),
                                       ("r52-scheduler-rows-u8.tsv", "hash", "row", "callback_elf", "row")):
        p = target / "census" / fn
        if not p.is_file():
            continue
        with p.open(encoding="utf-8", newline="") as fh:
            for r in csv.DictReader(fh, delimiter="\t"):
                h = (r.get(hcol) or "").strip().upper()
                if h:
                    labels[h] = (r.get(rcol, ""), r.get(lcol, ""), (r.get(ccol) or "").upper(), fn)
                    try:
                        cb_to_hash[int(r.get(ccol), 16)] = h
                    except (TypeError, ValueError):
                        pass
    rows = []
    seen = set()
    for i, l in enumerate(hits.get(("w1", "08ABF098", "startup_row_retire"), [])):
        h = (l.get("hash") or "").upper().lstrip("0") or "0"
        h8 = h.rjust(8, "0")
        lab = labels.get(h8)
        cb = num(l, "cb_rva")
        inner = num(l, "inner_rva")
        cb_elf = (cb - PE_DELTA) if cb is not None and cb < 1 << 40 else None
        if lab is None and cb_elf in cb_to_hash:
            lab = labels.get(cb_to_hash[cb_elf])
        if lab is None and inner is not None and inner - PE_DELTA in cb_to_hash:
            lab = labels.get(cb_to_hash[inner - PE_DELTA])
        if lab:
            seen.add(lab[0])
        rows.append([str(i + 1), l.get("tid", ""), lab[0] if lab else "", lab[1] if lab else "", h8,
                     f"{cb_elf:08X}" if cb_elf is not None else "", l.get("state", ""), l.get("phase", ""),
                     l.get("pending_b0", ""), "retired"])
    missing = []
    for h, lab in labels.items():
        if lab[0] not in seen:
            missing.append(["", "", lab[0], lab[1], h, lab[2], "", "", "", "no retirement line (" + lab[3] + ")"])
    return rows, missing


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--prefix", default="r53w1")
    ap.add_argument("--profiles", type=Path, required=True)
    ap.add_argument("--target", type=Path, default=Path("D:/SkylineVice/target"))
    ap.add_argument("--outdir", type=Path, default=Path("D:/SkylineVice/target/census"))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--only", default="")
    args = ap.parse_args()
    names = [n for n in (args.profiles / "profiles.txt").read_text().split() if n]
    if args.only:
        names = [n for n in names if n in args.only.split(",")]
    elf = P.Elf(args.elf) if args.elf.exists() else None

    keys: "OrderedDict[tuple, dict]" = OrderedDict()
    all_hits: "OrderedDict[tuple, list]" = OrderedDict()
    notes = []
    for name in names:
        log = args.target / f"ps5-menu-{args.prefix}-{name}.log"
        if not log.is_file():
            notes.append(f"{name}: no log at {log}")
            continue
        err = Path(str(log) + ".err")
        hits, not_armed, armed, loaded = parse_log([log] + ([err] if err.exists() else []))
        if not armed or not loaded:
            notes.append(f"{name}: profile markers missing (armed={armed} loaded={loaded}); its silence is not evidence")
        mf = args.profiles / f"{name}.manifest.tsv"
        manifest = list(csv.DictReader(mf.open(encoding="utf-8"), delimiter="\t")) if mf.exists() else []
        for r in manifest:
            tag = r["tag"] + ("_ret" if r["role"] == "return" and not r["tag"].endswith("_ret") else "")
            k = (r["pkg"], r["site_elf"].upper(), tag)
            e = keys.setdefault(k, {"status": "not-armed", "profiles": [], "lines": 0, "tids": OrderedDict(),
                                    "first": "", "distinct": OrderedDict(), "unreadable": 0})
            st = "native-silent" if r["role"] == "native" else "armed-silent"
            if (k in not_armed):
                st = "not-armed"
            if RANK[st] > RANK[e["status"]]:
                e["status"] = st
            e["profiles"].append(name)
        for k, lines in hits.items():
            e = keys.setdefault(k, {"status": "observed", "profiles": [name], "lines": 0, "tids": OrderedDict(),
                                    "first": "", "distinct": OrderedDict(), "unreadable": 0})
            all_hits.setdefault(k, []).extend(lines)
            e["status"] = "native" if all(l.get("src") == "native" for l in lines) and e["status"] != "observed" else "observed"
            if name not in e["profiles"]:
                e["profiles"].append(name)
            e["lines"] += len(lines)
            for l in lines:
                if "tid" in l:
                    e["tids"][l["tid"]] = 1
                if "unreadable" in l:
                    e["unreadable"] += 1
                v = " ".join(f"{a}={b}" for a, b in l.items() if a not in P.CONTEXT)
                e["distinct"][v] = e["distinct"].get(v, 0) + 1
            if not e["first"]:
                e["first"] = " ".join(f"{a}={b}" for a, b in lines[0].items())[:600]

    dec = decisions(all_hits, {})
    args.outdir.mkdir(parents=True, exist_ok=True)
    with (args.outdir / "r53-w1-values.tsv").open("w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(["pkg", "site_elf", "tag", "status", "profiles", "lines", "tids", "first", "distinct", "unreadable",
                    "call_site"])
        for (pkg, site, tag), e in keys.items():
            dist = " | ".join(f"{v} (x{n})" if n > 1 else v for v, n in list(e["distinct"].items())[:8])
            ret = re.search(r"\bret=([0-9A-Fa-f]{1,8})\b", e["first"])
            cs = P.call_site_of(elf, int(ret.group(1), 16)) if ret and elf else ""
            w.writerow([pkg, site, tag, e["status"], ",".join(e["profiles"]), e["lines"], ",".join(e["tids"])[:120],
                        e["first"], dist[:1500], e["unreadable"], cs])
    rows, missing = row_tables(all_hits, args.target)
    with (args.outdir / "r53-w1-rows.tsv").open("w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(["order", "tid", "row", "label", "hash", "callback_elf", "state", "phase", "pending_before", "result"])
        w.writerows(rows + missing)
    with (args.outdir / "r53-w1-decisions.tsv").open("w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(["site_elf", "rule", "observed", "verdict"])
        w.writerows(dec)
    by = defaultdict(int)
    for e in keys.values():
        by[e["status"]] += 1
    print(f"{len(keys)} keys {dict(by)}; {len(rows)} rows retired, {len(missing)} table rows without a retirement line")
    for site, rule, value, verdict in dec:
        print(f"  {site}: {verdict}  [{value}]")
    for n in notes:
        print("NOTE", n)
    return 0


if __name__ == "__main__":
    sys.exit(main())
