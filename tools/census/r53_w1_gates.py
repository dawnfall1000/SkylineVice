#!/usr/bin/env python3
"""r53 w1: re-judge the witness gate rows of r51-s11/s12/s3 against the profiles that will actually be booted.

A witness row is only worth keeping if a probe on the integrated stage will produce its decisive value. This joins every
`fix_status == witness` row of census/r51-gates-s11.tsv, r51-gates-s12.tsv and r51-gates-s3.tsv with the generated
profile manifests (tools/boot/r53_w1_profiles.py) and the loader-break verification logs:

  * covered   : an armed probe sits on the row's site (site_elf token == probe site or probe breakpoint ELF address,
                or, for the s11 `stage-gated` rows, the stage probe 03C5E153). Row stays `witness`; the note names the
                profile, the probe (pkg/tag) and its value fields.
  * uncovered : no armed probe (never listed, or the byte guard / inside-patch refusal removed it). Row becomes `open`
                with the reason, so it cannot be mistaken for something the boot will decide.

Rows keep the input row's pkg, root, site_elf and function so the master merge supersedes them. New rows (pkg w1) cover
the questions without an input row. Outputs: census/r53-gates-w1.tsv (master columns) and census/r53-w1-coverage.tsv.

  py -3.12 -I tools/census/r53_w1_gates.py --profiles D:/SkylineVice/target/wk-r53-w1/profiles
"""
from __future__ import annotations

import argparse
import csv
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

csv.field_size_limit(1 << 30)
HEX8 = re.compile(r"\b(?:0x)?([0-9A-Fa-f]{8})\b")
COLS = ["pkg", "root", "site_elf", "function", "kind", "owner", "condition", "stock_evidence", "observed_or_static",
        "fix_status", "note"]
ARMED = {"unchecked", "stock", "patch-start", "patch-start-of-site", "native"}
NOT_ARMED = re.compile(r"^R25W_NOT_ARMED pkg=(\S+) site=([0-9A-Fa-f]{8}) tag=(\S+)(?: at=([0-9A-Fa-f]{8}))?")
STAGE = ("s11", "03C5E153", "stage_03C5E130_key_lookup")
# A row site decided by a probe on a neighbouring instruction (provenance in the package handoffs).
NEIGHBOR = {
    "000B561C": ("000B5631", "r51-s11: same gate as 000B5631"),
    "0113CB41": ("0113CB33", "r51-s11: selected color/depth are read at 0113CB33"),
    "02235915": ("02235900", "r51-s11: entry probe of the generic enqueue"),
    "0318CA69": ("08BD2DD7", "r51-s12: the stock call is NOPed on the stage; the magic writer 08BD2DD7 carries the value"),
    "024A0420": ("024A045D", "r51-s3: the InstanceCulling chain reduces to 'does 024A045D ever pass'"),
    "024A1815": ("024A045D", "r51-s3: same chain"),
    "0634EF6D": ("024A045D", "r51-s3: same chain"),
    "0134F1F6": ("0134F0AB", "r51-s3: weathering passes sit behind the 0134F0AB/0C2/0CF gates"),
    "0134F3F4": ("0134F0AB", "r51-s3: same gates"),
    "013500A4": ("0135009F", "r51-s3: post-dispatch bookkeeping follows the ring dispatch 0135009F"),
    "MIPGEN": ("01987B40", "r51-s11: GenerateMips entry (usage word [[rdi+8]+0E]) and the t3_mipcall_* sites"),
}


def load_profiles(pdir: Path):
    """site/bp ELF address -> list of (profile, pkg, tag, fields); plus the loader-time drops."""
    by_addr = defaultdict(list)
    dropped = {}
    names = [n for n in (pdir / "profiles.txt").read_text().split() if n]
    for name in names:
        for r in csv.DictReader((pdir / f"{name}.manifest.tsv").open(encoding="utf-8"), delimiter="\t"):
            if r["generation_status"] not in ARMED and r["role"] != "native":
                dropped[(r["pkg"], r["site_elf"].upper(), r["tag"])] = f"{name}: {r['generation_status']}"
                continue
            tag = r["tag"] + ("_ret" if r["role"] == "return" and not r["tag"].endswith("_ret") else "")
            ent = (name, r["pkg"], tag, r["fields"], r["role"], r["site_elf"].upper())
            by_addr[r["site_elf"].upper()].append(ent)
            if r["bp_elf"]:
                by_addr[r["bp_elf"].upper()].append(ent)
        vlog = pdir / f"{name}.verify.log"
        if vlog.is_file():
            for ln in vlog.read_text(encoding="utf-8", errors="replace").splitlines():
                m = NOT_ARMED.match(ln)
                if m:
                    dropped[(m.group(1), m.group(2).upper(), m.group(3))] = f"{name}: not armed at load ({ln.split('reason=')[-1]})"
    extras = pdir / "extras.txt"
    if extras.is_file():
        for f in extras.read_text().split():
            fp = Path(f)
            if not fp.is_file():
                continue
            for m in re.finditer(r"\bbp\d*\s+(?:/1\s+)?retail\+0x([0-9a-fA-F]+)", fp.read_text(errors="replace")):
                elf = f"{int(m.group(1), 16) - 0x10000:08X}"
                by_addr[elf].append(("extras", fp.stem, "extra_bp", "see " + fp.name, "extra", elf))
    return by_addr, dropped


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--profiles", type=Path, required=True)
    ap.add_argument("--census", type=Path, default=Path("D:/SkylineVice/target/census"))
    ap.add_argument("--out", type=Path)
    args = ap.parse_args()
    out = args.out or args.census / "r53-gates-w1.tsv"
    by_addr, dropped = load_profiles(args.profiles)

    def live(site: str):
        """Armed probes on `site`, minus the ones the loader refused (byte guard / inside patch)."""
        res = []
        for ent in by_addr.get(site, []):
            name, pkg, tag, fields, role, psite = ent
            base = tag[:-4] if tag.endswith("_ret") else tag
            if any((pkg, psite, t) in dropped and "not armed at load" in dropped[(pkg, psite, t)] for t in (tag, base)):
                continue
            res.append(ent)
        return res

    stage = [e for e in by_addr.get(STAGE[1], []) if e[1] == STAGE[0]]
    rows_out, cov = [], []
    counts = Counter()
    for fn in ("r51-gates-s11.tsv", "r51-gates-s12.tsv", "r51-gates-s3.tsv"):
        path = args.census / fn
        for r in csv.DictReader(path.open(encoding="utf-8", newline=""), delimiter="\t"):
            if r["fix_status"] != "witness":
                continue
            toks = [t.upper() for t in HEX8.findall(r["site_elf"])]
            toks += [t.upper().rjust(8, "0") for t in re.findall(r"(?<![0-9A-Fa-f])([0-9A-Fa-f]{7})(?![0-9A-Fa-f])", r["site_elf"])
                     if t.upper().rjust(8, "0") not in toks]
            if "mipgen" in r["site_elf"].lower():
                toks.append("MIPGEN")
            hits = []
            for t in toks:
                hits += live(t)
            via = "site"
            if not hits:
                for t in toks:
                    if t in NEIGHBOR:
                        hits = live(NEIGHBOR[t][0])
                        via = "neighbor " + NEIGHBOR[t][0] + ": " + NEIGHBOR[t][1]
                        if hits:
                            break
            if not hits and r.get("s11_decision") == "stage-gated":
                hits, via = stage, "stage-gated"
            note = r["note"]
            if hits:
                # prefer the probe of the row's own package, then any
                hits.sort(key=lambda e: (e[1] != r["pkg"], e[0]))
                name, pkg, tag, fields, role, _ = hits[0]
                flds = ";".join(fields.split(";")[:8])
                what = ("decided by eax&3FFFFF at 03C5E153 (!=3FFFFF is a hit and closes all stage-gated rows)"
                        if via == "stage-gated" else f"value fields {flds}" + ("" if via == "site" else f" via {via}"))
                r["note"] = f"[r53-w1 covered: profile {name}, probe {pkg}/{tag} ({role}); {what}] {note}"[:900]
                r["fix_status"] = "witness"
                status = "covered"
            else:
                reasons = [dropped[k] for k in dropped if k[1] in toks]
                why = "; ".join(reasons[:2]) or "no probe in any profile (needs a native trace, a stderr line or a new probe)"
                r["note"] = f"[r53-w1 uncovered: {why}] {note}"[:900]
                r["fix_status"] = "open"
                status = "uncovered"
            counts[(fn, status)] += 1
            rows_out.append({c: r.get(c, "") for c in COLS})
            cov.append([fn, r["pkg"], r["site_elf"], r["function"][:80], status,
                        f"{hits[0][0]}:{hits[0][1]}/{hits[0][2]}" if hits else "", via if hits else ""])

    def new_row(site, root, function, kind, owner, cond, note, status="witness"):
        return {"pkg": "w1", "root": root, "site_elf": site, "function": function, "kind": kind, "owner": owner,
                "condition": cond, "stock_evidence": "static decode of eboot.elf; r53-w1 probe in profile cold1/hot",
                "observed_or_static": "static", "fix_status": status, "note": note}

    for entry in (
        new_row("0449C70B", "main-thread startup group return", "0449C6xx startup group job return", "witness", "scheduler 08ABxxxx",
                "pending count [sched+0xB0] == 0 at 0449C70B", "live value pending_b0 of w1/startup_group_main_return"),
        new_row("08ABF098", "startup group rows 175..252", "scheduler worker row retirement", "witness", "scheduler worker 08ABEF.. (stock)",
                "each counted row retires once (phase 3 does not decrement)",
                "live values per row: w1/startup_row_retire cb_rva,hash,state,phase,pending_b0 (join r52-u7-rows.tsv)"),
        new_row("01848C99", "lifecycle 01848C70", "lifecycle admission to stage 4", "witness", "stock lifecycle step",
                "flag [09FAD5F4]==1 and [[0C4A413B]+1B3]==1; stores [rdi+12]=4 at 01848D4E",
                "live values stage/flag_5F4/ctx_1b3 of w1/lifecycle_step_state, lifecycle_stage4_store, lifecycle_gate_fail"),
        new_row("019654D4", "row 238 05449920", "EvaluateRetailCameraAgainstTlsActiveCamera wrapper", "witness", "stock",
                "[0DCCA190] != 0", "live value cell of w1/row238_camera_cell"),
        new_row("01963F7B", "row 238 05449920", "EvaluateRetailCameraAgainstTlsActiveCamera body", "witness", "stock",
                "copied camera +0x714 == 1", "live value b714 of w1/row238_camera_714"),
        new_row("0386F249", "water grid 0386F520", "CPU views derived and zeroed", "witness", "r50-r1 native CpuView",
                "view pointers nonzero after the native backing", "live values view0/view5/view9 of w1/water_views_after_derive"),
        new_row("0386F249", "water grid CPU-vs-GPU writer", "CPU write to a water view after the memset", "witness", "hardware watch",
                "any CPU store to views 0/5/9", "water_view_cpu_write lines (rip, ret0..2); none plus zero sampler dwords = GPU writer"),
    ):
        rows_out.append(entry)

    with out.open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, COLS, delimiter="\t", lineterminator="\n")
        w.writeheader()
        w.writerows(rows_out)
    cp = args.census / "r53-w1-coverage.tsv"
    with cp.open("w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(["source_table", "pkg", "site_elf", "function", "status", "probe", "via"])
        w.writerows(cov)
    print(f"wrote {out} ({len(rows_out)} rows) and {cp}")
    for k, v in sorted(counts.items()):
        print(f"  {k[0]:20s} {k[1]:10s} {v}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
