"""r51 s11: decide statically the first half (by ELF address) of witness-only rows in r24-gates-master.tsv.

Usage: py -3.12 -I tools/census/r51_s11_decide.py [--master <tsv>] [--out <tsv>] [--manifest-r49 <tsv>] [--values-r49 <tsv>]

Output TSV keeps the master columns (pkg root site_elf function kind owner condition stock_evidence observed_or_static
fix_status note) and appends: s11_decision, s11_basis, s11_probe, r49_status. `fix_status` is the PROPOSED value:
closed only where no runtime value is needed (decision static-closed / typed-refusal / decided-by-callers); everything
else stays witness and names the exact probe (tools/boot/r51_s11_probes.py tag, or an existing manifest tag).
The half split is deterministic: all witness rows sorted by (site, pkg, original site text), first floor(n/2).
"""
from __future__ import annotations

import argparse
import csv
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools" / "boot"))

TARGET = Path("D:/SkylineVice/target")
FIELDS = "pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note".split()

# site -> (decision, basis). Decisions: static-closed | decided-by-callers | covered-existing | new-probe(auto from probes)
STATIC = {
    # native owner refuses with a typed message when the gate is true: reaching it is self-reporting
    0x000B83A3: ("static-closed", "startup_c25_post_admission.rs:156 refuses nonzero ctx+1E690 with 'C25 constant upload with N pending deferred renderer operations'"),
    # G5 gate byte C59FDE0==1: every direct reader of the withheld cells in these functions is in _READS (status guard, typed trap)
    0x002572B1: ("static-closed", "attach_ps5_row180_ph_g5._READS guards the cell reads 002472F4.. inside 00257270 (checked by scan); trap is typed"),
    0x0091D17A: ("static-closed", "attach_ps5_row180_ph_g5._READS guards 0090D19F/0090D1E4 inside 0091CF40"),
    0x0092C760: ("static-closed", "attach_ps5_row180_ph_g5._READS guards 0091C79E/0091C7F0/0091C842 inside 0092C0E0"),
    0x0092EFD9: ("static-closed", "attach_ps5_row180_ph_g5._READS guards 0091EFFE/0091F03D inside 0092EC40"),
    0x0167081B: ("static-closed", "attach_ps5_row180_ph_g5._READS guards 0166085A.. inside 016707F0"),
    0x0211812F: ("static-closed", "021180D0..021183xx linear sweep: the flag byte C59FDE0 is the only reference to the withheld cells; callees are guarded by their own cuts"),
    # pure getter
    0x01183C1C: ("static-closed", "mov rax,[BF1B038]; ret (01183C1C..01183C23): CPU pointer only, the gate is the first +0x28 consumer (other half/pkg)"),
    # weathering3 reader thunks: stock unless the native weathering effect cell is set, else a typed stop naming the site
    0x0134F1F6: ("static-closed", "startup_row180_weathering3.rs:574 typed stop 'weathering3: reader at ELF <site> reached the native weathering effect'"),
    0x0134F3F4: ("static-closed", "same typed stop as 0134F1F6"),
    0x0315DCFC: ("static-closed", "same typed weathering3 reader stop (reader trap)"),
    # progress marker validator
    0x0318CA69: ("static-closed", "validator skylinevice_validate_frame_scheduler refuses A3E9CC0!=0 / E3F5374==29A5EE15 with 'unported frame marker or weak callback is enabled' (startup_output.rs:4938)"),
    # legacy pool pop inside 0011FFF0: only callers 0148C511 (s8), 025D1FD3, 025D21F9
    0x00120016: ("decided-by-callers", "INT41 at 00120072 after the empty pool; reached only from 0148C511 (s8), 025D1FD3, 025D21F9 -> probes on the two encoder callers"),
    # same gate as an existing native probe
    0x02235915: ("covered-existing", "inside generic enqueue 02235900: the entry probe deferred_release_enqueue (caller, object, vtbl) fires for every caller of this site"),
    0x000B561C: ("covered-existing", "same gate as 000B5631 (c25_post_admission native probe, NATIVE_HOT)"),
    0x0113CB41: ("covered-existing", "straight-line successor of probe 0113CB33 regular_mode1_pre_record (jne at 0113CB3B skips only to the fail arm)"),
}
# witness-only rows whose reach value is read by the ONE stage probe
STAGE_PROBES = ["stage_03C5E130_entry", "stage_03C5E130_key_lookup", "stage_03C5E130_miss_drain",
                "stage_03C5E130_retry", "stage_03C589F0_entry"]


def site_of(text: str) -> int | None:
    m = re.search(r"[0-9A-Fa-f]{6,8}", text)
    return int(m.group(0), 16) if m else None


def klass(x: dict) -> str:
    n = x["note"]
    if x["pkg"] == "v3" and n.startswith("At 03C5E14E"):
        return "A"  # stage-gated descendants
    if x["pkg"] == "v3" and ("refusal is typed" in n or "typed refusal" in n or "stock executes this call" in n):
        return "B"  # primitive owner claims by engine shape, refusal is typed
    if x["pkg"] == "h1" and x["note"].startswith("Guard only (focused UD2"):
        return "H"  # inline [view+0x18]==0 guard; non-null keeps the exact stock path, else focused UD2 naming emitter/site
    return "O"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--master", type=Path, default=TARGET / "census/r24-gates-master.tsv")
    ap.add_argument("--out", type=Path, default=TARGET / "census/r51-gates-s11.tsv")
    ap.add_argument("--manifest-r49", type=Path, default=TARGET / "r25-witness-manifest-r49-witness.tsv")
    ap.add_argument("--values-r49", type=Path, default=TARGET / "census/r25-witness-values-r49-witness.tsv")
    args = ap.parse_args()

    import r25_witness_gen as g  # noqa: PLC0415
    from r51_s11_probes import ELF_PATH, s11_specs  # noqa: PLC0415

    rows = list(csv.DictReader(args.master.open(encoding="utf-8"), delimiter="\t"))
    wit = [x for x in rows if x["fix_status"].strip() == "witness"]
    for x in wit:
        x["_k"] = site_of(x["site_elf"]) or (1 << 40)
    wit.sort(key=lambda x: (x["_k"], x["pkg"], x["site_elf"]))
    half = wit[: len(wit) // 2]

    new_by_site: dict[int, list] = defaultdict(list)
    for w in s11_specs(g.W, g.q, g.d, g.dump, g.cells, g.G):
        new_by_site[w.site].append(w.tag)
    man = defaultdict(list)
    for r in csv.DictReader(args.manifest_r49.open(encoding="utf-8"), delimiter="\t"):
        man[int(r["site_elf"], 16)].append(r)
    vals = defaultdict(list)
    for r in csv.DictReader(args.values_r49.open(encoding="utf-8"), delimiter="\t"):
        vals[int(r["site_elf"], 16)].append(r)

    out = []
    for x in half:
        k, s = klass(x), x["_k"]
        r49 = ",".join(sorted({v["status"] for v in vals.get(s, [])})) or "no-probe"
        probe = ""
        if s in STATIC:
            dec, basis = STATIC[s]
            if dec == "covered-existing":
                probe = "existing:" + {0x000B561C: man[0x000B5631][0]["tag"], 0x02235915: "deferred_release_enqueue"}.get(s, "regular_mode1_pre_record")
            elif dec == "decided-by-callers":
                probe = "r51_s11:" + "+".join(new_by_site[0x025D1FD3] + new_by_site[0x025D21F9])
        elif k == "A":
            dec = "stage-gated"
            basis = ("descendant of row-189 stage 03C5E130/03C589F0: runs only if the 0C9AD40B69506190 lookup misses (r37-d2); "
                     "ONE value (eax&3FFFFF at 03C5E153) decides all of them, each then replays stock or hits its owner's typed refusal")
            probe = "r51_s11:" + "+".join(STAGE_PROBES)
        elif k == "B":
            dec = "typed-refusal"
            basis = "primitive claimed by engine shape; the unowned arm is a typed refusal naming the caller return (self-reporting, no value needed)"
            probe = ("existing:" + man[s][0]["tag"]) if s in man else ""
        elif k == "H":
            dec = "typed-refusal"
            basis = "attach_ps5_reader_choke inline guard: [view+0x18]!=0 replays stock exactly, ==0 is a focused UD2 naming emitter/site/binding (self-reporting)"
            probe = ""
        elif s in new_by_site:
            dec, basis, probe = "new-probe", "reach/inputs are runtime-only (see note); exact probe in r51_s11_probes.py", "r51_s11:" + "+".join(new_by_site[s])
        elif s in man:
            dec, basis = "covered-existing", f"manifest r49 probe(s): {','.join(r['tag'] for r in man[s])[:120]}"
            probe = "existing:" + man[s][0]["tag"]
        else:
            dec, basis, probe = "UNCLASSIFIED", "", ""
        prop = "closed" if dec in ("static-closed", "typed-refusal", "decided-by-callers") else "witness"
        row = {f: x.get(f, "") for f in FIELDS}
        row["fix_status"] = prop
        row.update(s11_decision=dec, s11_basis=basis, s11_probe=probe, r49_status=r49)
        out.append(row)

    cols = FIELDS + ["s11_decision", "s11_basis", "s11_probe", "r49_status"]
    with args.out.open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=cols, delimiter="\t", lineterminator="\n")
        w.writeheader()
        w.writerows(out)
    print(f"witness rows {len(wit)}, half {len(half)} (sites {half[0]['_k']:08X}..{half[-1]['_k']:08X}) -> {args.out}")
    print(Counter(r["s11_decision"] for r in out))
    print(Counter(r["fix_status"] for r in out))
    bad = [r for r in out if r["s11_decision"] == "UNCLASSIFIED"]
    for r in bad:
        print("UNCLASSIFIED", r["pkg"], r["site_elf"], r["function"][:60])
    # every new-probe site must exist in the generated probe set (decode/expect checked by r51_s11_probes.py main)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
