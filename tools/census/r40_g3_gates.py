"""Round 40 g3: re-judge the open z1/z3/z4 rows against restructure/r21 + r34-witness-b.

Reads the rebuilt master, writes census/r40-gates-g3.tsv (one row per input row, same site_elf)
and ida-queue-r40-g3.json. Static only; no target execution.
usage: r40_g3_gates.py [target_dir] [xref_dir (has xref.py: ELF reader)]
"""
import csv
import json
import sys
from collections import Counter
from pathlib import Path

TARGET = Path(sys.argv[1] if len(sys.argv) > 1 else "D:/SkylineVice/target")
XREF_DIR = sys.argv[2] if len(sys.argv) > 2 else "D:/SkylineVice-wt/r40-g3/tools/census/r40_g3"
FIELDS = "pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note".split()

BF1A5C0 = (
    "[0BF1A5C0] is nonnull in SDR: 04238D3D stores bl=1 to [BF1A5B8] on every path through the scene setup, "
    "04238D43 compares [E7BBAAC] with it and 04238DFD (native scene attachment 7, fmt 0x1C usage 0x28) creates "
    "and publishes the color (04238EAA stores rax). r34-b observed [BF1A5C0]=fcc29d57b0. The r33-z1 'zero-only' "
    "premise saw only the 04238E97 xor predecessor."
)
NOT_SAMPLED = " Not sampled in r34-witness-b (capture stopped at row 181 before billboard/mesh draws)."

J = {
    "0113D118": ("closed",
        "r40-g3: the premise 'mode-1 tail is colorless' was wrong. " + BF1A5C0 + " Mode 1 (E7BBAAC=0): 0113CAE9..CAFF "
        "rbx=[BF1A5C0] (cmove on E7BBAAC==0, cmovne on mode&1), so the tail renders offscreen into the scene color and the "
        "walker 018E4582/50C1/51DC binds the same view (r13/r15=[BF1A5C0]). Native ordered UI therefore sees "
        "!pass.color_is_primary with pass.color = the scene color. Implemented: startup_output.rs "
        "skylinevice_record_regular_attachments mode-1 scene-color arm (scene attachment 7 -> RegularTarget, stock depth by "
        "identity, same preclear + selected clear as the mode-0 ordinary arm) and RegularTarget::sampled_color_binding "
        "(scene color sampled by the 02F5F0C0 composition). cargo check only; unrun."),
    "064B16E9": ("witness",
        "064B0F40 -> 03FCFE60 is a hash 0x6E413D11 keyed factory (037D2CA0), created on first use. Mode-zero refusal stays "
        "(typed). The reset list [0E3BD538] only runs after 0852FAC6 stored mode 0; first use after 08530BEA is not excluded "
        "statically. Witness (r36_c2_witness): hit of 064B0F40/03FCFE60 after 08530BEA with byte [0E384158]. Not observed in r34-b."),
    "040A78B8": ("witness",
        "040A7890 is the callback [obj+30h] stored at 020772C6, run by the B2-B5 keyed owner on first use; refusal at mode != 0 "
        "is typed. Not observed in r34-b. Witness: 040A7890 hits after 08530BEA with [0E384158]."),
    "040C3EF8": ("witness",
        "040C3AA0 (hash 0x27733C0D, A9-AA) observed once pre-ready in r34-b (g9 040C3B2F.. seven subcalls, ids 0xAA00A9, tid 7c1c) "
        "without a mode sample; no after-ready hit. Mode-zero check stays. Witness: 040C3AA0 hit after 08530BEA with [0E384158]."),
    "01982240": ("witness",
        "Slot +0x90 call site still unresolved statically (z3: no direct xref; registry loops call only slots 10..80). The producer "
        "runs before every frame job (0369E61A reads the snapshot 019822B0 writes). Witness: one bp at 01982240 recording the return word." + NOT_SAMPLED),
    "019826E7": ("witness",
        "xref scan (r40-g3): [0BDAF814] has exactly 6 RIP refs: 01982539 reset, 019826E8 the only live-count store, 02F36DEE read, "
        "036B7B6C/036B7D2E gates, 06F66B38 teardown zero. Count>0 needs a live item in pool [BDAF7F8]. Witness: dword [0BDAF814] and "
        "[[0BDAF7F8]+10h] at 036B7B6C." + NOT_SAMPLED),
    "00798B87": ("witness",
        "Allocator 007981B0 attaches the +148h proxy component per owner (scene data); which menu owners carry it is not decidable "
        "from code. Same witness as 019826E7."),
    "036B7DE5": ("witness",
        "Reached only with [0BDAF814] > 0 (036B7B6C skips the whole box tail at 0). Guard stays a typed refusal; native unlit effect "
        "(startup_unlit_boxes.rs decode + WVP rows) needs sv-shader pass-93 VS30/PS14 pipelines (r38 e-packages) before wiring. Witness: the count."),
    "036B83D9": ("witness",
        "Count-gated like 036B7DE5. Unit-mesh indexed draw: decode + WVP rows done in startup_unlit_boxes.rs; Vulkan recorder waits on "
        "sv-shader VS30/PS14 and the BF00F30 mesh. record_frame refuses rather than skips."),
    "036B8564": ("witness",
        "Count-gated; shape words 1..3 (meshes BF00F38/BF00F40/BF00F28) refuse in record_frame; recipes unrecovered. Witness: shape word [record+54h] of the first box."),
    "036B897C": ("witness",
        "Count-gated; per-record GPU event (EventWrite 0x39) = occlusion-style result; native contract is a Vulkan occlusion query per "
        "query_slot (UnlitBoxRecorder::record_box). Result consumer (item+4Ch/+4Dh) not walked."),
    "036B8D8B": ("witness",
        "Walked (r40-g3): reached only from the nonempty box exit (and 036B7D2E). It ends the event batch: [ctx+0xC]==1 -> mark [ev+0x38], "
        "[ev+0x40][slot]=1, ctx+12124=1; kind [ev+0x3A]==1 -> 8F69170(0x39) event write at [ev+0x50]+(slot<<8)+8, dec [ctx+490E8] and flush "
        "8F69110 when zero; kind 2 -> 8F68F40(0x28); then clears [ev+0x40][slot] and restores the CPU bound-state shadow "
        "(ctx+1221C/1221E/12228, dirty bits 123B0/123B2). The AGC calls are console DCB writes (not CPU-only); the shadow restore is stock-safe. "
        "Count-gated like 036B7DE5."),
}

Z4 = {
    "028C7274/028C72A4/028C72D0": "Material item builder 028C6E80 has no installer/native owner (xref: only witness scripts). Needs the final indirect-argument writer, pass/targets and a native indexed-indirect recorder (sv-shader pipeline). Witness: [item+58], [item+74] and the final count word after 028C7274/72F4.",
    "028C72EF/028C72F4/028C750F": "Local vs shared layout by item flag +0xA4 bit 2; base initializer/last writer unproved. Witness: flag, [head+48], [batch+38] at 028C72EF.",
    "028C7528/028C75AE": "Virtual targets of the batch setup are not lowered (no guessed callbacks). Witness: call target and inputs at both sites.",
    "028C7C49/028C84A4/028C84FC/028C8534/028C8564": "Exhausted/cold legacy branches of the producer; original retry/fallback kept. Witness: class, requested size, cursor/slot.",
    "06349DF5": "Native effect cell has no stock object; round-31 pipeline dependency (sv-shader). Witness: technique [rbp-0xC0], pipeline, attachments.",
    "0634A296/0634A2AA": "Side-owned shell reaching the shared call needs the native producer + pipeline. Witness: taken branch.",
    "0650A585": "Shell authored index/count presence. Witness 0650A58A mode and context pass.",
    "0650A662/00014774/0001478D": "Mode 2 indirect draw-enable gate (nonindexed 00014620). Witness: live 16-byte row, batch base, last writer.",
    "0650A7CC/00071AE1/00071B18": "Mode 1 indexed-indirect (00071980) gate; needs an indexed recorder. Witness: 24-byte row before/after the final count write.",
    "0411BCB6/0411BCC4": "Mounted selector exists and is not FF; FF fast exit preserved. Witness: mounted selector for the target profile.",
    "0411BCF8/0411BD25/0411BD29/0411BD2E": "Technique match publishes nine lane pairs; one shared root+view owner without console descriptors is to be written once the shader usage/layout matches. Witness: selector + lane roots.",
    "063398A0/06339A3D": "Visibility pass wrapper with live visibility resources. Witness: variant, bound alias, word pattern, scheduler order.",
    "002FECF0": "Pass pointer/flags gate; not a bypass target. Witness: [pass+8] child and +0x38 flags.",
    "002FF7BC/002FF7E6": "Phase-1 per-mesh visibility producer (ordinal, lane, count&0x7FFF, 0x2E). Witness: shader identity + same-root slot output.",
    "002FF2ED/00920F40/00920F81": "Phase 2 shader stage register range; lower to a native shader scalar. Witness: stage + range.",
    "002FF392/002FF3EF": "Dirty callback/descriptor masks pick the bind arm. Witness: callback/arg/dirty masks/pass.",
    "002FF324/002FF418/002FF437": "Phase-2 0xE0000000 draw-enable lane dispatch; producer/consumer pairing by {thread, remap, item, ordinal, generation}. Witness: same lane across 002FF7E6 and 002FF437.",
    "002FF4C1/002FBA6D/002FBB29": "Zero phase/absent mesh item fallback helper (real console paths). Witness: actual arm, mesh counts, pass.",
    "035095D4/035095E0": "Owned published+finalized lanes, layout bounds. Witness: layout +0x104/+0xD0/+0x138 and decoder result on the BB32 arm.",
    "06401496": "Side-owned BB32 needs typed native scene registration (sv-rt) before the legacy accesses; installed stop remains. Witness: split geometry, transforms, quota cells 0BDB7AEC/0BDCA9C0.",
    "064019E5/064021D0/064019F6/064021E1": "BB32 quota/source admission and ordered last use; depends on the sv-rt adapter. Witness: layout, pair transforms/material, consumer and generation.",
}
for k, note in Z4.items():
    J[k] = ("witness", note + NOT_SAMPLED)

CORR = {
    "0113CABF": ("closed", "stock-safe", "Mode 1 selects rbx=[BF1A5C0] (nonnull scene color), handled by the native mode-1 scene-color arm at 0113CB41. " + BF1A5C0),
    "0113CE94": ("closed", "native", "r13=[BF1A5C0] is the scene color in mode 1 (0113CE9B) and 0 after the handoff drain; phase 2 validates the title color, phase 3 the colorless post-drain arm."),
    "0113D77B": ("closed", "native", "Reached only with RBX==0 = post-drain transient mode 0. r40-g3 removed the BF1A5C0==0 requirement from the native token (stock fallback 064AA3C0(0) never reads it); with the scene color nonnull in both modes the old requirement refused the post-drain frame."),
    "0113D4B7": ("closed", "native", "Colorless rebind is the post-drain mode-0 arm only (r13==0); mode 1 rebinds the scene color through the phase-2 cut."),
    "0113D1FC": ("closed", "native", "RBX==0 (direct primary) only after the handoff drain; mode 1 has RBX=BF1A5C0 and takes the 02F5F0C0 composition arm (sampled scene color)."),
    "0113CB41": ("closed", "native", "Mode 1 + color==[BF1A5C0] -> scene-color ordinary arm (preclear primary, selected clear on the scene color, stock scene depth); token arm only post-drain."),
    "018E4582": ("witness", "stock-safe", "Corrected: mode 1 loads [BF1A5C0] (= pass color) into r13; mode 0 supplies 0. First mode-1 ordered bind must carry the scene color view (018E5080 sample)."),
    "018E50C1": ("witness", "stock-safe", "Corrected: mode 1 loads [BF1A5C0] into r15 (018E50CA); not mode-invariant."),
    "018E51DC": ("witness", "stock-safe", "Corrected: mode 1 loads [BF1A5C0]; not mode-invariant."),
}


def main():
    master = list(csv.DictReader(open(TARGET / "census/r24-gates-master.tsv", encoding="utf-8", newline=""), delimiter="\t"))
    rows = [r for r in master if r["pkg"] in ("z1", "z3", "z4")]
    out, seen = [], set()
    for r in rows:
        key = r["site_elf"]
        if key in J:
            status, note = J[key]
            kind = r["kind"]
        elif key in CORR:
            status, kind, note = CORR[key]
        else:
            if r["fix_status"].strip() in ("closed", "witness", "offmenu"):
                continue
            raise SystemExit(f"unjudged open row {r['pkg']} {key}")
        seen.add(key)
        row = {f: r[f] for f in FIELDS}
        row["fix_status"], row["kind"], row["note"] = status, kind, note
        row["observed_or_static"] = "static+r34b"
        out.append(row)
    assert set(J) <= seen, set(J) - seen
    with open(TARGET / "census/r40-gates-g3.tsv", "w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, FIELDS, delimiter="\t", lineterminator="\n")
        w.writeheader()
        w.writerows(out)
    print(len(out), Counter((r["pkg"], r["fix_status"]) for r in out))


IDA = [
    ("0x04238D43", "SceneColorCreateGate_E7BBAAC_vs_BF1A5B8",
     "r40-g3: cmp [E7BBAAC],bl with bl=1 (stored to BF1A5B8 at 04238D3D); jne -> 04238D9B creates [BF1A5C0] via 04238DFD; equal destroys it. SDR: BF1A5C0 nonnull."),
    ("0x04238EAA", "PublishSceneColor_BF1A5C0",
     "r40-g3: mov [BF1A5C0],rax; rax = 04238DFD result (nonnull) or 0 from 04238E97. Not zero-only."),
    ("0x0113CAE9", "RegularTailMode1SelectsSceneColor",
     "r40-g3: mode 1 / E7BBAAC==0: rbx=[BF1A5C0] (cmove/cmovne) = published scene color; mode 0 post-drain rbx=0 -> 0113D77B."),
    ("0x036B8D8B", "UnlitBoxTailEventEndAndStateRestore",
     "r40-g3: nonempty-list tail: event-write end (8F69170/8F68F40) + CPU bound-state shadow restore; gated by [0BDAF814]>0."),
]

if __name__ == "__main__":
    main()
    sys.path.insert(0, XREF_DIR)
    from xref import read
    ida = [dict(va=va, name=name, kind="comment", expected_bytes=read(int(va, 16), 8).hex(), comment=c) for va, name, c in IDA]
    json.dump(ida, open(TARGET / "ida-queue-r40-g3.json", "w"), indent=1)
    print(len(ida), "ida entries")
