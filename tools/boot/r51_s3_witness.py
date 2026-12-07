#!/usr/bin/env python3
"""Round 51 s3 debugger witness: reach/value probes for the open s10/u4/t12/t3 rows.

Same parser/IDs as the r25 profile (use instead of it, or concatenate after it with a
disjoint breakpoint range via --bp-first). Never launches the title; generation reads the
ELF and the staged PE only. ELF VAs are translated by +0x10000.

Why these probes (static proofs in target/handoff-r51-s3.md):
  * u4 G5 ring chain 0134FDAC..013500A4 is dominated by the ring-table count [0C099EA8] > 0 at
    0134FC00..0134FC08 and the per-entry key/shell gates at 0134FC24..0134FC45.
  * weathering selections 0134F1F6/0134F3F4 sit behind the three gates at 0134F0AB..0134F0D7.
  * billboard 0134F8B4/0134F931/0134FBBE sit behind [0BF2AF40] != 0 (0134F7EE) or the F931 rejoin.
  * 0134EF90 has no direct caller (job callback registered by 019174A0): its entry must be seen.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

import sys as _symbols_sys
_symbols_sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
from installers.symbols import sym as _symbol

sys.path.insert(0, str(Path(__file__).resolve().parent))
from r25_witness_gen import Emitter, Elf, G, PE_DELTA, Pe, W, d, decode, q  # noqa: E402

# Cells decoded from the ELF (rip-relative operands verified against retail.exe stock bytes).
RING_COUNT = 0x0C099EA8      # int; static init 03A6DAF0 adds three entries (stride 0x18)
RING_TABLE = 0x0C099E60      # entry: +0 owner key, +8 readback shell, +0x10 u32
BB_ROOT = 0x0BF2AF40         # billboard root gate (0134F7EE)
BB_COUNT = 0x0BF2AF84
BB_SEL = 0x0BF2AF48
SEM_AUX2 = 0x0C14EFA0        # 0134FE34 semantic word (gate table u4)
ROOT_PTR = 0x0CDE6B10        # [*(ptr)+8] is the legacy root used by 0023F890 at 0134FE34


def _ripcell(elf: Elf, va: int) -> int:
    """Absolute ELF VA of the rip-relative memory operand of the instruction at va."""
    ins = decode(elf, va)
    if ins is None or "rip" not in ins.op_str:
        raise ValueError(f"{va:08X}: no rip operand")
    disp = int(ins.op_str.split("rip + ")[1].split("]")[0], 16)
    return ins.address + ins.size + disp


def witnesses(elf: Elf):
    def p(va, tag, expect, *fields, cond=None, budget=1):
        return W("s3", va, tag, fields=list(fields), cond=cond, budget=budget, expect=expect)

    ret = q("caller_rva", "poi(@rsp)-retail")
    w_a, w_b, w_c = (_ripcell(elf, a) for a in (0x0134F0AB, 0x0134F0C2, 0x0134F0CF))
    sem_root = f"poi(poi({G(ROOT_PTR)})+8)"
    ring = []
    for i in range(3):
        base = f"{G(RING_TABLE)}+0x{i * 0x18:x}"
        ring += [q(f"ring{i}_key", f"poi({base})"), q(f"ring{i}_shell", f"poi({base}+8)")]
    return [
        # u4 reach: the job callback has no direct caller.
        p(_symbol("WitnessR51S3WitnessU4FrameJobEntry1"), "u4_frame_job_entry", "push rbp", ret, q("shell", "@rdi"),
          d("flags5e00", "dwo(@rdi+0x5e00)")),
        p(_symbol("WitnessR51S3WitnessU4WeatheringGates2"), "u4_weathering_gates", "cmp byte ptr", d("gate_a", f"by({G(w_a)})"),
          d("gate_b", f"by({G(w_b)})"), q("gate_c", f"poi({G(w_c)})")),
        p(_symbol("FrameJobBillboardRootGate"), "u4_billboard_root_gate", "cmp qword ptr", q("root", f"poi({G(BB_ROOT)})"),
          d("count", f"dwo({G(BB_COUNT)})"), d("selector", f"by({G(BB_SEL)})")),
        p(_symbol("WitnessR51S3WitnessU4BillboardDispatch4"), "u4_billboard_dispatch", "call 0x920b80", q("ctx", "@rdi"),
          d("groups_x", "@esi"), d("groups_y", "@edx"), d("groups_z", "@ecx"), ret),
        # ring loop head (count and entries before any per-entry gate).
        p(_symbol("WitnessR51S3WitnessU4RingLoopHead5"), "u4_ring_loop_head", "mov r12, qword ptr", d("ring_count", f"dwo({G(RING_COUNT)})"), *ring),
        p(_symbol("WitnessR51S3WitnessU4RingEntryKey6"), "u4_ring_entry_key", "test rcx, rcx", d("index", "@ebx"), q("key", "@rcx"), budget=3),
        p(_symbol("WitnessR51S3WitnessU4RingSelect7"), "u4_ring_select", "mov r13, qword ptr", d("index", "@ebx"), q("shell", "@rsi"),
          q("slot_root", "poi(@rsi+@rdx*8+0x58)"), q("instance", "@r14"), q("holder", "@r15"), budget=3),
        p(_symbol("WitnessR51S3WitnessU4Aux1Binder8"), "u4_aux1_binder", "call 0x92e0d0", q("ctx", "@rdi"), d("lane", "@esi"), d("edx", "@edx")),
        p(_symbol("WitnessR51S3WitnessU4Aux2Bookkeeping9"), "u4_aux2_bookkeeping", "call 0x23f890", q("ctx", "@rdi"), q("root", "@rdx"),
          q("range", "@rcx"), d("access", "@r8d"), d("semantic", f"dwo({G(SEM_AUX2)})"),
          q("legacy_root", sem_root)),
        p(_symbol("WitnessR51S3WitnessU4Aux2Binder10"), "u4_aux2_binder", "call 0x92e0d0", q("ctx", "@rdi"), d("lane", "@esi")),
        p(_symbol("WitnessR51S3WitnessU4SelectPass11"), "u4_select_pass", "mov rdi, qword ptr", q("instance", "@r14"),
          d("selector2c8", "dwo(@r14+0x2c8)"), d("flagsc0", "dwo(@r14+0xc0)"),
          q("effect_cell", "poi(@r14+0xc68)")),
        p(_symbol("WitnessR51S3WitnessU4MaterialProgram12"), "u4_material_program", "call 0x1351ec0", q("holder", "@rdi"), q("ctx", "@rsi"),
          q("program", "@rdx")),
        p(_symbol("WitnessR51S3WitnessU4RingDispatch13"), "u4_ring_dispatch", "call 0x920b80", q("ctx", "@rdi"), d("groups_x", "@esi"),
          d("groups_y", "@edx"), d("groups_z", "@ecx"), d("count228", "dwo(@r14+0x228)")),
        p(_symbol("WitnessR51S3WitnessU4CompletionA14"), "u4_completion_a", "call 0x8534ea0", q("ctx", "@rdi"), q("arg", "@rsi"),
          d("ctx_word", "dwo(@rbx+0xc)")),
        p(_symbol("WitnessR51S3WitnessU4CompletionB15"), "u4_completion_b", "call 0x8534ea0", q("ctx", "@rdi"), d("ctx_word", "dwo(@rbx+0xc)")),
        p(_symbol("WitnessR51S3WitnessU4CleanupCallback16"), "u4_cleanup_callback", "call rcx", q("target", "@rcx"), ret),
        # Not needed when 024A045D never passes (empty culling path); kept for the nonempty case.
        p(_symbol("scheduledCullingNonemptyFrontier"), "s10_culling_nonempty", "cmp qword ptr", q("owner", "@rdi"),
          d("count196", "dwo(@rdi+0x196)")),
    ]


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--elf", type=Path, required=True)
    ap.add_argument("--pe", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--manifest", type=Path, required=True)
    args = ap.parse_args()
    elf, pe = Elf(args.elf), Pe(args.pe)
    em = Emitter(elf, pe)
    for w in witnesses(elf):
        ins = decode(elf, w.site)
        if ins is None or w.expect not in (ins.mnemonic + " " + ins.op_str):
            ap.error(f"ELF {w.site:08X}: unexpected instruction (expected {w.expect})")
        em.add(w)
    if em.errors:
        ap.error("; ".join(em.errors))
    cols = "pkg site_elf tag bp_elf bp_rva bp_id role budget generation_status counter fields note".split()
    args.manifest.write_text("\n".join("\t".join(r) for r in [cols] + em.manifest) + "\n", encoding="utf-8")
    args.out.write_text("\n".join(em.lines + [".echo R25W_WITNESS_ARMED"]) + "\n", encoding="ascii")
    print(f"wrote {len(em.manifest)} s3 witness rows")


if __name__ == "__main__":
    main()
