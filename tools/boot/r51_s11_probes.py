"""r51 s11: exact probe specs for the witness-only gate rows in the first half (by ELF address) of r24-gates-master.tsv.

Diagnostic only. r25_witness_gen.py on restructure/r21 is AT CAPACITY: spec() needs 763 breakpoint IDs of the 799 in
4200-4998 and runs out of $t pseudo-registers at spec 513/522 ("no pseudo-register left for c1 row181_box_draw_counts"),
so these probes are NOT appended to spec(). They are emitted as their own profile with a disjoint range:

    py -3.12 -I tools/boot/r51_s11_probes.py [--pe <staged retail.exe>] [--out tools/boot/r51-s11-witness.cdb]

BP IDs 5200-5379, counters $u0-$u4 ($u5-$u9 and 5400+ are left for s12; ps5-menu.cdb/r25 use only $t*). Load it as the
-ExtraCdb profile of a witness boot that does not also load r25-witness.cdb (or, once r25 is split, append the file body).
Emitted lines are 'R25W pkg=s11 ...' so tools/boot/r25_witness_parse.py reads them unchanged.
Every site is an ELF VA. Specs use the generator's own decode/`expect` check, byte guard and $vvalid read guards.
Spec = (site, tag, pkgs-that-need-it, kind, budget, cond, expect, fields, note). Registers are the SysV
registers live AT the site instruction (entry sites: rdi.. are the arguments).
Reproduce: py -3.12 -I tools/census/r51_s11_decide.py  (writes census/r51-gates-s11.tsv, checks every site decodes).
"""
from __future__ import annotations

import struct
from pathlib import Path

import sys as _symbols_sys
_symbols_sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
from installers.symbols import sym as _symbol

ELF_PATH = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")


def _rip_target(site: int) -> int:
    """Absolute VA of the rip-relative operand of the instruction at `site` (decoded from the original ELF)."""
    import capstone  # noqa: PLC0415
    b = ELF_PATH.read_bytes()
    phoff, = struct.unpack_from("<Q", b, 0x20)
    ent, num = struct.unpack_from("<HH", b, 0x36)
    for i in range(num):
        t, fl, off, va, pa, fsz, msz, al = struct.unpack_from("<IIQQQQQQ", b, phoff + i * ent)
        if t == 1 and va <= site < va + fsz:
            code = b[off + site - va: off + site - va + 16]
            md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
            md.detail = True
            ins = next(md.disasm(code, site))
            for op in ins.operands:
                if op.type == capstone.x86.X86_OP_MEM and op.mem.base == capstone.x86.X86_REG_RIP:
                    return ins.address + ins.size + op.mem.disp
    raise ValueError(f"{site:08X}: no rip-relative operand")


def s11_specs(W, q, d, dump, cells, G):
    out: list = []
    a = out.append
    ARGS = [q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx")]
    RET = q("ret0", "poi(@rsp)-retail")
    E384158 = ("w384158", 0x0E384158, "d")
    HDR = [("wE7BBAAC", 0x0E7BBAAC, "d"), ("wE7BBBB4", 0x0E7BBBB4, "d"), ("qA3E9CC0", 0x0A3E9CC0, "q")]
    BF1A = [("qBF1A5B0", 0x0BF1A5B0, "q"), ("qBF1A5B8", 0x0BF1A5B8, "q"), ("qBF1A5C0", 0x0BF1A5C0, "q"),
            ("qBF1A5C8", 0x0BF1A5C8, "q"), ("qBF1A428", 0x0BF1A428, "q")]
    DIRTY = lambda base: [q("ctx", base), q("cb121A0", f"poi({base}+0x121a0)"), q("cb121A8", f"poi({base}+0x121a8)"),
                          q("dirty", f"poi({base}+0x12118)")]
    note = lambda s: f"r51-s11: {s}"

    # ---- row-189 stage reachability (decides ~250 v3 descendant rows with ONE value; see handoff) ----------------
    a(W("s11", _symbol("WitnessR51S11ProbesStage03c5e130Entry1"), "stage_03C5E130_entry", expect="cmp edi, 2", fields=[d("edi", "@edi"), RET], budget=1,
        note=note("row-189 stage A entry: edi must be 2 and the caller must be 081E7748 (mode 2)")))
    a(W("s11", _symbol("MenuWitnessStage03c5e130KeyLookup"), "stage_03C5E130_key_lookup", expect="cmp eax, 0x3fffff", fields=[d("eax_masked", "@eax")],
        note=note("eax&3FFFFF after key 0C9AD40B69506190 lookup: != 3FFFFF = hit (publishes E7912B0 at 03C5E179, no descendant "
                  "row runs); == 3FFFFF = miss -> drain 03C5E18D")))
    a(W("s11", _symbol("WitnessR51S11ProbesStage03c5e130MissDrain3"), "stage_03C5E130_miss_drain", expect="call 0x21d14a0", fields=[RET], note=note("miss drain entered")))
    a(W("s11", _symbol("WitnessR51S11ProbesStage03c5e130Retry4"), "stage_03C5E130_retry", expect="and eax, 0x3fffff", fields=[d("eax", "@eax")],
        note=note("post-drain retry value; still 3FFFFF = descendants run with an unpublished key")))
    a(W("s11", _symbol("WitnessR51S11ProbesStage03c589f0Entry5"), "stage_03C589F0_entry", expect="push rbp", fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), RET],
        note=note("row-189 stage B entry; caller must be 03C58D84/03C58E10 for the 025D3360 rows")))
    a(W("s11", _symbol("WitnessR51S11ProbesAf115AggregateCall6"), "af115_aggregate_call", kind="call", expect="call 0x8f68f80", budget=1,
        note=note("sender of the pending span captured with the stage key (03DA6156 is the exact sender)")))

    # ---- deferred/command-span -----------------------------------------------------------------------------------
    a(W("s11", _symbol("ProcessDeferredRendererOperations"), "y5_deferred_drain_entry", expect="push rbp", budget=4, fields=ARGS + [RET],
        note=note("first nonempty deferred drain: rdi=ctx/queue; record count/kinds from the args and caller")))
    a(W("s11", _symbol("RendererDrawIndexed"), "s10_reader_pipeline_key_entry", expect="push rbp", budget=2, fields=ARGS + [RET],
        note=note("first reader provider draw: join with the reader_pipeline_key stderr line")))
    a(W("s11", _symbol("WitnessR51S11ProbesG1LegacyDcbSpan9"), "g1_legacy_dcb_span", expect="mov qword ptr [rbp - 0x88], r8", cond="@r10d != 0",
        fields=[d("r10d", "@r10d"), q("r8", "@r8"), q("rdi", "@rdi"), q("rsi", "@rsi"), q("caller", "poi(@rbp+8)-retail")],
        note=note("nonzero raw DCB span reaching the legacy rollover descendant; caller names the unclaimed path")))
    for site, tag in [(0x00253BA5, "acb_partial_flush"), (0x00253BC0, "acb_acquire_memory"), (0x00265D2C, "acb_job_label_wait_a"),
                      (0x024A01BA, "acb_job_label_wait_b"), (0x0315F053, "acb_job_label_wait_c"), (0x032366E1, "acb_job_label_wait_d")]:
        a(W("s11", site, tag, kind="call", budget=2, post=False, expect="call 0x8f6",
            fields=[q("r14", "@r14"), q("r15", "@r15"), q("job50", "poi(@r15+0x50)"), q("ctx48BE0", "poi(@r14+0x48be0)")],
            note=note("first ACB site hit: lane/ctx/job; compare/reference/current for label waits come from the call args")))
    a(W("s11", _symbol("WitnessR51S11ProbesG1LegacyPoolPopInline10"), "g1_legacy_pool_pop_inline", expect="mov rbx, qword ptr [rip", fields=[q("rdi", "@rdi"), RET, q("cell3BEC80", "poi(%s)" % G(_symbol("WitnessR51S11ProbesG79")))],
        note=note("legacy pool pop 0011FFF0: caller chain (0148C511 / 025D1FD3 / 025D21F9); INT41 at 00120072 follows with an empty pool")))
    a(W("s11", _symbol("StateFlushSiteShBind"), "x3_bind_map_entry", expect="push rbp", fields=ARGS + [RET],
        note=note("one bound pass: SRT pointer = user dword 0 (rdi/rsi); record image SRT offsets from its first 0x40 bytes")))

    # ---- row-189 indirect draw / visibility (mesh path) ----------------------------------------------------------
    a(W("s11", _symbol("WitnessR51S11ProbesZ4PassFlagsInt4112"), "z4_pass_flags_int41", expect="int 0x41",
        fields=[q("r15", "@r15"), q("passchild", "poi(poi(@r15+0x121d8)+8)"), q("flags38", "poi(poi(poi(@r15+0x121d8)+8)+0x38)")],
        note=note("fires only when the gate FAILS (no [pass+8] child or expected bits absent from +0x38 &03000000_00000000)")))
    a(W("s11", _symbol("WitnessR51S11ProbesY3Z4DrawScalarUpdate13"), "y3_z4_draw_scalar_update", kind="call", expect="call 0x920e20", budget=2,
        fields=[d("rec7C", "dwo(@rsp+0x7c)"), q("r15", "@r15"), q("stage", "poi(@r15+0x20)")],
        note=note("state setup before the phase-2 draw: record index [rsp+7C], stage/regs")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ4Phase2Lane14"), "z4_phase2_lane", expect="lea rcx, [rip", budget=4,
        fields=[q("r15", "@r15"), d("lane", "@eax"), q("mask49068", "poi(@r15+0x49068)"),
                q("lane_root", f"poi({G(_symbol("WitnessR51S11ProbesG80"))}+@rax*8)"), q("args_base", f"poi(poi({G(_symbol("WitnessR51S11ProbesG80"))}+@rax*8)+0x18)")],
        note=note("remapped lane in eax and its E3D1E10 root; join to 002FF7E6 (producer) by lane+ordinal")))
    a(W("s11", _symbol("WitnessR36C2WitnessVisibilityMeshCallback39"), "y3_w2_z4_prepare_callback", kind="call", expect="call r8", budget=2,
        fields=DIRTY("@r15"),
        note=note("R8 callback (target_rva), live ctx, dirty word and callback arg; empty dirty mask never reaches this call")))
    a(W("s11", _symbol("WitnessR51S11ProbesY3DirtyFlush16"), "y3_dirty_flush", kind="call", expect="call 0x129bb0", budget=2,
        fields=[q("r12", "@r12"), q("r13", "@r13"), q("r15", "@r15"), q("dirty", "poi(@r15+0x12118)")],
        note=note("dirty mask (r13) and eligible-set (r12) before 00129BB0")))
    a(W("s11", _symbol("WitnessR51S11ProbesY3W2C2SetBaseIndirect17"), "y3_w2_c2_set_base_indirect", kind="call", expect="call 0x8f69180", budget=2,
        fields=[q("r14", "@r14"), q("args_base", "poi(@r14+0x18)"), q("r15", "@r15"), q("mask49068", "poi(@r15+0x49068)"),
                q("ctx12610", "poi(@r15+0x12610)")],
        note=note("[r14+18] GPU args base and 49068 draw mask; pair with 002FF437 and 002FF7E6")))
    a(W("s11", _symbol("WitnessR36C2WitnessVisibilityConsumerIndirect40"), "y3_w2_c2_draw_indirect", kind="call", expect="call 0x8f69150", budget=2,
        fields=[q("off_r8", "@r8"), q("r14", "@r14"), q("args_base", "poi(@r14+0x18)"), q("r15", "@r15"),
                q("slot0", "poi(poi(@r14+0x18)+@r8*0n32)"), q("slot1", "poi(poi(@r14+0x18)+@r8*0n32+8)"),
                q("slot2", "poi(poi(@r14+0x18)+@r8*0n32+0x10)"), q("mask49068", "poi(@r15+0x49068)")],
        note=note("indirect draw consumer: r8<<5 = argument offset; 32-byte slot contents; count must be written, not inferred")))
    a(W("s11", _symbol("WitnessR51S11ProbesY3Z4PostDrawBookkeeping19"), "y3_z4_post_draw_bookkeeping", kind="call", expect="call 0x2fba00", budget=2,
        fields=[q("local40", "poi(@rsp+0x40)"), q("r14", "@r14"), q("r15", "@r15")],
        note=note("[rsp+40] != 0 selects the bookkeeping helper; its first branch decides plain vs emitting")))
    a(W("s11", _symbol("WitnessR36C2WitnessVisibilityProducerScalars36"), "c2_z4_visibility_args", kind="call", expect="call 0x1537b0", budget=2,
        fields=[q("r12", "@r12"), d("sel_w8", "dwo(@r12+8)"), q("r13", "@r13"), q("r15", "@r15")],
        note=note("phase-1 visibility argument producer: selector word, mesh (r12), ordinal/lane (r13); dispatch is 002FF7E6")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ3PoolItemAlloc21"), "z3_pool_item_alloc", expect="mov rcx, qword ptr [rip", budget=2,
        fields=[d("cx", "@cx"), d("al", "@al"), q("rbx", "@rbx"), q("r15", "@r15"),
                q("pool", f"poi({G(_symbol("WitnessR36C2WitnessG4"))})"), q("freelist", f"poi(poi({G(_symbol("WitnessR36C2WitnessG4"))})+0x18)"), d("count", f"dwo({G(_symbol("WitnessR36C2WitnessG5"))})")],
        note=note("each allocation attaches the +148h proxy; first hit proves a menu owner carries it")))
    a(W("s11", _symbol("WitnessR51S11ProbesU4DispatchDirtyCallback22"), "u4_dispatch_dirty_callback", kind="call", expect="call r8", budget=2,
        fields=[q("cb121A0", "poi(@rdi+0x121a0)"), q("cb121A8", "poi(@rdi+0x121a8)"), q("dirty", "poi(@rdi+0x12118)")],
        note=note("indirect R8 callback with RDI=ctx RSI=dirty RDX=userdata; caller via the call frame (ret0)")))

    # ---- regular frame tail / UI ---------------------------------------------------------------------------------
    a(W("s11", _symbol("BindRetailRegularSelectedColor"), "y4_g1_alternate_bind", kind="call", expect="call 0x11ebd40", budget=1,
        fields=cells(*HDR) + [q("r13", "@r13"), q("r14", "@r14"), q("r15", "@r15")],
        note=note("first branch into the alternate (UD2) legacy bind arm: E7BBAAC/E7BBBB4/A3E9CC0 and the attachment pair")))
    a(W("s11", _symbol("RegularAliasCameraCutAnchor4"), "y4_g1_alternate_post_clear_camera", kind="call", expect="call 0x136ae0", budget=1,
        fields=cells(*HDR) + [q("r13", "@r13"), q("r14", "@r14"), q("r15", "@r15")],
        note=note("first branch into the alternate post-clear camera arm (same gate as 0113CC76)")))
    a(W("s11", _symbol("WitnessR51S11ProbesC2ColorlessRebind25"), "c2_colorless_rebind", kind="call", expect="call 0x11ebd40", budget=1,
        fields=cells(E384158) + [q("r13", "@r13"), q("r14", "@r14"), q("r15", "@r15")],
        note=note("colorless regular rebind input: r13==0 was tested at 0113CF0B; record r13/r14/r15 and E384158")))
    a(W("s11", _symbol("WitnessR51S11ProbesG1StockDrainA26"), "g1_stock_drain_a", kind="call", expect="call 0x2de7c10", budget=2,
        fields=cells(("w3BD3D8", 0x0E3BD3D8, "d"), ("w3BD3DC", 0x0E3BD3DC, "d")), note=note("stock drain retiring the CPU ring: ring words")))
    a(W("s11", _symbol("WitnessR51S11ProbesG1StockDrainB27"), "g1_stock_drain_b", kind="call", expect="call 0x2de7c10", budget=2,
        fields=cells(("w3BD3D8", 0x0E3BD3D8, "d"), ("w3BD3DC", 0x0E3BD3DC, "d")), note=note("stock drain retiring the CPU ring: ring words")))
    a(W("s11", _symbol("UiCompositeSitesSite41"), "c2_color_binder_entry", expect="push rbp", budget=3,
        fields=ARGS + [RET, d("bound_count", "dwo(@rdi+0x1251c)"), q("slot0", "poi(@rdi+0x124d0)")],
        note=note("first same-thread in-root binder: caller (ret0), ESI, RDX array, bound count and slot0")))
    a(W("s11", _symbol("WitnessR51S11ProbesC2SdrDisplayBank29"), "c2_sdr_display_bank", expect="mov r13, qword ptr [r13]", fields=cells(E384158) + [q("slot_addr", "@r13"),
        q("r13_next", "poi(@r13)")], note=note("display bank slot address ([E7BBB58]+8*[E7BB968]) and the target loaded; r13 final read at 018E5080")))
    a(W("s11", _symbol("BindRenderConfigurationToContext"), "s10_menu_pipeline_entry", expect="push rbp", budget=2, fields=ARGS + [RET],
        note=note("first menu provider per-state pipeline build; join with the menu_pipeline_key stderr line")))
    a(W("s11", _symbol("DrawRetailUiPreparedPrimitiveBatches"), "c2_y5_ordered_ui_draw_ingress", expect="push rbp", budget=3,
        fields=ARGS + [RET, d("bound_count", "dwo(@rdi+0x1251c)"), q("slot0", "poi(@rdi+0x124d0)"), d("flags5C", "dwo(@rdi+0x5c)"),
                       d("rows40", "dwo(@rsi+0x40)")],
        note=note("first nonempty Scaleform ingress: ctx bound color count/slot0, row count (rsi+40), same-TID draw 01A2043B")))
    a(W("s11", _symbol("SfPublishSitesAnchor11"), "v5_variant_ring_tail", expect="mov r15, qword ptr [r14 + 0x12118]", budget=2,
        fields=[q("r14", "@r14"), q("ring_hdr", "poi(@r14+0x12118)"), d("hdr_word", "dwo(poi(@r14+0x12118))")],
        note=note("ring command header at the first variant draw (tail 01A2127B)")))
    a(W("s11", _symbol("MenuWitnessR63WindF10Enqueue"), "z2_late_alias_view", expect="mov rcx, qword ptr [rip", budget=2,
        fields=[q("r13", "@r13"), d("w18", "dwo(@r13+0x18)"), q("q10", "poi(@r13+0x10)"), RET],
        note=note("late F08/F10 enqueue: item r13, generation word +18, image +10")))

    # ---- weathering / billboard frame job ------------------------------------------------------------------------
    for site, tag, ex in [(0x0134F721, "u4_pre_ring_effect_lookup", "mov rdi, qword ptr [rip"),
                          (0x01350927, "u4_later_named_scope_owner", "mov rdi, qword ptr [rip")]:
        a(W("s11", site, tag, expect=ex, fields=[d("bl", "@bl"), q("rsi", "@rsi"), q("effect_cell", f"poi({G(_rip_target(site))})")],
            note=note("first entry of the arm: the effect cell it loads (0B10CB50 / 0BF68958 family)")))
    a(W("s11", _symbol("Row180PhG2InlineAnchor109"), "u4_c28_billboard_stream_reader", expect="mov r15, qword ptr [rdi + rdx*8", fields=[q("rdi", "@rdi"), q("rdx", "@rdx"), q("rsi", "@rsi")],
        note=note("active C28 stream: rdi=stream table, rdx=lane")))
    a(W("s11", _symbol("Row180BillboardReadersBindAnchor3"), "u4_billboard_pass_select", expect="mov rax, qword ptr [rip", fields=[q("effect", f"poi({G(_rip_target(_symbol("Row180BillboardReadersBindAnchor3")))})"), q("r14", "@r14")],
        note=note("selector/effect object whose +C68 count decides zero-count rejoin 0134FB9C vs refusal")))
    a(W("s11", _symbol("WitnessR51S11ProbesT1FramejobRawviewSlot36"), "t1_framejob_rawview_slot", expect="mov qword ptr [r15 + rcx*8 + 0x39c0], r13",
        fields=[q("r15", "@r15"), q("rcx", "@rcx"), q("view", "@r13"), q("hdr", "poi(@r13)")],
        note=note("pointer-copy view stored into the ctx+39C0 bind slot: raw-view identity r13")))

    # ---- aux/mip/lighting ----------------------------------------------------------------------------------------
    a(W("s11", _symbol("PostgroupSitesSitesBySinkSite24"), "c4_aux_freelist_gate", kind="call", expect="call 0x1bcb3a0", budget=2,
        fields=[q("freelist3B51E0", f"poi({G(_symbol("WitnessR51S11ProbesG85"))})"), d("flags_r14d", "@r14d"), q("shell", "@rbx")],
        note=note("[E3B51E0] must be 0 here or the stock pop runs against an unpublished device freelist")))
    a(W("s11", _symbol("PrimMiscStructuredSiblingCallAnchor2"), "v3_pmt_param_lut_admission", kind="call", expect="call 0x14ca270", budget=2,
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx"), d("rec98_count", "dwo(@rbx+0x98)")],
        note=note("PMT parameter/LUT consumer: first row-189 value; result in rax at the return probe")))
    for site, tag in [(0x01985A41, "t3_mipcall_deferred_lighting_1"), (0x01986435, "t3_mipcall_deferred_lighting_2"),
                      (0x02D745F2, "t3_mipcall_c26_lut")]:
        a(W("s11", site, tag, kind="call", expect="call 0x1987b40", budget=1,
            fields=[d("usage", "wo(poi(@rdi+8)+0xe)"), q("extent", "poi(poi(@rdi+8)+0x20)"), q("img", "poi(@rdi+8)")],
            note=note("first mip call: usage word [[rdi+8]+0E], extent, image; join with the tracked producer of the base image")))
    a(W("s11", _symbol("GenerateTextureMips_ImCompute"), "s1_generate_mips_entry", expect="cmp qword ptr [rip", budget=2,
        fields=[q("rdi", "@rdi"), d("usage", "wo(poi(@rdi+8)+0xe)"), q("extent", "poi(poi(@rdi+8)+0x20)"), RET],
        note=note("GenerateMips entry: usage word 0x80 selects the im compute arm")))
    for site, tag in [(0x0198800E, "t3_im_object_read_a"), (0x01988389, "t3_im_object_read_b")]:
        a(W("s11", site, tag, expect="mov rax, qword ptr [rip", budget=1,
            fields=[q("im_object", f"poi({G(_rip_target(site))})"), q("rdi", "@rdi")],
            note=note("im shader/pipeline object read in the compute body; reached only when the stock texture hits 01987BE0")))
    a(W("s11", _symbol("PyramidSlotMipGenerationLoop_imPresence"), "s1_im_presence_usage", expect="cmp qword ptr [rip", budget=1,
        fields=[q("rax", "@rax"), q("r15", "@r15"), q("usage_slot", "poi(@rax+@r15*8+0xe8)")],
        note=note("first hit of the im-presence/usage reader: the usage slot")))

    # ---- row-189 geometry/material builders ----------------------------------------------------------------------
    a(W("s11", _symbol("WitnessR36C2WitnessBillboardMaterialItem27"), "c2_item_builder_entry", expect="push rbp", budget=3, fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), d("ecx", "@ecx"), q("rdx", "@rdx"), q("local28", "poi(@rsp+0x28)"), RET],
        note=note("material item builder (no native owner): rsi=batch (+168 item table), ecx=template/variant")))
    a(W("s11", _symbol("WitnessR36C2WitnessBillboardIndexedPublish28"), "z4_indexed_table_producer", expect="mov qword ptr [r10 + 0x58], rcx", budget=2,
        fields=[q("r10", "@r10"), q("rcx", "@rcx"), q("item58", "poi(@r10+0x58)"), d("item74", "dwo(@r10+0x74)")],
        note=note("indexed slice publication: item+58 slice and item+74 final count word (read after 028C72F4)")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ4NonindexedReservation43"), "z4_nonindexed_reservation", expect="lock xadd dword ptr [rax + 0x1c], edx", budget=2,
        fields=[q("rax", "@rax"), d("flagA4", "dwo(@r10+0xa4)"), q("head48", "poi(@rax+0x48)"), q("batch38", "poi(@rax+0x38)")],
        note=note("item flag +A4 bit 2 selects local vs shared layout")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ4BatchVirtualWriter44"), "z4_batch_virtual_writer", kind="call", expect="call qword ptr [rax + 0x190]", budget=2,
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx")],
        note=note("virtual writer frontier: target_rva names the first unlowered callback (slots +190/+180)")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ4GeometryArenaPressure45"), "z4_geometry_arena_pressure", expect="int 0x41", fields=[q("rsi", "@rsi"), q("rax", "@rax"), q("rcx", "@rcx"), q("rdx", "@rdx")],
        note=note("fires only when the arena is exhausted (INT41): class/size/cursor")))
    a(W("s11", _symbol("PrimPoolviewsAnchorsAnchor3"), "g1_pool_buffer_view_encode", kind="call", expect="call 0x11fff0", budget=2,
        fields=[q("aux_r15", "@r15"), q("triple_rbx", "@rbx"), d("first", "dwo(@rbx+8)"), d("count", "dwo(@rbx+0xc)"),
                q("vtbl", "poi(@r15)-retail"), q("caller", "poi(@rbp+8)-retail")],
        note=note("legacy pool pop inside the buffer V# encoder 025D1FC0: aux record, {first,count,stride}, caller 025D1F8D")))
    a(W("s11", _symbol("PrimPoolviewsAnchorsAnchor6"), "g1_pool_typed_view_encode", kind="call", expect="call 0x11fff0", budget=2,
        fields=[q("aux_r12", "@r12"), q("rbx", "@rbx"), q("vtbl", "poi(@r12)-retail"), q("caller", "poi(@rbp+8)-retail")],
        note=note("legacy pool pop inside the typed/raw V# encoder 025D21D0: caller 025D20ED")))
    a(W("s11", _symbol("Row180WeatheringRecipeAnchor5"), "g3_normalize_state_ids", expect="mov rax, qword ptr [rip", budget=1,
        fields=[q("colorTbl", f"poi({G(_symbol("WitnessR51S11ProbesG86"))})"), q("rdi", "@rdi"), q("r15", "@r15")],
        note=note("weathering normalize: state-id tables 0E3877F0/0E3851E0/0E384990 must resolve to nonnull records (else 'refused bank slot N')")))
    a(W("s11", _symbol("Row180NamedScopesCtorAnchor3"), "c6_named_shell_capacity", expect="mov rdx, qword ptr [rip", budget=1,
        fields=[q("rdx", "@rdx"), q("rbx", "@rbx"), q("r12", "@r12"), RET],
        note=note("named shell owner: capacity key (128 -> 02F38EEC) at first hit")))
    a(W("s11", _symbol("WitnessR51S11ProbesC6ShellTransplant50"), "c6_shell_transplant", expect="mov rax, qword ptr [r12]", budget=2,
        fields=[q("donor_r12", "@r12"), q("donor18", "poi(@r12+0x18)"), q("survivor_rbx", "@rbx"), q("survivor18", "poi(@rbx+0x18)")],
        note=note("donor/survivor root ids and +18 values (second probe at 030068B2 is in the manifest)")))
    a(W("s11", _symbol("DecalVbufferTechniqueSelectorLookup"), "g1_decal_vbuffer_selector", expect="mov rcx, qword ptr [rip", budget=1,
        fields=[q("root", f"poi({G(_rip_target(_symbol("DecalVbufferTechniqueSelectorLookup")))})"), d("cf8count", f"wo(poi({G(_rip_target(_symbol("DecalVbufferTechniqueSelectorLookup")))})+0xcf8)")],
        note=note("first decal vbuffer selector entry (named UD2 decals_native follows at 02F9266D)")))
    a(W("s11", _symbol("WitnessR51S11ProbesG1DecalHitGateEntry52"), "g1_decal_hit_gate_entry", expect="push rbp", budget=1,
        fields=[q("rdi", "@rdi"), d("gate5D0", f"dwo({G(_symbol("WitnessR51S11ProbesG87"))})"), d("items", f"dwo({G(_symbol("WitnessR51S11ProbesG88"))})"), q("hit_root", f"poi({G(_symbol("WitnessR51S11ProbesG89"))})")],
        note=note("decal hit pass gate: [CD805D0], item count [CDA4394], hit root [CD80628]")))
    a(W("s11", _symbol("LoadDecalHitDetectionEffectForPassSelection"), "g1_y4_hit_detection_select", expect="mov r14, qword ptr [rip", budget=1,
        fields=[d("items", f"dwo({G(_symbol("WitnessR51S11ProbesG88"))})"), q("hit_root", f"poi({G(_symbol("WitnessR51S11ProbesG89"))})")],
        note=note("reached only with item count > 0: [CD80628] effect object must be native (else named UD2 decals_native)")))
    a(W("s11", _symbol("WitnessR51S11ProbesG1ProgressMarker54"), "g1_progress_marker", kind="call", expect="call 0x8f68f40", budget=1,
        fields=[d("magic3F5374", f"dwo({G(_symbol("RetailFrameProgressMarkerMagic"))})"), q("A3E9CC0", f"poi({G(_symbol("ThirdFinishWeakCell"))})")],
        note=note("regular-frame progress marker: E3F5374==29A5EE15 or A3E9CC0!=0 trips the validator refusal")))
    a(W("s11", _symbol("Row180PhG2Void2"), "z4_billboard_geometry_finalize", kind="call", expect="call 0x1358c10", budget=2,
        fields=[q("rdi", "@rdi"), q("rbx", "@rbx")],
        note=note("billboard finalize: layout +104/+D0/+138 live in the layout object (rdi after prologue); decoder result at the return probe")))
    a(W("s11", _symbol("WitnessR51S11ProbesY5WeatheringWorldRecorder56"), "y5_weathering_world_recorder", kind="call", expect="call 0x633b210", budget=2,
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("caller", "poi(@rbp+8)-retail")],
        note=note("first 0633B210 entry: caller, active tile count (args), then classifier/accumulate keys downstream")))
    a(W("s11", _symbol("Row180UnlitWarmupFrameBind"), "y1_c2_z3_unlit_box_bind", kind="call", expect="call 0x11de090", budget=1,
        fields=[d("count", f"dwo({G(_symbol("WitnessR36C2WitnessG5"))})"), q("pool", f"poi({G(_symbol("WitnessR36C2WitnessG4"))})"), q("pool10", f"poi(poi({G(_symbol("WitnessR36C2WitnessG4"))})+0x10)"),
                q("effect", f"poi({G(_symbol("WitnessR51S11ProbesG97"))})"), q("sel", f"poi({G(_symbol("WitnessR51S11ProbesG98"))})")],
        note=note("only with [BDAF814] > 0: live unlit box count, pool and the effect/selector of the frame bind")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ3UnlitBoxDraw58"), "z3_unlit_box_draw", kind="call", expect="call 0x8df30", budget=1,
        fields=[d("count", f"dwo({G(_symbol("WitnessR36C2WitnessG5"))})"), d("idx_count", f"wo({G(_symbol("WitnessR51S11ProbesG100"))}+0xa)")],
        note=note("unit-mesh indexed draw gated like 036B7DE5")))
    a(W("s11", _symbol("WitnessR36C2WitnessUnlitProducerEntry23"), "c2_z3_unlit_collector_entry", expect="push rbp", budget=1, fields=[q("rdi", "@rdi"), RET, d("count", f"dwo({G(_symbol("WitnessR36C2WitnessG5"))})")],
        note=note("vtable A1BAB80 slot +90 target: ret0 is the actual indirect caller; rdi = view (+770 camera)")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ3UnlitLiveCountStore60"), "z3_unlit_live_count_store", expect="mov dword ptr [rip", budget=1,
        fields=[d("new_count", "@r15d"), q("pool", f"poi({G(_symbol("WitnessR36C2WitnessG4"))})")],
        note=note("the only live-count store of [BDAF814]: first hit = a visible live item exists")))
    # ---- rows added to the master after the first pass (h1/j4/j5/j1/m1/m2/o2/r2 + inline release enqueue) --------------
    a(W("s11", _symbol("WitnessR51S11ProbesG1InlineReleaseEnqueue61"), "g1_inline_release_enqueue", expect="mov eax, dword ptr [rip", budget=1,
        fields=[q("object_r15", "@r15"), q("vtbl", "poi(@r15)-retail"), q("rbx", "@rbx")],
        note=note("inline enqueue in 02235BC0 (single caller 0627A179): first nonnull object, vtable/slot2")))
    for site in (0x000A5365, 0x000B2FB4, 0x002F87E2, 0x01316544):
        a(W("s11", site, f"j4_span_close_{site:08x}", kind="call", expect="call 0xb44e0", budget=1, post=False,
            fields=[q("ctx_r13", "@r13"), q("cur12150", "poi(@r13+0x12150)"), q("cur12158", "poi(@r13+0x12158)"),
                    q("caller", "poi(@rbp+8)-retail")],
            note=note("first contextual close into SubmitRendererCommandSpan: live ctx (r13), open node cursor +12150/+12158, caller chain")))
    a(W("s11", _symbol("Row181RiverWindowsAnchor21"), "r2_river_alias_bind", expect="mov rax, qword ptr [rip", budget=1,
        fields=[q("rbx", "@rbx"), q("r14", "@r14"), q("alias_table", f"poi({G(_rip_target(_symbol("Row181RiverWindowsAnchor21")))})")],
        note=note("first river alias bind consumer: active tile ordinal (r14) and binding context")))
    a(W("s11", _symbol("Row181RiverWindowsAnchor20"), "r2_river_tile_upload", expect="mov rdx, qword ptr [rax + 0x18]", budget=1,
        fields=[q("rax_backing", "@rax"), q("rdi", "@rdi"), q("rsi_src", "@rsi"), q("src18", "poi(@rax+0x18)")],
        note=note("river CPU tile upload: RSI source, RAX backing; only with a live tile and source")))
    a(W("s11", _symbol("WitnessR51S11ProbesR2PedContextVirtualFallback64"), "r2_ped_context_virtual_fallback", kind="call", expect="call rax", budget=1, post=False,
        fields=[q("rax", "@rax"), q("rdi", "@rdi"), q("vptr", "poi(@rdi)-retail")],
        note=note("resolved [vptr+50] differs from stock 01D2B6B0: target_rva is the alternate; do not assume the stock target")))
    a(W("s11", _symbol("Row181EffectsProcessingReadsAnchor20"), "r2_ped_skin_later_reads", expect="mov rax, qword ptr [rip", budget=1,
        fields=[q("cell0", f"poi({G(_rip_target(_symbol("Row181EffectsProcessingReadsAnchor20")))})"), d("byte1", f"by({G(_rip_target(_symbol("WitnessR51S11ProbesRipTarget114")))})")],
        note=note("separate frame code reaching the native ped processing effect; PE literal sites are RVAs (ELF 03184E40)")))
    a(W("s11", _symbol("WitnessR51S11ProbesJ5DrawFireVolumeRecord66"), "j5_draw_fire_volume_record", kind="call", expect="call 0x6e830", budget=1, post=False,
        fields=[q("record", f"poi({G(_symbol("Row181VerticesFirstRecord"))})"), q("c121D0", "poi(@rbx+0x121d0)"), q("c121D8", "poi(@rbx+0x121d8)"),
                d("w1221C", "wo(@rbx+0x1221c)"), d("w1221E", "wo(@rbx+0x1221e)"), d("w12218", "wo(@rbx+0x12218)"),
                q("c122B0", "poi(@rbx+0x122b0)"), q("c123C8", "poi(@rbx+0x123c8)"), q("c12510", "poi(@rbx+0x12510)"),
                d("n1251C", "dwo(@rbx+0x1251c)"), d("wD82F1BA", f"wo({G(_symbol("WitnessR51S11ProbesG104"))})"), d("wD82F1BC", f"wo({G(_symbol("WitnessR51S11ProbesG105"))})")],
        note=note("fire volume draw: record vertex count/declaration/stride via args and rbx ctx fields; selector at both binds (0260A743/0260AA0C)")))
    for site, ex in [(0x0260A743, "call 0x1202760"), (0x0260A893, "call 0x11eb8d0"), (0x0260AA0C, "call 0x11eb4f0")]:
        a(W("s11", site, f"j1_fire_volume_bind_{site:08x}", kind="call", expect=ex, budget=1, post=False, fields=[q("r14", "@r14"), q("rbx", "@rbx")],
            note=note("fire-volume pass bind/reset/attachment set: first hit order proves which branch executed (bind receipt alone is not execution)")))
    a(W("s11", _symbol("WitnessR51S11ProbesM2CpRasterNonemptyGate67"), "m2_cp_raster_nonempty_gate", expect="je 0x1318766", budget=1,
        fields=[q("receiver", "poi(@rbp-0x78)"), d("b34A8", "by(poi(@rbp-0x78)+0x34a8)"), d("b34B8", "by(poi(@rbp-0x78)+0x34b8)"), d("al", "@al")],
        note=note("nonempty raster gate: (b34A8|b34B8) != 0 falls through to the raster select; zero joins 01318766")))
    for site, tag in [(0x0131810A, "m2_cp_scene_candidate_lane"), (0x01318E3A, "m2_cp_explicit_item_lane")]:
        a(W("s11", site, tag, kind="call", expect="call 0x13191b0", budget=1, post=True,
            fields=[q("rbp_m78", "poi(@rbp-0x78)")],
            note=note("013191B0 draw/query probe: args + return AL (post probe rax); AL false is a stock fallback, never force it")))
    a(W("s11", _symbol("WitnessR51S11ProbesM2CpRasterDrain68"), "m2_cp_raster_drain", kind="call", expect="call 0x1315aa0", budget=1, post=False,
        fields=[q("ctx12630", "poi(poi(@rbp-0x78)+0x12630)"), q("rbp_m78", "poi(@rbp-0x78)")],
        note=note("deferred raster drain 01315AA0: exact ctx+12630 callback and first nonempty op family follow downstream")))
    a(W("s11", _symbol("Row180PhG4C17FencesAnchor100"), "m2_cp_table_bind", expect="mov rax, qword ptr [rip", budget=1,
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("table", f"poi({G(_rip_target(_symbol("Row180PhG4C17FencesAnchor100")))})")],
        note=note("FAC22BE4 picked-colour table bind: correlate with the actual bound effect/pass and same-generation submit")))
    for site in (0x025D36A5, 0x025D36D5):
        a(W("s11", site, f"m1_grid_root_closure_{site:08x}", kind="call", expect="call 0x25d3700", budget=1, post=False, fields=[],
            note=note("ADMITTED_CALLS closure 0532612E lanes: first title run logs 'grid root'; args show root/request")))
    a(W("s11", _symbol("CopyRetailWaterReadbackTripleToOwner"), "m1_o2_readback_entry", expect="push rbp", budget=1, fields=ARGS + [RET],
        note=note("02846300 entry: record +8/+0xC/+0x18 and shell views; first use binds native raw views via +1B0/+140")))
    for site in (0x02846201, 0x0284627E):
        a(W("s11", site, f"o2_water_ring_gate_{site:08x}", expect="test byte ptr [rdi + r14*4 + 8]", budget=1,
            fields=[q("rdi", "@rdi"), q("r14", "@r14"), d("lane_flags", "dwo(@rdi+@r14*4+8)"), d("b40", "by(@rdi+0x40)"), d("b50", "by(@rdi+0x50)")],
            note=note("ring gate: lane flags and both source pointers (+40/+50 words) if the gate becomes nonempty")))
    a(W("s11", _symbol("WitnessR51S11ProbesO2TableReceiverSelect71"), "o2_table_receiver_select", expect="mov rcx, qword ptr [r13 + rbx*8]", budget=1,
        fields=[q("r13", "@r13"), q("slot_rbx", "@rbx"), q("receiver", "poi(@r13+@rbx*8)"), q("rvptr", "poi(poi(@r13+@rbx*8))-retail"),
                q("rsi", "@rsi")],
        note=note("selected slot index, receiver vptr and actual input RSI (tables give code candidates only)")))
    for site, off in [(0x02846510, 0xb8), (0x02846573, 0xb8), (0x02846832, 0xb8), (0x02846619, 0x190), (0x0284662D, 0x188),
                      (0x02846641, 0x188), (0x028466A5, 0x148), (0x028466BC, 0x140), (0x028466D3, 0x140), (0x0284671D, 0x98),
                      (0x02846811, 0x118), (0x0284687C, 0x68), (0x02846894, 0x168), (0x0284668A, 0x1b0)]:
        a(W("s11", site, f"o2_vcall_{site:08x}_{off:x}", kind="call", expect=f"call qword ptr [rax + 0x{off:x}]", budget=1, post=False,
            fields=[q("rax", "@rax"), q("recv_vptr", "poi(@rdi)-retail"), q("r13", "@r13"), q("r14", "@r14")],
            note=note("indirect renderer frontier: target_rva = [vptr+slot], rdi = receiver; adjacent flags in r13/r14")))
    a(W("s11", _symbol("WaterReadbackSite"), "o2_rotation_root", kind="call", expect="call 0x133ca50", budget=1, post=True,
        fields=[q("r13", "@r13"), q("r14", "@r14")], note=note("stock rotation: rdi/rsi args = shell/source; return AL (mapper) at the post probe")))
    a(W("s11", _symbol("WitnessR51S11ProbesO2ReadbackCopy73"), "o2_readback_copy", kind="call", expect="call 0x8f67840", budget=1, post=False, fields=[q("r14", "@r14")],
        note=note("stock 0x400 copy to owner+220340: source pointer (rsi); a seeded receipt is not a GPU readback receipt")))
    a(W("s11", _symbol("WitnessR51S11ProbesO2CompletionHelper74"), "o2_completion_helper", kind="call", expect="call 0x8534ea0", budget=1, post=False,
        fields=[q("r14", "@r14"), d("ctxC", "dwo(@rdi+0xc)"), q("ctx12118", "poi(@rdi+0x12118)")],
        note=note("ring bit 3 selects the completion helper 08534EA0: ctx+0C and ctx+12118 generation")))
    a(W("s11", _symbol("WitnessR51S11ProbesO2OriginalCondArmInt4175"), "o2_original_cond_arm_int41", expect="int 0x41", budget=1, fields=[q("r14", "@r14"), q("caller", "poi(@rbp+8)-retail")],
        note=note("stock assertion arm: fires only on the failing path")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ3UnlitBoxShape76"), "z3_unlit_box_shape", kind="call", expect="call 0x11de310", budget=1, post=False,
        fields=[d("shape54", "dwo(@rbx+0x54)"), q("rbx", "@rbx"), d("count", f"dwo({G(_symbol("WitnessR36C2WitnessG5"))})")],
        note=note("shape word [record+54] of the first box; shapes 1..3 refuse in record_frame")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ3UnlitBoxVisibilityEvent77"), "z3_unlit_box_visibility_event", kind="call", expect="call 0x8f68f40", budget=1, post=False,
        fields=[q("rbx", "@rbx"), d("count", f"dwo({G(_symbol("WitnessR36C2WitnessG5"))})")],
        note=note("per-record GPU event (occlusion-style): reached only with a nonempty box list")))
    a(W("s11", _symbol("WitnessR51S11ProbesZ3C2UnlitRestore78"), "z3_c2_unlit_restore", expect="cmp qword ptr [rip", budget=1,
        fields=[d("count", f"dwo({G(_symbol("WitnessR36C2WitnessG5"))})"), q("cell", f"poi({G(_rip_target(_symbol("WitnessR51S11ProbesZ3C2UnlitRestore78")))})")],
        note=note("box-tail teardown/state restore: reached only from the nonempty box exit")))
    return out


def main() -> int:
    import argparse  # noqa: PLC0415
    import sys  # noqa: PLC0415
    here = Path(__file__).resolve().parent
    sys.path.insert(0, str(here))
    import r25_witness_gen as g  # noqa: PLC0415

    class S11Emitter(g.Emitter):
        def __init__(self, elf, pe):
            super().__init__(elf, pe)
            self.next_id = 5200
            self.regs = ["u4", "u3", "u2", "u1", "u0"]  # pop() order u0..u4

        def bp_id(self):
            n = self.next_id
            self.next_id += 1
            if n > 5379:
                raise SystemExit("s11 breakpoint ID range 5200-5379 exhausted")
            return n

    ap = argparse.ArgumentParser()
    ap.add_argument("--elf", type=Path, default=ELF_PATH)
    ap.add_argument("--pe", type=Path)
    ap.add_argument("--out", type=Path, default=here / "r51-s11-witness.cdb")
    ap.add_argument("--manifest", type=Path, default=here / "r51-s11-witness-manifest.tsv")
    args = ap.parse_args()
    em = S11Emitter(g.Elf(args.elf), g.Pe(args.pe) if args.pe else None)
    specs = s11_specs(g.W, g.q, g.d, g.dump, g.cells, g.G)
    for w in specs:
        em.add(w)
    header = ["$$ r51 s11 witness profile (generated by tools/boot/r51_s11_probes.py, do not edit). Diagnostic only.",
              "$$ ELF VA + 0x10000 = retail RVA. BP IDs 5200-5379, counters $u0-$u4. Output lines: R25W pkg=s11 ...",
              f"$$ {len(specs)} specs.", ""]
    body = header + [ln.replace(";", ",") if ln.lstrip().startswith("$$") else ln for ln in em.lines] + ["", ".echo R25W_S11_ARMED"]
    args.out.write_text("\n".join(body) + "\n", encoding="ascii")
    cols = ["pkg", "site_elf", "tag", "bp_elf", "bp_rva", "bp_id", "role", "budget", "generation_status", "counter", "fields", "note"]
    args.manifest.write_text("\n".join("\t".join(r) for r in [cols] + em.manifest) + "\n", encoding="utf-8")
    print(f"wrote {args.out} ({len(em.manifest)} manifest rows, ids {5200}-{em.next_id - 1}, regs left {em.regs})")
    for e in em.errors:
        print("ERROR", e)
    return 1 if em.errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
