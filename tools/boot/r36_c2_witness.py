#!/usr/bin/env python3
"""Generate a focused R36 c2 debugger witness profile, without launching retail.

Use instead of the broad r25 profile (same parser/IDs); specify the exact PE that
will boot. ELF VAs are translated by +0x10000. No renderer behavior is changed.
"""
from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

# Also work with `py -I` like the broad witness generator.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from r25_witness_gen import Emitter, Elf, G, PE_DELTA, Pe, W, d, decode, dump, q

MODE = f"by({G(0x0E384158)})"
REGULAR_VARIANT = f"by({G(0x0BF1A5B8)})"
MODE1 = f"({MODE} = 1)"
TLS = "poi(poi(@$teb+0x58)+8*dwo(retail+0xf621028))"
CTX = f"poi({TLS}+0x1318)"
POOL = f"poi({G(0x0BDAF7F8)})"
UNLIT_COUNT = f"dwo({G(0x0BDAF814)})"
PLACEMENT = 0x0852FEF2
REJOIN = 0x08530BC3


def witnesses():
    def p(va, tag, expect, *fields, cond=None, budget=1):
        return W("c2", va, tag, fields=list(fields), cond=cond, budget=budget, expect=expect)

    mode = d("transient_mode", MODE)
    variant = d("regular_variant", REGULAR_VARIANT)
    ret = q("caller_rva", "poi(@rsp)-retail")
    count = d("unlit_count", UNLIT_COUNT)
    ctx = q("ctx", CTX)
    bind_before = (q("ctx", "@rdi"), d("bound_count", "dwo(@rdi+0x1251c)"),
                   q("bound_slot0", "poi(@rdi+0x124d0)"))
    alias = G(0x0E3D1E60)
    selector = d("selector", f"by({G(0x0E3D1D48)})")
    return [
        p(0x0113D4B7, "regular_colorless_cut", "mov ecx, 1", mode, variant,
          q("color", "@r13"), q("depth", "@r14"), q("ctx", "@r15"), cond=MODE1),
        p(0x0113D118, "regular_ordered_walk", "call 0x31b6ba0", mode, variant, q("selected", "@rbx"), ctx, cond=MODE1),
        p(0x018E5080, "ordered_sdr_primary_loaded", "imul rcx, rbx", mode,
          q("primary", "@r13"), q("bank", f"poi({G(0x0E7BBB58)})"), cond=MODE1),
        p(0x01A1FFA0, "ordered_draw_entry", "push rbp", mode, variant, ret, ctx, cond=MODE1),
        p(0x01A1FFA1, "ordered_draw_bound", "mov rbp, rsp", ctx,
          d("bound_count", f"dwo({CTX}+0x1251c)"), q("bound_slot0", f"poi({CTX}+0x124d0)"), cond=MODE1),
        # The arena can claim the ordinary submission before the stock entry.
        p(0x00513FC3, "ordered_draw_producer", "call 0x1a1ffa0", mode, ctx,
          q("renderer", "@rdi"), q("record", "@rdx"), cond=MODE1),
        # Ordinary walker alternate-output and tail-fade producer cuts still
        # expose their requested bind even when the native owner skips 11EBD40.
        p(0x018E45CC, "ordered_alt_bind_request", "call 0x53084e0", mode,
          q("ctx", "@rdi"), d("requested_count", "@esi"), q("requested_slot0", "poi(@rdx)"), cond=MODE1),
        p(0x05252171, "ordered_fade_bind_a", "call 0x11ebd40", mode,
          q("ctx", "@rdi"), d("requested_count", "@esi"), q("requested_slots", "@rdx"), cond=MODE1),
        p(0x0525227D, "ordered_fade_bind_b", "call 0x11ebd40", mode,
          q("ctx", "@rdi"), d("requested_count", "@esi"), q("requested_slots", "@rdx"), cond=MODE1),
        # Return RVA attributes the first *actual* color binder; never infer
        # there was a binder on the ordered path from a hit elsewhere.
        p(0x011EBD40, "legacy_color_bind_entry", "push rbp", ret, mode, *bind_before,
          d("requested_count", "@esi"), q("requested_slots", "@rdx"), cond=MODE1, budget=3),
        p(0x064B0F40, "display_other_callback_mode1", "push rbp", mode, ret, d("event", "@edi"), cond=MODE1),
        p(0x040A7890, "b2_b5_other_callback_mode1", "push rbp", mode, ret, q("owner", "@rdi"), cond=MODE1),
        p(0x040C3AA0, "a9_aa_other_callback_mode1", "push rbp", mode, ret, q("owner", "@rdi"),
          d("width", "@esi"), d("height", "@edx"), cond=MODE1),
        p(0x0449D8C0, "row252_enqueue_gate", "cmp byte ptr", mode, ret),
        p(0x0472CCC0, "row252_job_mode_gate", "cmp byte ptr", mode, ret),
        p(0x0852FE10, "row252_job_begin", "push rbp", mode, ret, q("slots", f"poi({G(0x0E3D1F28)})")),
        p(PLACEMENT, "row252_first_nonempty_input", "call 0x8530c20", mode, q("frame", "@rbp"),
          q("slot", "@rdi"), q("rows", "@rsi"), q("count", "@rdx")),
        p(REJOIN, "row252_slot_continue", "mov r14, qword ptr", mode, q("frame", "@rbp"), q("slot", "poi(@rbx+0x18)")),
        p(0x08530BF1, "row252_ready_poststore", "mov rax, qword ptr [rax]", mode, q("frame", "@rbp")),
        p(0x01982240, "unlit_producer_entry", "push rbp", ret, q("view", "@rdi")),
        p(0x036B7B6C, "unlit_first_count", "cmp dword ptr", mode, count, q("pool", POOL)),
        p(0x036B7B73, "unlit_first_pool_live", "je 0x36b9071", mode, count,
          d("pool_live", f"dwo({POOL}+0x10)")),
        p(0x036B7D2E, "unlit_nonempty_consumer", "mov eax, dword ptr", mode, count, cond=f"({UNLIT_COUNT} != 0)"),
        p(0x028C6E80, "billboard_material_item", "push rbp", ret, q("owner", "@rdi"),
          q("item_bank", "@rsi"), q("batch", "@rdx"), d("flags", "@ecx"), q("arg4", "@r8"), q("arg5", "@r9")),
        p(0x028C7274, "billboard_indexed_publish", "mov qword ptr [r10 + 0x58]", q("item", "@r10"), q("slice", "@rcx")),
        p(0x028C72F4, "billboard_shared_reserve", "mov dword ptr [r10 + 0x74]", q("item", "@r10"),
          d("ordinal", "@edx"), q("shared", "poi(@rax+0x38)")),
        p(0x028C7B62, "billboard_item_publish", "mov qword ptr [rdi +", q("item", "@r10"),
          q("owner", "@rdi"), d("index", "@eax")),
        p(0x06349DF5, "billboard_material_technique", "mov rax, qword ptr", d("technique", "by(@rbp-0xc0)")),
        p(0x0650A58A, "billboard_draw_mode", "cmp eax, 1", d("mode", "@eax"), q("item", "@r15"),
          d("pass", "@r13d"), d("variation", "@r12d")),
        p(0x0650A662, "billboard_nonindexed_args", "call 0x14620", q("item", "@r15"),
          q("ctx", "@rdi"), q("arg", "@rsi"), *dump("arg", "@rsi", 2)),
        p(0x0650A7CC, "billboard_indexed_args", "call 0x71980", q("item", "@r15"),
          q("ctx", "@rdi"), q("arg", "@rsi"), *dump("arg", "@rsi", 3)),
        p(0x0411C226, "visibility_selector_exit", "mov", selector),
        p(0x002FF7BC, "visibility_producer_scalars", "call 0x1537b0", q("mesh", "@r12"), q("ctx", "@rdi"),
          d("ordinal", "dwo(@rsi)"), d("lane", "dwo(@rsi+4)"), d("item_count", "dwo(@rsi+8)"),
          q("write_alias", f"poi({alias}+8*dwo(@rsi+4))"), selector),
        p(0x002FF7E6, "visibility_producer_dispatch", "call 0x920b80", q("mesh", "@r12"), q("ctx", "@rdi"),
          d("groups_x", "@esi"), q("stage", "poi(@rdi+0x12118)")),
        p(0x002FF330, "visibility_consumer_lane", "mov r14, qword ptr", q("mesh", "@r12"),
          d("lane", "@eax"), q("root", "poi(@rcx+8*@rax)"), d("ordinal", "dwo(@rsp+8)")),
        p(0x002FF392, "visibility_mesh_callback", "call r8", q("target", "@r8"), q("arg", "@rdi")),
        p(0x002FF437, "visibility_consumer_indirect", "call 0x8f69150", q("root", "@r14"),
          d("offset", "@esi"), q("ctx", "@r15"), q("stage", "poi(@r15+0x12118)")),
        p(0x06401496, "billboard_bb32_geometry", "mov rcx, qword ptr", q("pair", "@rdx"),
          q("geometry0", "poi(@rdx+8)"), q("geometry1", "poi(@rdx+0x10)"),
          d("quota", f"dwo({G(0x0BDB7AEC)})"), d("selector", f"dwo({G(0x0BDCA9C0)})")),
        p(0x064019E5, "billboard_bb32_build", "call 0x1366fc0", q("geometry", "@rsi"), q("material", "poi(@rsp+0x50)")),
        p(0x064021D0, "billboard_bb32_update", "call 0x1366fc0", q("geometry", "@rsi"), q("material", "poi(@rsp+0x50)")),
        p(0x0837CF38, "audio_awc_lookup", "mov rax, qword ptr", q("stream", "@rbx"), q("source", "poi(@rbx+8)")),
        p(0x0837CF49, "audio_awc_header", "mov eax, dword ptr", q("stream", "@rbx"), q("header", "@rax"),
          d("magic", "dwo(@rax)"), d("count_flags", "dwo(@rax+8)"), budget=4),
        p(0x00B099D0, "audio_voice_factory", "push rbp", ret, d("format", "@edi"), d("channels", "@esi"), d("arg2", "@edx")),
        p(0x00B09BFE, "audio_opus_create_result", "test eax, eax", d("rc", "@eax"), q("voice", "@rbx")),
        p(0x00B09DFB, "audio_mp3_create_result", "test eax, eax", d("rc", "@eax"), q("voice", "@rbx")),
        p(0x08380210, "audio_ajm_codec_dispatch", "xor eax, eax", ret, q("decoder", "@rdi"), d("selector", "@esi")),
        p(0x0078ACBE, "audio_ajm_enqueue_result", "test eax, eax", d("rc", "@eax")),
        p(0x00ADA59A, "audio_ajm_batch_start", "xor ecx, ecx", d("rc", "@eax")),
        p(0x00ADAE65, "audio_ajm_batch_wait", "test eax, eax", d("rc", "@eax")),
        p(0x0078AB28, "audio_ajm_pcm_publish", "add dword ptr", q("voice", "@rdi"), q("ring", "@rcx"),
          d("produced", "@r13d"), d("ring_fill_before", "dwo(@rcx+8)")),
    ]


def placement_status(pe: Pe) -> int | None:
    """Byte-qualify the first instruction after the placement bridge returns."""
    site = PLACEMENT + PE_DELTA
    cut = pe.read(site, 5)
    if cut == bytes.fromhex("e8290d0000"):
        return None  # stock planner has a pointer result, not a Rust status
    if cut is None or cut[0] != 0xE9:
        raise ValueError("unrecognized row252 planner detour")
    entry = site + 5 + struct.unpack_from("<i", cut, 1)[0]
    body = entry + 0xC1
    code = pe.read(body, 43)
    if (code is None or code[:12] != bytes.fromhex("4889d14889f24889fe488d3d")
            or code[16:21] != bytes.fromhex("c5f877ff15")
            or code[25:30] != bytes.fromhex("83f8010f84")
            or code[34:39] != bytes.fromhex("83f8030f85")):
        raise ValueError("unrecognized row252 placement bridge ABI")
    success = body + 34 + struct.unpack_from("<i", code, 30)[0]
    terminal = success + 0xB6
    jump = pe.read(terminal, 5)
    if jump is None or jump[0] != 0xE9 or terminal + 5 + struct.unpack_from("<i", jump, 1)[0] != REJOIN + PE_DELTA:
        raise ValueError("unrecognized row252 native continuation")
    return body + 25


# These exact pre-operation cuts may be detoured; register operands still
# describe the engine request. Other probes require stock bytes at the sample.
PATCH_START = {0x00513FC3, 0x0113D4B7, 0x018E45CC, 0x05252171, 0x0525227D,
               PLACEMENT, 0x0650A662, 0x0650A7CC, 0x06401496}


class FocusedEmitter(Emitter):
    def __init__(self, elf: Elf, pe: Pe, row252_js: Path | None):
        super().__init__(elf, pe)
        self.row252_js = row252_js
        if self.row252_js is not None:
            self.lines.extend((f".scriptload {self.row252_js.as_posix()}", "dx @$row252Check()"))

    def guarded(self, head, fields):
        cmd = super().guarded(head, fields)
        if self.row252_js is not None and head.endswith(" tag=row252_first_nonempty_input"):
            # Keep full row decode on the *same* one-shot as the scalar input.
            cmd += "; dx @$row252Input()"
        return cmd


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--elf", type=Path, required=True)
    ap.add_argument("--pe", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--manifest", type=Path, required=True)
    ap.add_argument("--row252-rows", action="store_true", help="also collect full rows at the first nonempty planner call")
    args = ap.parse_args()
    row252_js = None
    if args.row252_rows:
        row252_js = Path(__file__).resolve().parents[1] / "title-startup/ps5-row252-placement-witness.js"
        if not row252_js.is_file() or any(ch.isspace() or ch in ';"' for ch in row252_js.as_posix()):
            ap.error("row252 witness JS must be at a debugger-safe path with no spaces")
    elf, pe = Elf(args.elf), Pe(args.pe)
    em = FocusedEmitter(elf, pe, row252_js)
    for w in witnesses():
        ins = decode(elf, w.site)
        if ins is None or w.expect not in (ins.mnemonic + " " + ins.op_str):
            ap.error(f"ELF {w.site:08X}: unexpected instruction (expected {w.expect})")
        status, _ = em.classify(w.site, ins.size)
        # A drifted site is not silent: mark it NOT_ARMED. In particular do
        # not relocate an after-load sample to a detour/input where the
        # sample registers do not represent the same operation.
        if status != "stock" and (w.site not in PATCH_START or status != "patch-start"):
            head = f"pkg=c2 site={w.site:08X} tag={w.tag}"
            em.lines.append(f".echo R25W_NOT_ARMED {head} reason=staged-site-drift")
            em.manifest.append(["c2", f"{w.site:08X}", w.tag, "", "", "", "site", str(w.budget),
                                "inside-patch", "", ";".join(n for n, _, _ in w.fields), "no input relocation"])
        else:
            em.add(w)
    try:
        status_rva = placement_status(pe)
    except ValueError as exc:
        ap.error(str(exc))
    if status_rva is not None:
        bid = em.bp_id()
        addr = f"retail+0x{status_rva:x}"
        head = "pkg=c2 site=0852FEF2 tag=row252_native_status"
        fields = [d("status", "@eax"), q("frame", "@rbp"), q("slot", "poi(@rbx+0x18)")]
        status_bytes = pe.read(status_rva, 8)
        if status_bytes is None:
            ap.error("row252 owner-return window not in the PE")
        check = em.byte_check(addr, status_bytes)
        em.lines.append(f'.if ({check}) {{ bp{bid} {addr} "{em.guarded(head, fields)}; bc {bid}; gc" }}'
                        f' .else {{ .echo R25W_NOT_ARMED {head} reason=bytes }}')
        em.manifest.append(["c2", "0852FEF2", "row252_native_status", "", hex(status_rva), str(bid),
                            "owner-return", "1", "patch-start", "", "status;frame;slot", "EAX before thunk restore"])
    if em.errors:
        ap.error("; ".join(em.errors))
    cols = "pkg site_elf tag bp_elf bp_rva bp_id role budget generation_status counter fields note".split()
    args.manifest.write_text("\n".join("\t".join(r) for r in [cols] + em.manifest) + "\n", encoding="utf-8")
    # The r25 parser recognizes this armed marker; no interfering pseudo-registers
    # or breakpoint IDs from the broad r25 profile are permitted in this run.
    args.out.write_text("\n".join(em.lines + [".echo R25W_WITNESS_ARMED"]) + "\n", encoding="ascii")
    print(f"wrote {len(em.manifest)} c2 witness rows; row252 native status RVA: {status_rva and hex(status_rva)}")


if __name__ == "__main__":
    main()
