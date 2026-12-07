"""r51-s3: re-judge the open rows of gate tables s10/t12/t3/u4 and write the r51 table + IDA queue.

No target execution. Inputs: census/r26-gates-s10, r27-gates-t12, r27-gates-t3, r28-gates-u4 (all rows are
re-emitted, 92 in total, closed ones unchanged unless a decision below says otherwise), the original ELF for
queue byte checks. Usage: py -3.12 r51_s3_gates.py [target_dir]
"""
import csv
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from r51_s3_dis import read  # noqa: E402

T = Path(sys.argv[1] if len(sys.argv) > 1 else "D:/SkylineVice/target")
SRC = ["r26-gates-s10", "r27-gates-t12", "r27-gates-t3", "r28-gates-u4"]
FIELDS = "pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note".split()

CULL = ("Dominated by the UD2 at 024A045D (CFG walk r51_s3_cfg.py: with 024A045D cut only the 28-instruction empty return "
        "024A044F->024A05A8 stays reachable, no indirect jumps; 024A0420 has one caller 024A01FE; 0634E710 has only callers "
        "024A2409/024A287C). Staged r49 witness exe holds 0F0B at 024A045D/024A1815 and stock bytes at 024A26A3/0634EF6D. "
        "Not decided by silence: the r49 witness never drew UI (zero menu/reader pipeline key lines), so reach in the menu "
        "stays witness. ONE probe decides all four rows: s10_culling_nonempty (024A045D) in tools/boot/r51_s3_witness.py.")
RING = ("Dominated by the readback ring loop 0134FC00..0134FC45: [0C099EA8]>0 (03A6DAF0 adds three 0x18 entries "
        "unconditionally at static init) and per-entry [entry+0]!=0, [entry+8]!=0, instance=[[entry+0]+0x28]!=0. "
        "Decide by probes u4_ring_loop_head/u4_ring_entry_key/u4_ring_select (tools/boot/r51_s3_witness.py): if no entry "
        "has a key the chain is off-menu; if one does, the open work is native owners for the two primitives 00920B80 "
        "(320 callers, existing prim/startup_menu_emitters.rs DISPATCH is scoped-pass only) and 008534EA0 (33 callers).")

# site (or function for t3 mipgen) -> (fix_status, note suffix)
DECIDE = {
    "024A0420": ("witness", CULL), "024A1815": ("witness", CULL), "024A26A3": ("witness", CULL),
    "0634EF6D": ("witness", CULL + " Own gate once reached: [ctx+0x1E240]&1 at 0634EF56 (bit0 of [[[ctx+10]+100]+28]+10, "
                 "stored at 00B7694E only when ctx+20 bit 11h is set; 0634EF56 and 0634EB31 test it) selects 08F68FC0 "
                 "(21 callers, writes ctx+121B0 indirect-args packet) vs skip; S+58 pointer is [rbp-80] set at 0634E7D1."),
    "0134FBBE": ("witness", "Also dominated by [0BF2AF40]!=0 (0134F7EE) or the F931 empty rejoin 0134FB9C; with root null "
                 "0134F7F6 jumps to 0134FBD8, past this dispatch. X=(count+0x3FF)>>10 is 0 groups for count 0. "
                 "Probes u4_billboard_root_gate, u4_billboard_dispatch."),
    "0134FDAC": ("witness", RING), "0134FE34": ("witness", RING + " Root is [[0CDE6B10]+8]; access flag 81h."),
    "0134FE76": ("witness", RING), "0134FE97": ("witness", RING), "0135003C": ("witness", RING),
    "0135009F": ("witness", RING), "013500A4": ("witness", RING), "0135064B": ("witness", RING),
    "01351193": ("witness", RING + " 01351193 is the local callback tail of the frame job, reached by every path; "
                 "probe u4_cleanup_callback gives the selected target."),
    "03745CE0": ("open", "Duplicate of the master row owned by s7 (terrain indirection) and s5/s2; no s3 work. "
                 "Not reachable from 0134EF90 or 024A0420."),
    "02BB7577": ("open", "Duplicate of master rows 02BB7577/03745CE0 (owner s7): call at 02BB7577 enters 03745CE0 "
                 "(callers 02BB7577, 0354CEE6, 03745536); 02BB7577 itself has no caller (mid-function)."),
}
# t12 guard rows: stock failure arms are preserved byte-for-byte (r37-d5, master closed): close them here too.
T12_CLOSE = {"01CC2006", "01CC200D", "01C9D4BC", "01CC25AF", "01CC266B", "01CC26D8", "01CC2D4C", "01CC2D7D",
             "01CC2DAE", "01CC2E1A"}
# t3 rows already closed/witness in the master by later packages (u7, g1).
T3_MASTER = {"02BB7517": "closed", "02D745F2": "witness", "0647668A": "closed", "064778FF": "closed",
             "01985A41": "closed", "01986435": "closed", "0198800E": "witness", "01988389": "witness",
             "mipgen": "witness"}
S10_WITNESS = {"08514DC0", "0197A7F0", "0008DF30", "01A21276"}
U4_WITNESS = {"0134F1F6", "0134F3F4", "0134F721", "0134F8B4", "0134F931", "00920C11", "01350927"}
WEATHER = ("Behind the gates 0134F0AB (byte==1), 0134F0C2 (byte==1), 0134F0CF (qword!=0) (CFG: with those cut 0134F1F6 "
           "and 0134F3F4 are unreachable); probe u4_weathering_gates reads the three cells. ")
U4_NOTE = {
    "0134F1F6": WEATHER, "0134F3F4": WEATHER,
    "0134F721": "Behind 0134F719 BL!=0; reached when the frame job runs (probe u4_frame_job_entry). ",
    "0134F8B4": "Behind [0BF2AF40]!=0 (0134F7EE); probe u4_billboard_root_gate gives root/count/selector. ",
    "0134F931": "Behind [0BF2AF40]!=0; installed native for count 0 and traps otherwise (attach_ps5_row180_billboard_readers). ",
    "00920C11": "Inside 00920B80 (dirty callback); reached only with a 920B80 caller (probes u4_billboard_dispatch, u4_ring_dispatch). ",
    "01350927": "Frame-job tail named scope; reached when the job runs. ",
}

rows = []
for name in SRC:
    with (T / "census" / f"{name}.tsv").open(encoding="utf-8-sig", newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            site = r["site_elf"]
            key = r["function"] if site == "mipgen" or r["site_elf"] == "mipgen" else site
            old = r["fix_status"]
            new, note = old, r["note"]
            if name.endswith("t12") and site in T12_CLOSE:
                new = "closed"
                note += " | r51-s3: closed (master r37-d5): stock failure arm preserved, loud when hit; no native replacement needed."
            elif name.endswith("t3"):
                new = T3_MASTER.get(key, T3_MASTER.get(site, old)) if old != "closed" else old
                if new != old:
                    note += f" | r51-s3: status taken from master (u7/g1 re-judgement): {new}."
                if site == "02BB7577":
                    new, note = DECIDE[site][0], note + " | r51-s3: " + DECIDE[site][1]
            elif site in DECIDE and old != "closed":
                new, note = DECIDE[site][0], note + " | r51-s3: " + DECIDE[site][1]
            elif name.endswith("s10") and site in S10_WITNESS and old != "closed":
                new = "witness"
                note += (" | r51-s3: witness (named key lines emitted only on first miss; r49 witness logged zero "
                         "menu_pipeline_key/reader_pipeline_key because no UI draw was reached; collect from the next menu boot).")
            elif site == "0134FE8D" and old != "closed":
                new = "closed"
                note += " | r51-s3: closed (master r40-g4): CPU state publication, stock 013518C0 replays unchanged."
            elif name.endswith("u4") and site in U4_WITNESS and old != "closed":
                new = "witness"
                note += " | r51-s3: " + U4_NOTE[site] + "Probes in tools/boot/r51_s3_witness.py."
            out = dict(r)
            out["pkg"], out["fix_status"], out["note"] = "s3", new, note
            rows.append(out)
(T / "census" / "r51-gates-s3.tsv").write_text(
    "\n".join(["\t".join(FIELDS)] + ["\t".join(r[k].replace("\t", " ").replace("\r", " ").replace("\n", " ") for k in FIELDS) for r in rows]) + "\n",
    encoding="utf-8")
from collections import Counter  # noqa: E402
print(len(rows), Counter(r["fix_status"] for r in rows))

# ---- IDA queue (comments at verified addresses; byte-checked against the original ELF) ----
Q = [
    ("024A045D", "site", "InstanceCullingNonEmptyBatchPathGuard",
     "r51-s3: owner+196h != 0 fallthrough of BuildScheduledComputeItemBatches. With this edge cut only the empty return 024A044F->024A05A8 is reachable; "
     "024A1815, 024A26A3, 024A2409/024A287C (0634E710 callers) and 0634EF6D are all dominated by it. Staged build holds UD2 here. Static CFG proof, no indirect jumps."),
    ("0634EF56", "site", "AcbIndirectArgsFlagGate",
     "r51-s3: edx=[ctx+1E240]; bit0 selects 08F68FC0(ctx+121B0, [rbp-80]=S+58 pointer from 0634E7D1) at 0634EF6D. Same test at 0634EB31 (8F68F30 direct count). Flag stored at 00B7694E only when ctx+20 bit 11h set."),
    ("00B7694E", "site", "StoreCtxAcbFlags1E240",
     "r51-s3: [ctx+1E240]=[[rbx+28]+10] where rbx=[[ctx+10]+100]; only writer of the ctx+1E240 flag word in the ELF (other hits are readers: 00226EC3, 00B734CC, 00B8021E, 00B803FE, 024A0E46, 024A2C6D, 0315F77B, 0634EB32, 0634EF57, 063EE9DC, 085504AF)."),
    ("0134FC00", "site", "FrameJobG5RingLoopCountGate",
     "r51-s3: eax=[0C099EA8] ring-entry count; jle 01350289 skips the whole G5 ring loop (FDAC/FE34/FE76/FE97/003C/009F/00A4 dominated). Entries at 0C099E60 stride 18h: +0 owner key, +8 shell. 03A6DAF0 adds three entries at static init."),
    ("0134F7EE", "site", "FrameJobBillboardRootGate",
     "r51-s3: [0BF2AF40]==0 jumps to 0134FBD8 (past the 0134FBBE billboard dispatch). Nonnull root loads count [0BF2AF84], selector [0BF2AF48]."),
    ("0134F0AB", "site", "FrameJobWeatheringEntryGates",
     "r51-s3: three gates 0134F0AB/0134F0C2 (byte==1) and 0134F0CF (qword!=0); failing any jumps to 0134F63D past weathering selections 0134F1F6/0134F3F4."),
]
queue = []
for va, kind, name, comment in Q:
    a = int(va, 16)
    queue.append({"va": va, "kind": kind, "name": name, "expected_bytes": read(a, 8).hex(), "comment": comment})
(T / "ida-queue-r51-s3.json").write_text(json.dumps(queue, indent=2) + "\n", encoding="utf-8")
print("queue", len(queue))
