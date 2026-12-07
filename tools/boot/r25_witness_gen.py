#!/usr/bin/env python3
"""Generate tools/boot/r25-witness.cdb and its manifest from one witness spec.

Diagnostic only (round 25, package w1). Every site is an original ELF virtual
address. PE RVA = ELF VA + 0x10000. The generator:

* decodes the instruction at each site from eboot.elf (capstone) and checks the
  optional expected mnemonic/operand text, so a typo cannot land a breakpoint
  inside an instruction;
* optionally classifies each site against an attached (staged) PE as
  ``stock`` (instruction bytes identical to the ELF), ``patch-start`` (bytes
  differ, previous byte unchanged, first byte E9/E8/FF/CC) or ``inside-patch``
  (refused: a breakpoint there would split an installer's jump);
* emits a runtime byte guard per site, so a different staged PE leaves the site
  unarmed (``R25W_NOT_ARMED``) instead of corrupting a patch;
* guards every memory read with ``$vvalid`` (nested by dereference depth), so a
  bad pointer prints ``unreadable=N`` and the breakpoint still resumes (a failed
  expression would otherwise stop the command before ``gc`` and hang the boot).

Usage:
  py -3.12 -I tools/boot/r25_witness_gen.py --elf D:/SkylineVice/_decomp/ps5-retail/eboot.elf \
      [--pe <attached retail.exe>] [--out tools/boot/r25-witness.cdb] \
      [--manifest tools/boot/r25-witness-manifest.tsv]

Reserved by the generated script: breakpoint IDs 4200-4999, pseudo-registers
$t0-$t13 and $t15-$t18 ($t14 belongs to ps5-menu.cdb, $t19 to ps5-survey.cdb).
Do not combine it with ps5-menu-postgroup-witness.cdb, menu-milestone-witness.cdb,
deferred-witness.cdb or the pad/audio witness files: it already carries their
relevant sites and would collide on addresses and registers.
"""
from __future__ import annotations

import argparse
import re
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

import sys as _symbols_sys
_symbols_sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
from installers.symbols import sym as _symbol

PE_DELTA = 0x10000
BP_FIRST = 4200
BP_LAST = 4998  # 4999 is the title PCM witness
# $t0..$t6 are scratch for the title PCM loop (copied from ps5-menu-audio-pcm-witness.cdb).
COUNTER_REGS = ["t7", "t8", "t9", "t10", "t11", "t12", "t13", "t15", "t16", "t17", "t18"]


# --------------------------------------------------------------------------- spec
@dataclass
class W:
    pkg: str
    site: int
    tag: str
    kind: str = "at"  # at | call | hit | change
    fields: list = field(default_factory=list)  # (name, masm expr, fmt 'p'|'x')
    budget: int = 1
    cond: str | None = None
    post: bool | None = None  # call: also break on the return address (default True)
    post_fields: list = field(default_factory=list)
    expect: str | None = None  # substring of "mnemonic op_str"
    note: str = ""
    raw_cmd: str | None = None  # fully custom command (already escaped for the bp string)
    post_budget: int = 1  # bounded separately; not every pre-call hit returns
    post_cond: str | None = None  # continuation may need the same caller discrimination


def G(va: int) -> str:
    """Absolute address of an ELF VA in the staged image."""
    return f"retail+0x{va + PE_DELTA:x}"


def q(name, expr):
    return (name, expr, "p")


def d(name, expr):
    return (name, expr, "x")


def dump(prefix, base, count, step=8):
    return [(f"{prefix}{i * step:x}", f"poi({base}+0x{i * step:x})", "p") for i in range(count)]


def cells(*pairs):
    """Global qwords/dwords: ('name', va, 'q'|'d')."""
    out = []
    for name, va, kind in pairs:
        out.append((name, f"poi({G(va)})" if kind == "q" else f"dwo({G(va)})", "p" if kind == "q" else "x"))
    return out


FRAME_WORDS = cells(
    ("w7BBAAC", 0x0E7BBAAC, "d"), ("w7BB960", 0x0E7BB960, "d"), ("w3BEB40", 0x0E3BEB40, "d"),
    ("w3B5328", 0x0E3B5328, "d"), ("w3B532C", 0x0E3B532C, "d"), ("w3B5360", 0x0E3B5360, "d"),
    ("w3BD3D8", 0x0E3BD3D8, "d"), ("w3BD3DC", 0x0E3BD3DC, "d"),
)

VFX_VBUFFER_SITES = [0x002F0F98, 0x002F1472, 0x0092161E, 0x020784B0, 0x02078521, 0x020814FD,
                     0x023FDEFE, 0x064904D1, 0x02F9266D, 0x02F93028, 0x031D8AD6, 0x031D98FA, 0x06F6DAF2]
VISIBILITY_SITES = [0x011D8BE6, 0x011DC21F, 0x011DC7E3, 0x011EC4B9, 0x02F921E7, 0x02F92362]
SKY_SITES = [0x03C56F71, 0x03C57B90, 0x03C62835, 0x081D80BC, 0x081D80EE]
SKELETON_BRANCHES = [0x03C5E896, 0x03C5E89D, 0x03C5E8C0, 0x03C5E8DC, 0x03C5EEFA, 0x03C5EF01, 0x03C5EF12,
                     0x03C5EF50, 0x03C5EF5E, 0x03C5EF7A, 0x03C5EF81, 0x03C5EFA2, 0x03C5EFCC, 0x03C5EFD1,
                     0x03C5F069]
KEYED_040C3AA0 = [0x040C3B2F, 0x040C3B6C, 0x040C3BCD, 0x040C3C82, 0x040C3D37, 0x040C3DEC, 0x040C3E9E]
AUX_014C9990 = [0x033126E8, 0x014CC721, 0x03C58288, 0x0394FC19, 0x0394FC6F]
DEFERRED_PACKETS = [
    (0x000284C2, "CX", 5), (0x00028928, "SH", 5), (0x00028948, "CX", 5), (0x00028984, "CX", 5),
    (0x00028AD1, "UC", 5), (0x00028C20, "UC", 5), (0x00028D28, "draw", 5), (0x00028D55, "CX", 5),
    (0x00028DC2, "CX", 5), (0x00028E25, "UC", 5), (0x0002B8E5, "CX", 3), (0x0002BD9B, "SH", 3),
    (0x0002BDBB, "CX", 3), (0x0002BDE6, "SH", 3), (0x0002BE08, "CX", 3), (0x0002BE47, "CX", 3),
    (0x0002BF0D, "UC", 3), (0x0002C04E, "UC", 3), (0x0002C134, "CX", 3), (0x0002C1B3, "CX", 3),
    (0x0002C300, "UC", 3), (0x0002C387, "draw", 3), (0x0002DDBC, "materialize", 0), (0x0002E9DB, "CX", 6),
    (0x0002EE8B, "SH", 6), (0x0002EEAB, "CX", 6), (0x0002EED6, "SH", 6), (0x0002EEF8, "CX", 6),
    (0x0002EF8E, "UC", 6), (0x0002F0CF, "UC", 6), (0x0002F136, "CX", 6), (0x0002F238, "CX", 6),
    (0x0002F295, "CX", 6), (0x0002F39D, "UC", 6), (0x0002F420, "draw", 6), (0x000382E7, "dispatch", 4),
    (0x00038443, "dispatch", 4), (0x00040911, "SH", 2), (0x00040933, "CX", 2), (0x0004098A, "dispatch", 2),
]
# g14 caller rows (observed stock callers of the shared resource primitives). Generic call capture.
G14_CALLS = [
    0x011C2FC3, 0x014C6028, 0x014C78B8, 0x014C97A0, 0x014C98E0, 0x014C9BB4, 0x01A1B2F9, 0x01BC3EC4,
    0x01BC668C, 0x01BC8981, 0x01BC975D, 0x025235BE, 0x025236D8, 0x025D3195, 0x025D3512, 0x025D3538,
    0x025D355E, 0x025D3777, 0x025D37A1, 0x025D3D62, 0x025D3DB9, 0x025D5616, 0x025D5890, 0x025DB757,
    0x025DB79F, 0x02994039, 0x0299406B, 0x029A01C6, 0x029A1F97, 0x029A22F8, 0x02BC008A, 0x02BC0C3A,
    0x02C16F8E, 0x02C20281, 0x02C20AA7, 0x03113EC7, 0x03113FEB, 0x031140D7, 0x03305304, 0x03305734,
    0x03305EE4, 0x03307868, 0x033E55CD, 0x033E5672, 0x03945CEB, 0x0394EDEC, 0x03950ACB, 0x03951228,
    0x0395142E, 0x039514E9, 0x039515C4, 0x039545AE, 0x0398B28C, 0x03F70A87, 0x03F70AE8, 0x062E998B,
    0x062E99EC, 0x08521A45, 0x08530402,
]


# Remaining open r24 witness rows (pkg, ELF sites, tag) captured generically.
EXTRA_AUTO = [
    ("g3", [0x064D89A6], "row180_shadowzcm_draw"),
    ("g3", [0x064D8997], "row180_c28_billboards"),
    ("g3", [0x064D740A], "row180_c15"),
    ("g3", [0x064D7DD3], "row180_cascades"),
    ("g3", [0x0650872B], "c11_alias_reader"),
    ("g3", [0x02F38D1A, 0x02F38D35, 0x02F38D50, 0x0647CECD, 0x0647CEE8, 0x02F38D98, 0x02F38DB0, 0x02F36922,
            0x02F3695B], "completion_record_shell_caller"),
    ("g5", [0x00090804, 0x000908C4, 0x0009091D, 0x000909C5, 0x00090B38, 0x00090B42, 0x0196DAF4],
     "transient_shader_constant_record"),
    ("g5", [0x03709C18, 0x03C653D0], "pmt_material_load"),
    ("g6", [0x0093F1E3], "meshlet_first_view_read"),
    ("g6", [0x0131ACFC], "meshlet_cull_indirect"),
    ("g6", [0x02993FB4], "meshlet_catalog_admission"),
    ("g6", [0x02994262], "meshlet_resource_admission"),
    ("g6", [0x0654D2A0], "terrain_prebuild_mount"),
    ("g6", [0x0299DC8F], "seeded_river_texture"),
    ("g6", [0x0354A982, 0x0354AC29, 0x0354AE80, 0x0354AEFB, 0x0354AFF0, 0x0354B049, 0x0354BCC8, 0x0354BD02,
            0x0354BD12], "terrain_unported_recipe_read"),
    ("g6", [0x03745721, 0x03745CA4], "terrain_warmup_copy"),
    ("g6", [0x05B9A335], "ped_late_setup"),
    ("g6", [0x0608ACE8], "config_seeded_buffers"),
    ("g6", [0x0608B345], "stream_owned_warmup"),
    ("g6", [0x0650CC2D], "water_view_bank"),
    ("g6", [0x0650CF76], "water_effect_resources"),
    ("g6", [0x0650DA4B], "water_secondary_group"),
    ("g6", [0x0699CB1C], "shared_asset_init"),
    ("g6", [0x080F9CEB], "config_resource_materialization"),
    ("g9", [0x0006E9BB, 0x00129898, 0x001298DA, 0x001298EB, 0x0012AE03, 0x0012AEF8, 0x0012AF76],
     "state_flush_emitter_site"),
    ("g9", [0x01BC7313], "aux_color_view_inner"),
    ("g9", [0x025D59FD, 0x02C1F3F5], "texfamily_state_block_caller"),
    ("g9", [0x03005990], "borrowed_page_texture"),
    ("g9", [0x001945B0], "materialize_color_target_clear"),
    ("g9", [0x025D58D0], "typed_grid_entry"),
    ("g10", [0x0008E046], "ui_generic_draw_flush"),
    ("g10", [0x00CD1604], "streaming_pool_arm"),
    ("g10", [0x02D6A3DB], "known_root_alias"),
    ("g11", [0x00001394, 0x000013C4, 0x00001405, 0x0000142E, 0x0000145B, 0x0000148C, 0x000014BD, 0x000014EE],
     "device_builtin_shader_create"),
    ("g11", [0x08514DC0], "intern_shader_stage_combination"),
    ("v3", [0x0113C94A, 0x0113CA72], "regular_mode1_tail"),
    ("g14", [0x00C82637, 0x00C82A04, 0x01357C38, 0x0135830F, 0x0135E49C, 0x01375AD4, 0x014CA5DB, 0x01BCB387,
             0x01BCB390, 0x02C1F831, 0x02F38EEC, 0x0847ECFF, 0x08530C13], "pool_empty_or_pop_guard"),
    ("g14", [0x029940CD, 0x029940F1, 0x02994150, 0x02994174, 0x029941E3, 0x029942B8, 0x02994310, 0x0299436E,
             0x029943C6, 0x0299441E, 0x029A23FB, 0x029A24B8, 0x029A250F, 0x029A256A, 0x029A25EE, 0x029A2642,
             0x0386A926, 0x040C3C27, 0x040C3CDC, 0x040C3D91, 0x040C3E46, 0x040C3EEF, 0x062E9A19, 0x062E9A82,
             0x062E9B7B, 0x062E9BDC, 0x062E9C0C, 0x062E9C6D, 0x062E9CC3, 0x062E9D24, 0x062E9D8F, 0x062E9DF0,
             0x062E9E20, 0x062E9E81], "resource_primitive_caller"),
]


def terrain_witnesses() -> list[W]:
    """Cold/bounded terrain inputs; metadata, not evidence of GPU completion."""
    def ctx(base):
        return [q("stage", f"poi({base}+0x10)"), d("recorder_mode", f"by({base}+0x1e690)"),
                d("record_enabled", f"by({base}+0x1e6a0)")]

    def copy_boxes():
        return [q("dst_backing", "poi(@rsi+8)"), q("src_backing", "poi(@rdx+8)"),
                *dump("dst_box", "@rsi+0x20", 3), d("dst_mip", "dwo(@rsi+0x38)"),
                *dump("src_box", "@rdx+0x20", 3), d("src_mip", "dwo(@rdx+0x38)")]

    key = [q("key", "@rdi"), *dump("key", "@rdi", 4), d("selector", f"by({G(_symbol("Row181RestTerrainScanGlobal109"))})")]
    # Bounds are the stock table's allocated slot counts. Only read state slots
    # on the interner path that has already established the final key pointer.
    color = f"wo(@rdi+0x10)"
    depth = f"wo({G(_symbol("WitnessR25WitnessGenG174"))})"
    raster = f"by(@rdi+0x14)"
    for name, table, selector, index_mask in (
        ("color", 0x0E3877F0, color, 0x1ff), ("depth", 0x0E3851E0, depth, 0x1ff),
        ("raster", 0x0E384990, raster, 0xff),
    ):
        limit = {"color": 512, "depth": 270, "raster": 78}[name]
        # If the ID is out of range, take the base slot solely for debugger
        # safety; the unmasked ID remains in key/def_depth and is authoritative.
        slot = f"{G(table + 0x10)}+8*(({selector} & 0x{index_mask:x})*({selector} < 0n{limit}))"
        key.append(q(name + "_state", f"poi({slot})"))
    key.append(d("def_depth", depth))

    witnesses = [
        W("g6", _symbol("WitnessR25WitnessGenTerrainInternerVertexDecl1"), "terrain_interner_vertex_decl", fields=[
            q("decl", "@rcx"), d("layout_flag", "by(@rcx+0x55)"), q("layout_identity", "poi(@rcx+0x60)"),
        ], cond="@rcx != 0", expect="mov qword ptr [rdi], rax"),
        W("g6", _symbol("WitnessR25WitnessGenTerrainInternerKey2"), "terrain_interner_key", fields=key, post=True,
          expect="call 0x252dc90", note="key0/8/10/18 cover all 32 consumed bytes; return precedes DBBB publication"),
    ]
    for site in (0x0354AB6F, 0x0354AE19, 0x0354D139, 0x0354DB7B, 0x0354DE05, 0x0354DFAD, 0x0354E54F):
        copy = site == 0x0354D139
        fields = copy_boxes() if copy else ctx("@rdi") + cells(
            ("job", 0x0C36B9E8, "q"), ("page_shape", 0x0C36C2B8, "q"),
            ("sel", 0x0C36C298, "d"), ("page", 0x0C36C2D0, "q"),
        )
        witnesses.append(W("g6", site, "terrain_later_dispatch", "call", fields,
                           expect="call 0x26a900" if copy else "call 0x920b80"))

    # Both callers are independently armed: the first may be the decoration
    # loop rather than terrain warmup. Job extraction is identical at entry.
    job = [d("shape", "dwo(@rdi)"), d("job_fmt", "by(@rdi+7)"), d("recipe", "dwo(@rdi+0x10)"),
           q("dst", "poi(@rdi+0x18)"), *dump("dst_alt", "@rdi+0x20", 3), q("mip_views", "poi(@rdi+0x38)"),
           d("job_flags", "wo(@rdi+0x58)"), *dump("record", "@rsi", 3)]
    for site in (0x03745CE0, 0x03745536, 0x02BB7577):
        entry = site == 0x03745CE0
        args = [q(r, f"@{r}") for r in ("rdi", "rsi", "rdx", "rcx")] + [q("caller_rva", "poi(@rsp)-retail")]
        witnesses.append(W("g6", site, "terrain_compression_dispatch", "at" if entry else "call",
                           (args if entry else []) + job, expect="push rbp" if entry else "call 0x3745ce0"))
    witnesses.append(W("g6", _symbol("WitnessR25WitnessGenTerrainCompressionStageSlot3"), "terrain_compression_stage_slot", fields=[
        q("slot_rva", "@rdx-retail"), q("stage", "poi(@rdx)"), d("recipe", "dwo(@rbx+0x10)"),
        d("fast_bc1", "by(@rbx+0x59)"), q("job", "@rbx"),
    ], expect="mov rcx, qword ptr [rdx]"))
    details = (
        (0x03745D36, "shape_decode", "call 0x264050", [q("src_shape", "poi(@rdx+0x38)")]),
        (0x03745ED7, "pre_transition", "call 0x23f890", []),
        (0x03745F32, "constants", "call 0x9308d0", dump("const", G(_symbol("WitnessR25WitnessGenG176")), 2)),
        (0x037460BB, "src_bind", "call 0x92e0d0", [q("src_alias", "@r14"), q("src_base", "poi(@r14+8)")]),
        (0x03746167, "dispatch", "call 0x920b80", ctx("@rdi") + [q("job", "@rbx"),
         q("dst_alias", "poi(@rbp-0xd8)"), d("mip", "dwo(@rbp-0xb4)")]),
        (0x03746314, "rollover", "call 0x11f7180", [q("job", "@rbx"),
         q("span", "poi(@rdi+0x12118)"), d("span_flags", "dwo(@r14)"),
         d("limit", "dwo(@rdi+0x12138)"), d("used", "dwo(@rdi+0x12140)")]),
        (0x037461FD, "post_transition", "call 0x23f890", []),
        (0x03746245, "copy_transition", "call 0x23f890", []),
        (0x037462BE, "result_copy", "call 0x26a900", copy_boxes()),
    )
    witnesses.extend(W("g6", site, f"terrain_compression_{tag}", "call", fields, expect=expect)
                     for site, tag, expect, fields in details)
    witnesses.extend(W("g6", site, "terrain_warmup_access", "call", post=False, expect="call 0x23f890")
                     for site in (0x0374545B, 0x037454B9, 0x03745517))
    witnesses.extend(W("g6", site, "terrain_warmup_surface_copy", "call", copy_boxes(), expect="call 0x26a900")
                     for site in (0x0374589D, 0x03745981))
    return witnesses


# r32 y4: cells that decide the regular tail's selected color/depth under mode 1.
Y4_TAIL_CELLS = cells(
    ("w384158", 0x0E384158, "d"), ("wBF1A5B8", 0x0BF1A5B8, "d"), ("qBF1A5C0", 0x0BF1A5C0, "q"),
    ("qBF1A5C8", 0x0BF1A5C8, "q"), ("qBF1A428", 0x0BF1A428, "q"), ("dBF1A638", 0x0BF1A638, "d"),
    ("wE7BBBB3", 0x0E7BBBB3, "d"), ("wE7BBBB4", 0x0E7BBBB4, "d"), ("wE7BBAAC", 0x0E7BBAAC, "d"),
    ("wE7BB968", 0x0E7BB968, "d"), ("qE7BBB58", 0x0E7BBB58, "q"), ("dAFAEDF0", 0x0AFAEDF0, "d"),
    ("qAFAEDF8", 0x0AFAEDF8, "q"), ("qAFAEE10", 0x0AFAEE10, "q"), ("qAFAEE08", 0x0AFAEE08, "q"),
    ("qA3E9CC0", 0x0A3E9CC0, "q"),
)
# The 69 sites that read or write [0E384158] (scratch/r29-v3/xr.py), minus the two r29 v3 probes and
# the four row-252 owners probed above. Sites inside patched windows are armed at patch start only.
Y4_MODE1_READERS = [
    0x0113CABF, 0x0113CE58, 0x0113CE9B, 0x0113D3DA, 0x0113D41B, 0x0113D45C, 0x0113D7F0, 0x0113D839, 0x0113DA65,
    0x011EC13D, 0x011F5ADE, 0x018E4582, 0x018E48A1, 0x018E50C1, 0x018E51DC, 0x018E61A5, 0x02DA526A, 0x02DA7545,
    0x02DA812F, 0x02F5FB18, 0x038584D7, 0x038598CC, 0x03ECEC19, 0x03ECEC55, 0x03ECEC6A, 0x051DDED9, 0x051DE0AB,
    0x051DE10C, 0x051DE1CF, 0x051DE9CF, 0x051E4AEB, 0x051E4B47, 0x051E4C03, 0x051E528B, 0x0523EAB5, 0x0525205F,
    0x05252148, 0x05252202, 0x05252254, 0x05307B20, 0x05307CFD, 0x05307E68, 0x053085AB, 0x0530878A, 0x053087D6,
    0x053087FF, 0x05308867, 0x05308BB9, 0x05308BFE, 0x05308C8B, 0x05308E5D, 0x05308ECD, 0x053090EE, 0x0530957D,
    0x053095CC, 0x05309660, 0x053096CB, 0x0530AB80, 0x064AA3F4, 0x064FDE53, 0x0852FAA6, 0x0852FAC6, 0x0852FDD0,
]



def spec() -> list[W]:
    s: list[W] = []
    a = s.append
    # ---------------------------------------------------------------- g1/g2 frame begin and end
    a(W("g2", _symbol("CheckAdmittedRetailRegularFrameBeginResult"), "regular_begin_result", budget=24, expect="test al, al",
        fields=[d("al", "@al")] + FRAME_WORDS,
        note="AL at 0113C928 per regular callback; frame-end refusal words BAAC/B960/EB40/5328/532C/5360/D3D8/D3DC"))
    a(W("g2", _symbol("ArenaAttachAnchor1389"), "weak_renderer_ctx_hook", expect="call 0",
        fields=cells(("cellA3E9CC0", 0x0A3E9CC0, "q"))))
    a(W("g2", _symbol("WitnessR25WitnessGenAlternateFrameSetupCaller6"), "alternate_frame_setup_caller", "call", expect="call 0x318c870",
        fields=[q("ret0", "poi(@rsp)-retail")]))
    a(W("g2", _symbol("test_active_context_before_prior_timing_event"), "pending_prior_timestamp", expect="cmp byte ptr [r15 + 0xc], 1",
        fields=[q("ctx", "@r15"), d("c0C", "by(@r15+0xc)")] + dump("r15_", "@r15", 12)))
    a(W("g2", _symbol("WitnessR25WitnessGenPackedSubmissionAccounting8"), "packed_submission_accounting", expect="lock cmpxchg",
        fields=[d("eax", "@eax"), d("ecx", "@ecx")] + cells(("w384150", 0x0E384150, "d"), ("w6B6668", 0x0E6B6668, "d"))))
    a(W("g2", _symbol("WitnessR25WitnessGenBeginLatencyCpuRecord9"), "begin_latency_cpu_record", expect="mov rdi, qword ptr [rip",
        fields=cells(("w758040", 0x0E758040, "d"), ("w3BEB40", 0x0E3BEB40, "d"), ("wABA4020", 0x0ABA4020, "d"))))
    a(W("g2", _symbol("WitnessR25WitnessGenLatencyTagAssertionInt4110"), "latency_tag_assertion_int41", expect="int 0x41",
        fields=cells(("wABA4020", 0x0ABA4020, "d"), ("w3BEB40", 0x0E3BEB40, "d"))))
    a(W("g2", _symbol("SyncPrimitivesSitesAnchor23"), "pacing_gpu_timestamp", "call", expect="call 0x8f68f40",
        fields=cells(("w3BEB40", 0x0E3BEB40, "d"))))
    a(W("g2", _symbol("WitnessR25WitnessGenBeginResourceLockSweep12"), "begin_resource_lock_sweep", "call", expect="call 0x1050",
        fields=cells(("w384158", 0x0E384158, "d"), ("q3D1F28", 0x0E3D1F28, "q")) + dump("lock_", G(_symbol("WitnessR25WitnessGenG181")), 5)))
    a(W("g2", _symbol("begin_auxiliary_startup_target_preparation"), "aux_targets_once", expect="mov rax, qword ptr fs:[0]",
        fields=cells(("w3F1F60", 0x0E3F1F60, "d"), ("q3D1CD8", 0x0E3D1CD8, "q"), ("q3D1CE0", 0x0E3D1CE0, "q"))))
    a(W("g2", _symbol("ArenaAttachAnchor1357"), "scheduler_transition", expect="cmp eax, 3",
        fields=[d("eax", "@eax")] + cells(("w7BB610", 0x0E7BB610, "d"), ("w7BB5B0", 0x0E7BB5B0, "d"),
                                          ("w7BB5B4", 0x0E7BB5B4, "d"), ("w7BB5B8", 0x0E7BB5B8, "d"))))
    a(W("g2", _symbol("WitnessR25WitnessGenReleaseRetiredEpochPair15"), "release_retired_epoch_pair", "call", expect="call 0x39ced50",
        fields=dump("pair_", G(_symbol("WitnessR25WitnessGenG178")), 4)))
    a(W("g2", _symbol("WitnessR25WitnessGenWarmSchedulerOnce16"), "warm_scheduler_once", expect="mov al, byte ptr [rip",
        fields=cells(("bAF08870", 0x0AF08870, "d"), ("bAFA9500", 0x0AFA9500, "d"), ("qAF8D9F0", 0x0AF8D9F0, "q"),
                     ("qAF8D9F8", 0x0AF8D9F8, "q"), ("qAF09C40", 0x0AF09C40, "q"))))
    a(W("g2", _symbol("WitnessR25WitnessGenSchedulerRequestClockRows17"), "scheduler_request_clock_rows", expect="xchg byte ptr [rdi + 0x8a25a], al",
        fields=[q("owner", "@rdi"), d("al", "@al"), q("o8A258", "poi(@rdi+0x8a258)")]))
    a(W("g2", _symbol("ArenaAttachAnchor1353"), "pending_frame_compute", expect="mov rcx, qword ptr fs:[0]",
        fields=[q("rax", "@rax"), q("rdx", "@rdx"), q("r13", "@r13")] + cells(("w6B6FEC", 0x0E6B6FEC, "d"))))
    a(W("g2", _symbol("GuardRetailFrameActiveLateCopy"), "selected_late_frame_copy", expect="add r14, rax",
        fields=[q("r14", "@r14"), q("rax", "@rax")] + cells(("wBF02F8C", 0x0BF02F8C, "d"), ("qBF02F58", 0x0BF02F58, "q"))))
    a(W("g2", _symbol("ArenaAttachAnchor1355"), "pop_frame_progress_marker", expect="mov rcx, qword ptr [rbp - 0xd8]",
        fields=cells(("w3F5374", 0x0E3F5374, "d"))))
    a(W("g2", _symbol("WitnessR25WitnessGenDeferredCpuRingCollisionInt4121"), "deferred_cpu_ring_collision_int41", expect="int 0x41",
        fields=cells(("w3BD3D8", 0x0E3BD3D8, "d"), ("w3BD3DC", 0x0E3BD3DC, "d"))))
    a(W("g2", _symbol("WitnessR25WitnessGenDeferredCpuRingCallback22"), "deferred_cpu_ring_callback", "call", budget=8, expect="call qword ptr [rax + 0x10]",
        fields=[q("obj", "@rdi"), q("vptr_rva", "poi(@rdi)-retail")]))
    # ---------------------------------------------------------------- g3 row 180 disarmed cuts
    a(W("g3", _symbol("Row180Next4AnchorsSite8"), "next4_call", "call", expect="call 0x394fd20",
        post_fields=cells(("qC62BA98", 0x0C62BA98, "q"))))
    # The first unqualified hit is not Next4: the helper is shared. The
    # 0394FDEE call supplies both lanes to 0394FF90; its return word remains
    # [rbp+8] at both 0394FFAC and 0394FFB1.
    parent = q("parent_rva", "poi(@rbp+8)-retail")
    next4 = f"(poi(@rbp+8) = ({G(_symbol("Row180Next4OwnerReturn"))}))"
    a(W("g3", _symbol("DispatchRetailRootFactoryWithOptionAndSelector"), "next4_inner_alloc", "call", expect="call 0x2f3fb60",
        fields=[parent], cond=next4, post_cond=next4,
        post_fields=[parent, d("al", "@al")]))
    a(W("g3", _symbol("Row180C26PlanAnchor4"), "c26_planner", "call", expect="call 0x3864800",
        post_fields=cells(("qD6FF3F8", 0x0D6FF3F8, "q"))))
    a(W("g3", _symbol("Row180P5ShadowzcmWindowsSite3"), "shadowzcm_wrapper", expect="mov r14, qword ptr [rax]",
        fields=[q("rax", "@rax"), q("wrapper", "poi(@rax)")]))
    a(W("g3", _symbol("WitnessR25WitnessGenC11AliasReaderFirst27"), "c11_alias_reader_first", expect="mov rax, qword ptr [rip",
        fields=[q("rsi", "@rsi"), q("rdi", "@rdi")]))
    a(W("g3", _symbol("WitnessR25WitnessGenRow1800381934028"), "row180_03819340", "call", expect="call 0x3819340"))
    a(W("g3", _symbol("Row180Weathering2AnchorsAnchor8"), "weathering_reader_first", expect="mov rax, qword ptr [rip",
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rbx", "@rbx")]))
    # r28-u5: weathering pass entry/branch witnesses (0633D99A was silent through 95 frames in r27)
    a(W("g3", _symbol("WitnessR25WitnessGenWeatheringWorldWrapperEntry30"), "weathering_world_wrapper_entry", budget=4,
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx"), q("rbx", "@rbx")]))
    a(W("g3", _symbol("WitnessR25WitnessGenWeatheringCommonBodyEntry31"), "weathering_common_body_entry", budget=4,
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx"), q("r8", "@r8"), q("r9", "@r9"), q("s0", "poi(@rsp+8)")]))
    a(W("g3", _symbol("WitnessR25WitnessGenWeatheringResetDispatchPre32"), "weathering_reset_dispatch_pre", budget=4, expect="call 0x1537b0",
        fields=[q("ctx", "@rdi"), q("userdata", "@rsi"), d("words", "@edx"), d("start", "@ecx")]
        + dump("ud", "@rsi", 2)))
    a(W("g3", _symbol("DispatchWeatheringTileAndArgsReset"), "weathering_reset_dispatch_grid", budget=2, expect="call 0x920b80",
        fields=[q("ctx", "@rdi"), d("gx", "@esi"), d("gy", "@edx"), d("gz", "@ecx"),
                q("stage", "poi(@rdi+0x10)")]
        + cells(("flags_view", 0x0B3F53A8, "q"), ("args_view", 0x0B3F53C0, "q"),
                ("list_view", 0x0B3F53D8, "q"), ("tiles_x", 0x0B3F53E4, "d"),
                ("tiles_y", 0x0B3F53E8, "d"))))
    a(W("g3", _symbol("Row180CompletionReadersAnchor7"), "weathering_reset_label_ingress", budget=2, expect="mov r12, qword ptr [rip",
        fields=cells(("label_owner", 0x0B3EFAD8, "q"))))
    a(W("g3", _symbol("Row180Weathering3AnchorsAnchor26"), "weathering_classifier_dispatch", budget=4,
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx"), q("rbx", "@rbx")]))
    a(W("g3", _symbol("WitnessR25WitnessGenWeatheringMirrorVsTiled36"), "weathering_mirror_vs_tiled", budget=4,
        fields=[q("rax", "@rax"), q("rbx", "@rbx")]))
    a(W("g3", _symbol("DispatchWeatheringBinAndArgsGeneration"), "weathering_args_generator_dispatch", budget=4,
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rbx", "@rbx")]))
    a(W("g3", _symbol("WitnessR25WitnessGenC25PostAdmission38"), "c25_post_admission", budget=2, expect="cmp dword ptr [rax + rcx + 0x84], 0",
        fields=[d("bank", f"dwo({G(_symbol("DeferredTiledCpuPortalIndex"))})"), q("row", "@rax+@rcx"),
                d("active", "dwo(@rax+@rcx+0x84)"), d("pending", f"by({G(_symbol("WitnessR25WitnessGenG183"))})"),
                d("armed", f"by({G(_symbol("WitnessR25WitnessGenG184"))})")],
        note="Native owner samples each bank/idle-upload-active class once; CDB fallback is stock only"))
    # ---------------------------------------------------------------- g4 rows 176/178
    a(W("g4", _symbol("TransientPostfxId16ObservationAnchor2"), "b9_conditional_pass", expect="lea rsi, [rbp - 0x9f0]",
        fields=[d("flags621", "by(@rbp-0x621)"), q("r12", "@r12")]))
    a(W("g4", _symbol("TransientPostfxTransientPostfxAnchor9"), "bind_postfx_scratch", expect="mov rax, qword ptr [rbx + 8]",
        fields=[q("rbx", "@rbx"), q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx")] + dump("rbx_", "@rbx", 4)))
    a(W("g4", _symbol("TransientPostfxTransientPostfxAnchor10"), "bind_selected_postfx_recipe", expect="mov r14, r8",
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx"), q("r8", "@r8")]))
    a(W("g4", _symbol("ReadRetailPostfxLutBakeTargetView"), "bind_postfx_bake_view", expect="mov rdx, qword ptr [r14 + 8]",
        fields=[q("r14", "@r14"), q("view", "poi(@r14+8)")]))
    a(W("g4", _symbol("ResizeRetailPostfxScratchBankCall"), "recreate_postfx_scratch", "call", expect="call 0x386aa00"))
    a(W("g4", _symbol("PrepareRetailDecorationPipelineConfigurations"), "decoration_deferred_uv_providers", expect="mov dword ptr [r13 + 8], 0x150101",
        fields=[q("r13", "@r13")] + dump("r13_", "@r13", 6)))
    for site, tag, exp in [(0x0649D81C, "decoration_alloc_storage", "call qword ptr [rax]"),
                           (0x0649DAEC, "decoration_alloc_blend_manager", "call qword ptr [rax]"),
                           (0x0649C4EB, "decoration_open_aux_file", "call qword ptr [rax + 0x120]"),
                           (0x0649DCDE, "decoration_settings_provider", "call rax"),
                           (0x0649AFBE, "decoration_optional_chunk", "call qword ptr [rax + 0x10]"),
                           (0x0649B06F, "decoration_optional_chunk_tail", "call qword ptr [rax + 0x10]")]:
        a(W("g4", site, tag, "call", expect=exp))
    a(W("g4", _symbol("WitnessR25WitnessGenHdrLutCapability45"), "hdr_lut_capability", "call", expect="call 0x3f71360"))
    # ---------------------------------------------------------------- g5 deferred ops (deferred-witness.cdb)
    a(W("g5", _symbol("begin_frame_recording_and_prior_timing_block"), "deferred_frame_input", fields=[q("gate", "@rcx")], note="survey-shared one-shot"))
    a(W("g5", _symbol("RollScaleformRendererCommandContextCall"), "deferred_menu_rollover", "call", expect="call 0x11f7180",
        fields=[q("hal", "@r12"), q("ctx", "@rdi"), d("count", "dwo(@rdi+0x1e690)")]))
    a(W("g5", _symbol("WitnessR25WitnessGenDeferredMirrorFrontier48"), "deferred_mirror_frontier",
        fields=[q("ctx", "@r14")] + cells(("qBF1C260", 0x0BF1C260, "q"))))
    a(W("g5", _symbol("RolloverRendererCommandContext"), "deferred_rollover_entry", budget=6,
        fields=[q("ctx", "@rdi"), q("caller", "poi(@rsp)-retail"), d("count", "dwo(@rdi+0x1e690)")]))
    a(W("g5", _symbol("WitnessR25WitnessGenDeferredGraphicsClear50"), "deferred_graphics_clear",
        fields=[q("ctx", "@rdi"), q("caller", "poi(@rsp)-retail"), d("count", "dwo(@rdi+0x1e690)")]))
    a(W("g5", _symbol("CrendererInitTransferTarget"), "deferred_copy_entry",
        fields=[q("ctx", "@rdi"), q("caller", "poi(@rsp)-retail"), d("count", "dwo(@rdi+0x1e690)")]))
    a(W("g5", _symbol("EnterNormalizedDeferredRendererGroup"), "deferred_normalized", budget=16,
        fields=[d("count", "@r11d"), q("grp", "@r15"), q("rdi", "@rdi"), q("rsi", "@rsi")] + dump("grp_", "@r15", 4)))
    # Packet endpoints (DEFERRED_PACKETS) are kept for reference but not armed: the r24 gates need the
    # normalized group words and tid/ctx pairs, which the sites above capture.
    for va in VFX_VBUFFER_SITES:
        a(W("g5", va, "vfx_vbuffer_consumer_hit", fields=[q("rdi", "@rdi"), q("rsi", "@rsi")]))
    for va in VISIBILITY_SITES:
        a(W("g5", va, "visibility_consumer_hit", fields=[q("rdi", "@rdi"), q("rsi", "@rsi")]))
    for va in SKY_SITES:
        a(W("g5", va, "sky_ambient_operand_hit", fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx")]))
    a(W("g5", _symbol("WitnessR25WitnessGenPmtEntry9453"), "pmt_entry_94", expect="cmp dword ptr [rbx + 0x94], -1",
        fields=[q("entry", "@rbx"), d("e94", "dwo(@rbx+0x94)")]))
    # ---------------------------------------------------------------- g6 rows 92/181
    for site, tag, exp in [(0x0654D8E6, "row92_alloc_vcall", "call qword ptr [rax + 0x10]"),
                           (0x0654D9E7, "row92_late_alloc_vcall", "call qword ptr [rax + 0x10]"),
                           (0x0654DA43, "row92_progress_slot_a0", "call qword ptr [rax + 0xa0]"),
                           (0x0654DA73, "row92_temp_callback", "call qword ptr [rax]"),
                           (0x0654DA94, "row92_callback_58", "call qword ptr [r8 + 0x58]")]:
        a(W("g6", site, tag, "call", expect=exp))
    a(W("g6", _symbol("ResolveRetailMountedPresetRowEffect"), "sps1_preset_row", "call", expect="call 0x3948fc0",
        fields=[q("row", "@r15"), q("name", "poi(@rbp-0x180)"), q("selector", "poi(@rbp-0x200)")]))
    a(W("g6", _symbol("WitnessR25WitnessGenIndexMemberDispatch55"), "index_member_dispatch", expect="jmp rax",
        fields=[q("target_rva", "@rax-retail"), q("rdi", "@rdi")]))
    a(W("g6", _symbol("WitnessR25WitnessGenOptionalMode0Worker56"), "optional_mode0_worker", expect="jmp 0xa6be20",
        fields=[d("edi", "@edi")] + cells(("qB073EC8", 0x0B073EC8, "q"))))
    a(W("g6", _symbol("WitnessR25WitnessGenTerrainFeedbackSetup57"), "terrain_feedback_setup", "call", expect="call 0x920b80",
        fields=cells(("qC36C2D0", 0x0C36C2D0, "q"), ("qC36C2C0", 0x0C36C2C0, "q"))))
    a(W("g6", _symbol("WitnessR25WitnessGenTerrainIndirectionClear58"), "terrain_indirection_clear", "call", expect="call 0x920b80",
        fields=cells(("qC36C2D0", 0x0C36C2D0, "q"), ("qC36C2C0", 0x0C36C2C0, "q"), ("qC36B9E8", 0x0C36B9E8, "q"))))
    for witness in terrain_witnesses():
        a(witness)
    # ---------------------------------------------------------------- g7 post-group lifecycle
    a(W("g7", _symbol("WitnessR25WitnessGenGameState59"), "game_state", "change", budget=32, expect="cmp r14d, 0x10",
        fields=[d("state", "@r14d")]))
    a(W("g7", _symbol("WitnessR25WitnessGenPumpGateByte60"), "pump_gate_byte", budget=4, expect="test al, al", fields=[d("al", "@al"), q("r13", "@r13")]))
    a(W("g7", _symbol("WitnessR25WitnessGenGate0617869061"), "gate_06178690", budget=4, expect="vucomiss xmm2, xmm1",
        fields=[q("rsi", "@rsi"), d("f98_f32", "dwo(@rsi+0x98)"), q("q248", "poi(@rsi+0x248)")]))
    a(W("g7", _symbol("WitnessR25WitnessGenHandshakePolarity62"), "handshake_polarity", expect="cmp byte ptr [rip",
        fields=cells(("bAFAD5F4", 0x0AFAD5F4, "d"), ("qDCECDE8", 0x0DCECDE8, "q")) +
        [d("owner_1b3", f"by(poi({G(_symbol("WitnessR25WitnessGenG191"))})+0x1b3)")]))
    a(W("g7", _symbol("Row189VisibilityAttachmentChecksAnchor31"), "keyedtarget_planner_enqueue", "call", expect="call 0x40d4180"))
    a(W("g7", _symbol("PostgroupSitesSite129"), "texfamily_state_block_040D", "call", expect="call 0x1bcb3a0"))
    for va in AUX_014C9990:
        a(W("g7", va, "prim_misc_aux_caller", "call", expect="call 0x14c9990"))
    a(W("g7", _symbol("PostgroupMapAnchorsAnchor5"), "frame_textures_entry", fields=[q("rdi", "@rdi"), q("caller", "poi(@rsp)-retail")]))
    # ---------------------------------------------------------------- g8 pump / skeleton
    a(W("g8", _symbol("Row188189Row188189Anchor40"), "particle_ordinal_factory", "call"))
    a(W("g8", _symbol("WitnessR25WitnessGenTaa2ImmediateSelection67"), "taa2_immediate_selection", expect="je",
        fields=[q("rbx", "@rbx"), q("r15", "@r15")] + cells(("w384158", 0x0E384158, "d"))))
    for va, off in [(0x062EBB6D, 0x60), (0x062EC6DE, 0x78), (0x062ECB84, 0x58), (0x062ECBB8, 0x58)]:
        a(W("g8", va, "taa2_transient_consumer", fields=[q("recv", "@r14"), q("slot", f"poi(@r14+0x{off:x})")]))
    a(W("g8", _symbol("WitnessR25WitnessGenHdrListenerE068"), "hdr_listener_e0", "call", expect="call qword ptr [rax + 0xe0]"))
    a(W("g8", _symbol("WitnessR25WitnessGenRendererListenerE069"), "renderer_listener_e0", "call", expect="call qword ptr [rax + 0xe0]"))
    a(W("g8", _symbol("WitnessR25WitnessGenMode8ParserFrontier70"), "mode8_parser_frontier", "call", expect="call rax"))
    a(W("g8", _symbol("WitnessR25WitnessGenMode8ParserFrontier71"), "mode8_parser_frontier", "call", expect="call qword ptr [r14]"))
    a(W("g8", _symbol("WitnessR25WitnessGenMode8ParserFrontier72"), "mode8_parser_frontier", "call", expect="call qword ptr [r13 + 0x60]"))
    a(W("g8", _symbol("CrendererInitTransferAnchor2"), "crenderer_key_upload", "call", expect="call 0x26a900",
        fields=cells(("bBF13920", 0x0BF13920, "d")) + [d("pending", "dwo(@rdi+0x1e690)")]))
    a(W("g8", _symbol("WitnessR25WitnessGenParticleMode8SetupResource74"), "particle_mode8_setup_resource", "call", expect="call 0x1bcbcd0"))
    a(W("g8", _symbol("WitnessR25WitnessGenRecreateOutputBank75"), "recreate_output_bank", "call", expect="call 0x851deb0"))
    a(W("g8", _symbol("WitnessR25WitnessGenSkeletonInitMode76"), "skeleton_init_mode", budget=4, expect="push rbp", fields=[d("edi", "@edi"), q("caller", "poi(@rsp)-retail")]))
    for va in SKELETON_BRANCHES:
        a(W("g8", va, "skeleton_branch_taken", "call", post=False))
    # ---------------------------------------------------------------- g9 frame path
    a(W("g9", _symbol("WitnessR25WitnessGenCleanupRoots77"), "cleanup_roots", "call", expect="call 0x1a1e5e0",
        fields=cells(("qAF8D9F0", 0x0AF8D9F0, "q"), ("qAF8D9F8", 0x0AF8D9F8, "q"))))
    for va in KEYED_040C3AA0:
        a(W("g9", va, "keyedtarget_040C3AA0_return", "call", expect="call 0x386a690"))
    a(W("g9", _symbol("WitnessR25WitnessGenKeyedtargetStorageDepthCaller78"), "keyedtarget_storage_depth_caller", "call", expect="call 0x386a690",
        fields=[d("format", "by(@rdx+7)")], post_fields=[q("root", "poi(@rax+8)")]))
    for va, receiver in ((0x009231B9, "@r14"), (0x06333AF6, "@rbx")):
        alias = G(_symbol("WitnessR25WitnessGenG79"))
        a(W("g9", va, "keyed_depth_alias_slot", expect="mov rcx, qword ptr [rip",
            fields=[d("semantic", "@eax"), q("receiver", receiver), q("alias", f"poi({alias})"),
                    q("backing", f"poi(poi({alias})+8)")],
            note="CPU install only; correlate receiver and semantic with the shader/descriptor capture"))
    a(W("g9", _symbol("PostgroupMapAnchorsAnchor13"), "aux_color_view_0184DE42", "call", expect="call 0x1bc71c0"))
    a(W("g9", _symbol("PrimTexfamilyStandaloneAnchorsAnchor13"), "aux_color_view_0386A7B4", "call", expect="call 0x1bc71c0",
        fields=[q("outer_rva", "poi(@rbp+8)-retail"), d("view_wh", "dwo(@rdi+0x38)")]
        + cells(("extent_w", 0x0BF02F94, "d"), ("extent_h", 0x0BF02F98, "d")),
        post_fields=[q("backing", "@r14"), q("view_body", "poi(@rax+0x20)")]))
    for va in (0x064EF65F, 0x064EF695, 0x064EF6CF):
        a(W("g9", va, "texture_backing_064EF4E0", "call"))
    a(W("g9", _symbol("WitnessR25WitnessGenBorrowedStreamHead82"), "borrowed_stream_head", expect="mov rdi, qword ptr [rip",
        fields=cells(("head", 0x0E376318, "q")) + [q("h80", f"poi(poi({G(_symbol("WitnessR25WitnessGenG192"))})+0x80)"),
                                                    d("h88", f"dwo(poi({G(_symbol("WitnessR25WitnessGenG192"))})+0x88)"),
                                                    d("h8C", f"dwo(poi({G(_symbol("WitnessR25WitnessGenG192"))})+0x8c)")]))
    a(W("g9", _symbol("WitnessR25WitnessGenBorrowedStreamMaterialize83"), "borrowed_stream_materialize", "call", expect="call 0x3004da0"))
    # ---------------------------------------------------------------- g10 menu UI
    a(W("g10", _symbol("WitnessR25WitnessGenOrderedViewport84"), "ordered_viewport", budget=2, expect="vmovups xmmword ptr [rcx + 0x1c0], xmm0",
        fields=[q("rcx", "@rcx"), q("caller", "poi(@rsp)-retail")]))
    a(W("g10", _symbol("UiContextCallsAnchor19"), "ordered_primitive_ring", "call", budget=4, expect="call 0x513d50"))
    a(W("g10", _symbol("UiContextCallsAnchor23"), "type_one_target_setup", "call", budget=2, expect="call 0x510d00"))
    a(W("g10", _symbol("BindRetailUiMaterialFromOrdinarySelector"), "ui_material_selector", "call", budget=12, expect="call 0x1a238b0",
        fields=[d("selector", "@esi")]))
    a(W("g10", _symbol("PrepareRetailUiTextureBinding"), "ui_texture_bind", "call", budget=6, expect="call 0x1a22d20",
        fields=[d("ordinal", "@esi"), d("cx", "@cx")] + dump("wrap_", "@rdi", 13)))
    a(W("g10", _symbol("SelectRetailUiMaterialLinkedPass"), "ui_linked_pass_recipe", budget=4, expect="movzx edx, byte ptr [r15 + 8]",
        fields=[q("recipe", "@r15"), d("r8", "by(@r15+8)")] + dump("recipe_", "@r15", 4)))
    a(W("g10", _symbol("PublishRetailUiSampledPlaneToContext"), "ui_sampled_plane_slot", budget=6, expect="mov qword ptr [r13 + r15*8 + 0x40], r12",
        fields=[q("ctx", "@r13"), q("slot", "@r15"), q("rec", "@r12")]))
    a(W("g10", _symbol("SubmitRetailUiIndexedBatch"), "ui_draw", "call", budget=3, expect="call 0x8df30",
        post_fields=[q("r14", "@r14"), q("q12118", "poi(@r14+0x12118)")]))
    a(W("g10", _symbol("WitnessR25WitnessGenUiRefExchange92"), "ui_ref_exchange", budget=2, expect="mov rax, qword ptr [r12]", fields=[q("r12", "@r12")]))
    a(W("g10", _symbol("WitnessR25WitnessGenStoreRequestV1093"), "store_request_v10", "call", expect="call qword ptr [rax + 0x10]"))
    a(W("g10", _symbol("WitnessR25WitnessGenStoreRequestV1894"), "store_request_v18", "call", expect="call qword ptr [rax + 0x18]"))
    a(W("g10", _symbol("WitnessR25WitnessGenStoreStreamingService95"), "store_streaming_service", "call", expect="call 0x21d14a0",
        fields=[q("ret0", "poi(@rsp)-retail")]))
    a(W("g10", _symbol("WitnessR25WitnessGenScaleformMeshSourceV2096"), "scaleform_mesh_source_v20", "call", expect="call qword ptr [rax + 0x20]"))
    a(W("g10", _symbol("WitnessR25WitnessGenScaleformCachePageRetire97"), "scaleform_cache_page_retire", expect="push rbp",
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("caller", "poi(@rsp)-retail")]))
    # ---------------------------------------------------------------- g11 pipelines
    a(W("g11", _symbol("WitnessR25WitnessGenInstanceCullingDispatch98"), "instance_culling_dispatch", "call", budget=4, expect="call qword ptr [rax + 0x168]",
        fields=cells(("sel0BF6EC50", 0x0BF6EC50, "d")) + [d("sel54", f"by({G(_symbol("WitnessR25WitnessGenG195"))})")]))
    # ---------------------------------------------------------------- g13 pad
    # r45-l3: the previous site 0x08422402 was the PE RVA of this instruction used as an ELF VA; it
    # landed in the JSON string UTF-8 encoder (`mov eax, esi`) and could never fire. The title's
    # pad update 0x084123B0 returns from `call scePadReadState` (stub 0x08F67390) at ELF 0x08412402
    # (PE RVA 0x08422402). ScePadData at [rbp-0xa0]: buttons +0, sticks +4, connected byte +0x4c
    # (= [rbp-0x54]); the pad object's handle is [rbx+0x5b0].
    a(W("g13", _symbol("InputAnchorsSite73"), "title_pad_update_entry", budget=3, expect="push rbp",
        fields=[q("pad_obj", "@rdi"), d("handle", "dwo(@rdi+0x5b0)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenTitlePadRead100"), "title_pad_read", budget=6, expect="cmp dword ptr [rbx + 0x5b0], 0",
        cond="$vvalid(@rbx+0x5b0,4) and $vvalid(@rbp-0xa0,8) and $vvalid(@rbp-0x54,1)",
        fields=[d("rc", "@eax"), d("handle", "dwo(@rbx+0x5b0)"), d("connected", "by(@rbp-0x54)"),
                d("buttons", "dwo(@rbp-0xa0)"), d("sticks", "dwo(@rbp-0x9c)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenTitlePadStartupEntry101"), "title_pad_startup_entry", budget=2, expect="push rbp"))
    # ---------------------------------------------------------------- g13 title audio ring (r27-t11)
    # Short single-command probes (the r25 long PCM probe did not parse). Read-only.
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMixerEntry102"), "audio_mixer_entry", budget=3, expect="push rbp",
        fields=[q("owner", "@rdi"), d("blocking_push", "by(@rdi+0x3d155)"), d("graph_count", "dwo(@rdi+0x14)"),
                d("mode", f"dwo({G(_symbol("WitnessR25WitnessGenG185"))})")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioRingModeGate103"), "audio_ring_mode_gate", budget=3, expect="mov eax, dword ptr [rip + 0x2761c04]",
        fields=[d("mode", f"dwo({G(_symbol("WitnessR25WitnessGenG185"))})")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioRingAvailTest104"), "audio_ring_avail_test", budget=6, expect="cmp eax, 0x201",
        fields=[d("avail", "@eax"), q("entry", "@r13"), q("ring", "@r14")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioRingS16First105"), "audio_ring_s16_first", budget=6, expect="mov rcx, 0xfffffffffffffff8",
        fields=[d("w0", "dwo(@rbp-0x430)"), d("w1", "dwo(@rbp-0x42c)"), d("w2", "dwo(@rbp-0x428)"), d("w3", "dwo(@rbp-0x424)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioRingAppend106"), "audio_ring_append", budget=8, expect="add dword ptr [rbx + 8], r12d",
        fields=[q("ring", "@r14"), d("prev_avail", "dwo(@rbx+8)"), d("append", "@r12d"), d("write", "dwo(@rbx+4)")]))
    # r28-u3: upstream-of-ring probes. r27 showed the ring never written and every provider port silent;
    # these answer whether the video/stream updater runs, whether the mixer graph entry exists, and whether AJM decode runs.
    a(W("g13", _symbol("WitnessR25WitnessGenAudioStreamUpdateGate107"), "audio_stream_update_gate", budget=4, expect="test al, al",
        fields=[q("owner", "@r12"), d("active_byte", "@al"), q("obj", "@rdi"),
                q("caller_elf", "poi(@rbp+8)-retail-0x10000"),
                q("decoder", "poi(@r12+0x50)"), d("movie_state", "by(@r12+0x1c4)"),
                d("route", f"by({G(_symbol("WitnessR25WitnessGenG187"))})")]))
    # The stream gate admits a movie shell, not a decoded track. Follow decoder
    # publication, its per-track PCM ring, and the engine's choice of destination.
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieArm108"), "audio_movie_arm", budget=2, expect="mov byte ptr [rbx + 0x69c], 1",
        fields=[q("slot", "@rbx"), q("movie", "poi(@rbx+8)"), d("asset_key", "dwo(@rbx+0x4c8)")]))
    for va, movie in ((0x089E06F0, "rbx"), (0x089E17CA, "r12")):
        a(W("g13", va, "audio_movie_open_result", budget=2, expect=f"mov qword ptr [{movie} + 0x50], rax",
            fields=[q("movie", f"@{movie}"), q("decoder", "@rax")]))
    # r30-w5: r29 saw one decoder open (089E17CA, decoder non-null) but no track registration, no
    # route/match probe and a shell +50 of zero at the fourth updater sample. After the store, 089E1844
    # tests shell +23E and 089E1854 closes the decoder (BinkClose 044790C0) and clears +50. These split
    # "closed by the engine right after open" from "open kept, track factory never invoked".
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieOpenPost109"), "audio_movie_open_post", budget=4, expect="test rax, rax",
        fields=[q("movie", "@r12"), q("decoder", "@rax"), d("flag23e", "by(@r12+0x23e)"),
                d("state1c4", "by(@r12+0x1c4)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieOpenClosed110"), "audio_movie_open_closed", budget=4, expect="mov qword ptr [r12 + 0x50], 0",
        fields=[q("movie", "@r12"), q("decoder", "poi(@r12+0x50)"), d("flag23e", "by(@r12+0x23e)")]))
    # r32-y2: case 2 sets the metadata-only close latch before case 4 opens.
    # Record which writer runs and the request/decoder facts, not a forced latch or gain.
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieRequestPreflightEnqueue111"), "audio_movie_request_preflight_enqueue", budget=2,
        expect="call 0x2003e20",
        fields=[q("movie", "@rbx"), q("slot", "@r12"), d("type", "by(@rdi)"),
                d("preflight", "by(@r12+0x5fa)"), q("word200", "poi(@rdi+0x218)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieRequestOpenEnqueue112"), "audio_movie_request_open_enqueue", budget=2,
        expect="call 0x2003e20",
        fields=[q("movie", "@rbx"), q("slot", "poi(@rbp-0x2eea8)"), d("type", "by(@rdi)"),
                q("source_request", "poi(@rdi+0x2c0)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieRequestExistingSource113"), "audio_movie_request_existing_source", budget=2,
        expect="mov byte ptr [r12 + 0x23e], 1",
        fields=[q("movie", "@r12"), q("request_word200", "poi(@rbp-0x4c8)"),
                d("resolve_requested", "by(@rbp-0x4b3)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieRequestResolvedSource114"), "audio_movie_request_resolved_source", budget=2,
        expect="setne byte ptr [r12 + 0x23e]",
        fields=[q("movie", "@r12"), q("resolved_source", "poi(@rbp-0x68)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieRequestClearClose115"), "audio_movie_request_clear_close", budget=2,
        expect="mov byte ptr [r12 + 0x23e], 0",
        fields=[q("movie", "@r12"), d("resolve_requested", "by(@rbp-0x4b3)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieMetadataOpen116"), "audio_movie_metadata_open", budget=2, expect="call 0x4477f50",
        fields=[q("movie", "@r12"), q("source", "poi(@rbx+0x298)"), d("flags", "@edx"),
                d("track_policy", "by(@rbx+0x214)"), d("track_id", "dwo(@rbx+0x218)"),
                *dump("movie_name", "@rbx", 4)]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieMetadataCloseGate117"), "audio_movie_metadata_close_gate", budget=2,
        expect="cmp byte ptr [r12 + 0x23e], 1",
        fields=[q("movie", "@r12"), q("decoder", "@rdi"),
                d("flag23e", "by(@r12+0x23e)"), d("tracks", "dwo(@rdi+0x38)"),
                d("frames", "dwo(@rdi+8)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioBinkFactoryBootGate118"), "audio_bink_factory_boot_gate", budget=2, expect="mov al, byte ptr [rip",
        fields=[d("gate_byte", f"by({G(_symbol("WitnessR25WitnessGenG188"))})")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioBinkFactorySet119"), "audio_bink_factory_set", "call", budget=2, expect="call 0x44762b0",
        fields=[q("factory", "@rdi"), q("arg", "@rsi")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioBinkTrackFactoryEntry120"), "audio_bink_track_factory_entry", budget=4, expect="push rbp",
        fields=[q("decoder", "@rdi"), d("rate", "@esi"), d("channels", "@edx"), q("desc", "@r8")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioBinkTrackRegister121"), "audio_bink_track_register", budget=4, expect="vmovups xmmword ptr [rax], xmm0",
        fields=[q("slot", "@rax"), q("decoder", "poi(@r14+0x74)"), q("track", "poi(@r14+0x6c)"),
                d("rate", "dwo(@r14+0x34)"), d("channels", "dwo(@r14+0x38)")]))
    # Both pre-roll and steady state publish to the private Bink track ring.
    for va, expect, entry, count in (
        (0x089DFE6E, "add dword ptr [r13 + 8], r12d", "r13", "r12d"),
        (0x089DFF6B, "add dword ptr [r12 + 8], ebx", "r12", "ebx"),
    ):
        a(W("g13", va, "audio_bink_track_publish", budget=4, expect=expect,
            fields=[q("track", "@r15"), q("decoder", "poi(@r14+0x74)"),
                    d("bytes", f"@{count}"), d("prev_avail", f"dwo(@{entry}+8)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieRouteGate122"), "audio_movie_route_gate", budget=4, expect="cmp byte ptr [rip + 0x639ccb5], 1",
        fields=[q("slot", "@r12"), q("movie", "poi(@r12+8)"), d("route", f"by({G(_symbol("WitnessR25WitnessGenG187"))})"),
                d("movie_route", "by(poi(@r12+8)+0x231)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieTrackMatch123"), "audio_movie_track_match", budget=4, expect="mov r15, qword ptr [rbx]",
        fields=[q("slot", "@rsi"), q("decoder", "@rax"), q("track", "poi(@rbx)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieTrackAvail124"), "audio_movie_track_avail", budget=4, expect="test r13d, r13d",
        fields=[q("slot", "@rsi"), q("track", "@r15"), d("avail", "@r13d"), d("route", f"by({G(_symbol("WitnessR25WitnessGenG187"))})")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieBedSpace125"), "audio_movie_bed_space", budget=4, expect="je 0x81a2ff9",
        fields=[q("slot", "@rsi"), d("bed_free", "@eax"), d("source_avail", "@r13d")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioMovieTrackMissing126"), "audio_movie_track_missing", budget=4, expect="mov dword ptr [rsi + 0x4fc], 0xc2c40000",
        fields=[q("slot", "@rsi"), q("movie", "@r13"), q("decoder", "@rax")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioGraphSelect127"), "audio_graph_select", budget=4, expect="mov qword ptr [rbp - 0x440], r13",
        fields=[q("entry", "@rax"), q("owner", "@r13"), d("blocking_push", "by(@r13+0x3d155)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioGraphReadyGate128"), "audio_graph_ready_gate", budget=4, expect="cmp byte ptr [r13 + 0x3d125], 0",
        fields=[q("entry", "@rax"), d("enabled", "by(@r13+0x3d125)"),
                q("state", "poi(@r13+0x3cf30)"), d("slot_count", "dwo(@rax+0x7d0)"),
                d("first_slot", "wo(@rax+0x628)")]))
    # The secondary-device graph bit is published from PortGetState, not AJM or Bink.
    a(W("g13", _symbol("WitnessR25WitnessGenAudioSecondaryPortStateResult129"), "audio_secondary_port_state_result", budget=3,
        expect="test eax, eax",
        fields=[q("owner", "@r14"), q("port", "poi(@r14+0x3cf30)"), d("rc", "@eax")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioSecondaryPortGraphPublish130"), "audio_secondary_port_graph_publish", budget=3,
        expect="mov byte ptr [r14 + 0x3d125], al",
        fields=[q("owner", "@r14"), d("enabled", "@al"), d("output_mask", "wo(@rbp-0x60)"),
                d("device_word4", "wo(@rbp-0x5c)")]))
    # The fingerprint at header+0x28 and +0x30 distinguishes the menu AWC from generic
    # AJM traffic. This is a bounded header read; never log or copy compressed payload.
    a(W("g13", _symbol("WitnessR25WitnessGenAudioAwcHeader131"), "audio_awc_header", budget=10,
        expect="mov eax, dword ptr [rax]",
        fields=[q("stream", "@rbx"), q("header", "@rax"), q("magic_format", "poi(@rax)"),
                q("count_offset", "poi(@rax+8)"), q("stream_first", "poi(@rax+0x28)"),
                q("stream_next", "poi(@rax+0x30)")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioAjmVoicePcmPublish132"), "audio_ajm_voice_pcm_publish", budget=4,
        expect="add dword ptr [rcx + 4], r13d",
        fields=[q("voice", "@rdi"), q("ring", "@rcx"), d("produced", "@r13d"),
                d("ring_fill_before", "dwo(@rcx+8)")]))
    # Stock menu-x1 uses 0078ACB9, not the 08381750 fallback alone. Probe the
    # actual import results so a disabled provider trace cannot hide a refusal.
    for va, tag in (
        (0x08385938, "audio_ajm_init_result"), (0x08385974, "audio_ajm_mp3_register_result"),
        (0x0838598D, "audio_ajm_opus_register_result"), (0x00B09BFE, "audio_ajm_instance_create_result"),
        (0x0078ACBE, "audio_ajm_decode_enqueue_result"), (0x00ADA59A, "audio_ajm_batch_start_result"),
        (0x00ADAE65, "audio_ajm_batch_wait_result"),
    ):
        a(W("g13", va, tag, budget=2, expect="xor ecx, ecx" if va == 0x00ADA59A else "test eax, eax",
            fields=[d("rc", "@eax")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioAjmSplitDecodeEntry133"), "audio_ajm_split_decode_entry", budget=4, expect="push rbp",
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi")]))
    a(W("g13", _symbol("WitnessR25WitnessGenAudioAjmCodecDispatch134"), "audio_ajm_codec_dispatch", budget=4, expect="xor eax, eax",
        fields=[d("codec_sel", "@esi"), q("rdi", "@rdi")]))
    # ---------------------------------------------------------------- g14 memory and backing
    for va in G14_CALLS:
        fields, post_fields = [], []
        caller_filter = None
        if va in (0x025D3512, 0x025D3538, 0x025D355E):
            # Earlier row-180 users hit these same triplet instructions. The
            # row-189 stage needs its actual parent, not a same-PC success.
            parent = "poi(@rbp+8)"
            caller_filter = f"(({parent} = ({G(_symbol("WitnessR25WitnessGenG179"))})) or ({parent} = ({G(_symbol("WitnessR25WitnessGenG180"))})))"
            outer = q("parent_rva", f"{parent}-retail")
            fields = [outer, d("root_count", "dwo(@rdi+8)"),
                      d("root_stride_word", "wo(@rdi+0xc)"), q("root_backing", "poi(@rdi+0x18)")]
            post_fields = [outer]
        if va == 0x014C9BB4:
            # This cut is shared by distinct scheduler roots. A single AL=1
            # cannot close all of them without the 014C9990 caller/recipe.
            fields = [q("factory_return", "poi(@rbp+8)-retail"),
                      q("source", "poi(@rbp-0x50)"),
                      d("root_count", "dwo(@rsi+8)"), d("stride_word", "wo(@rsi+0xc)"),
                      d("first", "dwo(@rdx)"), d("count", "dwo(@rdx+4)"),
                      d("kind", "dwo(@rdx+8)")]
            post_fields = [q("factory_return", "poi(@rbp+8)-retail"),
                           q("aux_slot", "poi(poi(@rbx+0x28)+0x18)")]
        budget = 4 if va == 0x014C9BB4 else 1
        a(W("g14", va, "resource_primitive_caller", "call", fields=fields, post_fields=post_fields,
            budget=budget, post_budget=budget, cond=caller_filter, post_cond=caller_filter))
    a(W("g14", _symbol("EngineHeapSlabReserveAllocateMapWindow"), "heap_slab_claim", budget=4, expect="mov rax, qword ptr [rip",
        fields=[q("rbx", "@rbx"), d("r14d", "@r14d")] + cells(("qAAF1C00", 0x0AAF1C00, "q"))))
    a(W("g14", _symbol("HeapSlabSuccess"), "heap_slab_rejoin", budget=4, expect="mov rax, qword ptr [rbp - 0x28]",
        fields=[q("ptr", "poi(@rbp-0x28)")]))
    a(W("g14", _symbol("WitnessR25WitnessGenAlternateMaterialPrepack137"), "alternate_material_prepack", expect="push rbp",
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx"),
                q("caller", "poi(@rsp)-retail"), q("material_word", "poi(@rdi)")]))
    a(W("g14", _symbol("WitnessR25WitnessGenAlternateMaterialAlias138"), "alternate_material_alias", "call", expect="call 0xc81bd0",
        post_fields=[d("index_word", "dwo(@r12)")]))
    a(W("g14", _symbol("WitnessR25WitnessGenRolloverSpanSubmit139"), "rollover_span_submit", "call", expect="call 0xb44e0",
        fields=[q("ctx28", "poi(@rdi+0x28)")]))
    # The null-head arm bypasses projection. On the nonempty path observe the
    # actual node and its slot field before subtraction of the legacy pool base.
    a(W("g14", _symbol("ProjectReservedCompletionNodeSlot"), "rollover_completion_node", expect="mov esi, dword ptr [rax + 0x50]",
        fields=[q("ctx", "@rdi"), q("head", "poi(@rdi+0x28)"), q("node", "@rax"),
                q("node50", "poi(@rax+0x50)"), q("pool_base", "@rdx")]))
    a(W("g14", _symbol("WitnessR25WitnessGenLegacyDescriptorTableRead141"), "legacy_descriptor_table_read", expect="mov rcx, qword ptr [rip",
        fields=[q("rdi", "@rdi"), q("rsi", "@rsi")]))
    a(W("g14", _symbol("WitnessR25WitnessGenSharedOwnerStorage142"), "shared_owner_storage", "call", expect="call 0x1bcbcd0",
        fields=dump("cfg", "@rcx", 4)))
    a(W("g14", _symbol("WitnessR25WitnessGenSharedStorageSampledView143"), "shared_storage_sampled_view", "call", expect="call 0x1bca490"))
    a(W("g14", _symbol("CreateRetailBinkPlaneTextureView"), "bink_plane_backing", "call", expect="call 0x1bcbcd0",
        fields=dump("cfg", "@rcx", 4)))
    a(W("g14", _symbol("cfg_arg_site_081A1290_01BCBCD0"), "bink_plane_backing", "call", expect="call 0x1bcbcd0",
        fields=dump("cfg", "@rcx", 4)))
    a(W("g14", _symbol("WitnessR25WitnessGenBinkPlaneWriter146"), "bink_plane_writer", expect="mov rcx, qword ptr [r14 + 0xb0]",
        fields=[q("r14", "@r14"), q("b0", "poi(@r14+0xb0)")]))
    a(W("g14", _symbol("GuardRetailBinkDecodedPlaneConsumer"), "bink_plane_consumer", expect="cmp byte ptr [r13 + 0x201], 1",
        fields=[q("r13", "@r13"), d("b201", "by(@r13+0x201)")]))
    a(W("g14", _symbol("WitnessR25WitnessGenBorrowedSlabConfigure148"), "borrowed_slab_configure", "call", expect="call 0x1bcc4e0",
        fields=dump("cfg", "@rsi", 4)))
    a(W("g14", _symbol("WitnessR25WitnessGenBorrowedNormalizedView149"), "borrowed_normalized_view", "call", expect="call 0x1bcadb0"))
    a(W("g14", _symbol("WitnessR25WitnessGenDonorAliasRelease150"), "donor_alias_release", "call", expect="call 0x1bcbab0"))
    a(W("g14", _symbol("WitnessR25WitnessGenSurvivingCacheResidency151"), "surviving_cache_residency", expect="mov r8, qword ptr [rbx]",
        fields=[q("rbx", "@rbx"), q("r8", "poi(@rbx)")]))
    a(W("g14", _symbol("CreateBorrowedOwnerFrameTextureBacking"), "borrowed_owner_frame_texture", "call", expect="call 0x1bcbcd0",
        budget=2, post_budget=2,
        fields=dump("cfg", "@rcx", 4) + [d("cfg20", "dwo(@rcx+0x20)"), d("cfg24", "by(@rcx+0x24)"),
            d("fixed", "by(@rbx+0x71)"), q("owner", "@rbx"), q("handle", "poi(@rbx+0x60)"),
            q("resolved", "poi(@rbx+0x48)"), d("view_wh", "dwo(@rsi)"), d("desc_tail", "dwo(@rsi+0xa)")],
        post_fields=[q("owner", "@rbx"), d("fixed", "by(@rbx+0x71)")]))
    # ---------------------------------------------------------------- second batch: remaining open witness rows
    # Generic capture: a call site logs arguments/target and its return; any other site logs registers.
    for pkg, sites, tag in EXTRA_AUTO:
        for va in sites:
            a(W(pkg, va, tag, "auto"))
    a(W("g3", _symbol("WitnessR25WitnessGenC26Outer153"), "c26_outer", "call", expect="call 0x3863e50",
        post_fields=cells(("qD6FF3F8", 0x0D6FF3F8, "q"))))
    # r29 v3: post-row-180 rows. Row 188 decal consumers (0318412F guard relaxed to the
    # null-cell early-out) and the trail reader that still needs a native effect object.
    a(W("v3", _symbol("WitnessR25WitnessGenDecalHitPassGate154"), "decal_hit_pass_gate", expect="cmp qword ptr [rip + 0x9bfde15], 0",
        fields=cells(("gate_cell_cd805d0", 0x0CD805D0, "q"), ("item_count_cda4394", 0x0CDA4394, "d"),
                     ("hit_effect_cell", 0x0D0B5170, "q"), ("hit_count", 0x0D0B50C8, "d"),
                     ("hit_root", 0x0CD80628, "q"), ("trail_root", 0x0CD80630, "q"),
                     ("vbuf_root", 0x0CD80638, "q"))))
    a(W("v3", _symbol("WitnessR25WitnessGenDecalHitEarlyOut155"), "decal_hit_early_out", expect="mov rcx, qword ptr [rip + 0x9f310d5]",
        fields=cells(("hit_effect_cell", 0x0D0B5170, "q"), ("hit_count", 0x0D0B50C8, "d"))))
    a(W("v3", _symbol("Row188189Row188189Anchor1"), "row188_decals_rejoin", fields=cells(
        ("hit_root", 0x0CD80628, "q"), ("trail_root", 0x0CD80630, "q"), ("vbuf_root", 0x0CD80638, "q"))))
    # r32 y4: first mode-1 frame after row 252 (08530BEA), row 252 first drain, decal item gate.
    # One-shot cell snapshots only (no memory chains): the values name the regular tail arm.
    a(W("y4", _symbol("WitnessR25WitnessGenRegularMode1Select157"), "regular_mode1_select", expect="lea rax", fields=Y4_TAIL_CELLS,
        note="Reached only with [0E384158]==1 and [0E7BBBB4]==0 after the HDR test; BF1A5B8/BF1A5C0/BF1A5C8 decide the selected color/depth"))
    a(W("y4", _symbol("WitnessR25WitnessGenRegularMode1PreRecord158"), "regular_mode1_pre_record", expect="cmp qword ptr [rip", fields=[q("rbx", "@rbx"), q("r14", "@r14")] + Y4_TAIL_CELLS,
        note="selected color (rbx) and depth (r14) entering skylinevice_record_regular_attachments (0113CB41 cut)"))
    a(W("y4", _symbol("RegularMode1CutsAnchor2"), "regular_selected_fallback", expect="xor edi, edi", fields=Y4_TAIL_CELLS,
        note="selected color was null: stock calls 064AA3C0(0), stamped UD2 at 0113D77D"))
    a(W("y4", _symbol("RegularOwnerRetireAnchorsAnchor3"), "regular_handoff_drain", expect="xchg qword ptr [rip", fields=Y4_TAIL_CELLS + [q("r13", "@r13"), q("r14", "@r14"), q("rbx", "@rbx")],
        note="1->2 handoff drain: R13/R14/RBX are the zeros swapped into AFAEDF8/AFAEE10/AFAEE08 (the old owners come out in the same xchgs)"))
    a(W("y4", _symbol("PrimViewlistsEntryAnchor2"), "row252_job_begin", fields=cells(("w384158", 0x0E384158, "d"), ("q3D1F28", 0x0E3D1F28, "q"), ("q3D1F00", 0x0E3D1F00, "q"),
                                                           ("q3D1F08", 0x0E3D1F08, "q"), ("q3D1F10", 0x0E3D1F10, "q"), ("q3D1F18", 0x0E3D1F18, "q"))))
    a(W("y4", _symbol("renderer_call_plan_transient_resources"), "row252_first_drain", fields=[q("slot", "@rdi"), q("rows", "@rsi"), q("count", "@rdx")] + cells(
        ("w384158", 0x0E384158, "d"), ("q3D1F28", 0x0E3D1F28, "q"), ("q3D1F08", 0x0E3D1F08, "q"), ("q3D1F10", 0x0E3D1F10, "q"),
        ("q3D1F18", 0x0E3D1F18, "q")), note="first call of skylinevice_place_transient_slot (patched JMP); budget 1 = first nonempty slot only"))
    a(W("y4", _symbol("PublishTransientRendererReady"), "row252_finish", fields=cells(("w384158", 0x0E384158, "d"), ("q3D1F28", 0x0E3D1F28, "q"), ("dAFAEDF0", 0x0AFAEDF0, "d"))))
    for va in Y4_MODE1_READERS:
        a(W("y4", va, "mode1_reader", fields=Y4_TAIL_CELLS[:1] + Y4_TAIL_CELLS[7:10],
            note="one-shot reachability of a [0E384158] reader after row 252 (first hit only; mode and HDR/secondary bytes)"))
    # r36 c1: row 181 after the vertex fix. Reachability of the row-181 terrain warmup and the
    # per-frame readers of the row 181 index/vertex roots (fenced by typed refusals when native).
    a(W("c1", _symbol("WitnessR25WitnessGenRow181TerrainWarmupCall164"), "row181_terrain_warmup_call", "call", expect="call 0x643d700",
        note="row 181 callback 0699BEA0 -> 0643D700 (terrain lookup/scan/warmup 0643D8CB/D8D7/DB84)"))
    a(W("c1", _symbol("WitnessR25WitnessGenRow181BoxDrawCounts165"), "row181_box_draw_counts", expect="sub rsp, 8", budget=2,
        fields=[d("n_root36_a", "dwo(@rbx)"), d("n_root36_b", "dwo(@rbx+0x60)"), d("n_root36_c", "dwo(@rbx+0x18)"),
                d("n_root42", "dwo(@rbx+0x50)")] + cells(("root36_shell", 0x0BE45C58, "q"), ("root42_shell", 0x0B3EFC88, "q")),
        note="062F6D30 (frame job 0369E590 @036A512C): 062FCD80 returns at once for a zero count; nonzero with a native root -> 062FA395/062FA412 refusal"))
    a(W("c1", _symbol("WitnessR25WitnessGenRow181VertexReaderEntry166"), "row181_vertex_reader_entry", expect="push rbp", budget=2,
        fields=[d("mode", "@edi"), d("arg", "@esi"), q("caller", "poi(@rsp)-retail")] + cells(("record0_shell", 0x0B423808, "q")),
        note="callers 036B95FD (after 011DAFA0) / 011DD471; binds record 0B423800 via 0120E120 (0120E17A vertex consumer refusal when native)"))
    a(W("c1", _symbol("WitnessR25WitnessGenRow181TerrainFrameCall167"), "row181_terrain_frame_call", "call", expect="call 0x354a0f0",
        fields=cells(("gate_c373101", 0x0C373101, "d"), ("terrain_effect_cell", 0x0C36C290, "q"), ("recipe_cell", 0x0C36C2B0, "q")),
        note="per-frame terrain 0354A0F0: feedback setup 0354A781, unlowered dispatches 0354AB6F..0354E54F, compression via 0354A300 -> 03745390"))
    # r40 g1: producers behind the remaining v3 scheduler/pool/release witness rows (static walk
    # in handoff-r40-g1.md). First hit only (budget 1 self-clears; the counter registers are full).
    a(W("g1", _symbol("WitnessR25WitnessGenSchedulerTransitionRequest168"), "scheduler_transition_request", expect="push rbp",
        fields=[d("mode", "@edi"), q("caller", "poi(@rsp)-retail")] + cells(
            ("w7BB5B0", 0x0E7BB5B0, "d"), ("w7BB610", 0x0E7BB610, "d"), ("w7BB964", 0x0E7BB964, "d"),
            ("q7BB7A0", 0x0E7BB7A0, "q"), ("q7BB7A8", 0x0E7BB7A8, "q"), ("q7BB7B0", 0x0E7BB7B0, "q"),
            ("q7BB7B8", 0x0E7BB7B8, "q")),
        note="code writer of the E7BB610 transition request (4) and E7BB7A0 epoch pair (besides 08D52DC0, "
             "vtable slot A3EB780); registered at 037D4862 with hash 52AE9CFF; rows 0318D74E / 08D57CC0"))
    a(W("g1", _symbol("WitnessR25WitnessGenFrameMarkerMagicStore169"), "frame_marker_magic_store", expect="mov dword ptr [rip + 0x5822597], eax",
        fields=[d("eax", "@eax")] + cells(("w3F5374", 0x0E3F5374, "d")),
        note="only code writer of E3F5374 (rows 0318CA69 / 0318D8D9, magic 29A5EE15), thread entry 08BD10E0"))
    a(W("g1", _symbol("EncodeRetailRawBufferViewDescriptor"), "pool_buffer_view_encode", expect="push rbp",
        fields=[q("caller", "poi(@rsp)-retail"), q("aux", "@rdi"), q("aux_vtbl", "poi(@rdi)-retail"),
                q("root", "@rsi"), d("root_count", "dwo(@rsi+8)"), d("root_stride", "wo(@rsi+0xc)"),
                d("root_kind", "dwo(@rsi+0x10)"), q("root_data", "poi(@rsi+0x18)"),
                d("first", "dwo(@rdx)"), d("count", "dwo(@rdx+4)"), d("stride", "dwo(@rdx+8)")]
              + cells(("q3BEC80", 0x0E3BEC80, "q")),
        note="legacy pool pop 0011FFF0 + buffer V# (0x5204 / 0x30005004); live caller 025D1F8D "
             "(stage 03C66630 -> 0299EF10 -> 0299F25D -> 025D6CE0 -> 025D1EF0)"))
    a(W("g1", _symbol("EncodeRetailTypedBufferViewDescriptor"), "pool_typed_view_encode", expect="push rbp",
        fields=[q("caller", "poi(@rsp)-retail"), q("aux", "@rdi"), q("aux_vtbl", "poi(@rdi)-retail"),
                q("root", "@rsi"), d("root_count", "dwo(@rsi+8)"), d("root_stride", "wo(@rsi+0xc)"),
                d("root_kind", "dwo(@rsi+0x10)"), q("root_data", "poi(@rsi+0x18)"),
                d("first", "dwo(@rdx)"), d("count", "dwo(@rdx+4)"), d("stride", "dwo(@rdx+8)")]
              + cells(("q3BEC80", 0x0E3BEC80, "q")),
        note="legacy pool pop 0011FFF0 + typed/raw V#; live caller 025D20ED (stage 03C59DE0 via 03C5A233/03C5A265)"))
    a(W("g1", _symbol("WitnessR25WitnessGenLegacyPoolPop172"), "legacy_pool_pop", expect="push rbp",
        fields=[q("caller", "poi(@rsp)-retail")] + cells(("q3BEC80", 0x0E3BEC80, "q")),
        note="callers 0148C511 / 025D1FD3 / 025D21F9; the PC runtime never initialises 0E3BEC80 (INT 41 at 00120072)"))
    a(W("g1", _symbol("WitnessR25WitnessGenDeferredReleaseEnqueue173"), "deferred_release_enqueue", expect="push rbp",
        fields=[q("caller", "poi(@rsp)-retail"), q("object", "@rdi"), q("vtbl", "poi(@rdi)-retail")],
        note="generic enqueue (13 callers) into the CPU release ring the native pump drains at 02DE7CB0"))
    return s


# ------------------------------------------------------------------- ELF / PE access
class Elf:
    def __init__(self, path: Path):
        self.b = path.read_bytes()
        phoff, = struct.unpack_from("<Q", self.b, 0x20)
        ent, num = struct.unpack_from("<HH", self.b, 0x36)
        self.segs = []
        for i in range(num):
            t, fl, off, va, pa, fsz, msz, al = struct.unpack_from("<IIQQQQQQ", self.b, phoff + i * ent)
            if t == 1:
                self.segs.append((va, off, fsz, fl))

    def read(self, va: int, n: int) -> bytes | None:
        for v, o, fs, fl in self.segs:
            if v <= va and va + n <= v + fs:
                return self.b[o + va - v:o + va - v + n]
        return None


class Pe:
    def __init__(self, path: Path):
        self.b = path.read_bytes()
        pe = struct.unpack_from("<I", self.b, 0x3C)[0]
        nsec, = struct.unpack_from("<H", self.b, pe + 6)
        opt, = struct.unpack_from("<H", self.b, pe + 20)
        first = pe + 24 + opt
        self.secs = []
        for i in range(nsec):
            vsz, va, rsz, raw = struct.unpack_from("<IIII", self.b, first + i * 40 + 8)
            self.secs.append((va, max(vsz, rsz), raw, rsz))

    def read(self, rva: int, n: int) -> bytes | None:
        for va, size, raw, rsz in self.secs:
            if va <= rva and rva + n <= va + rsz:
                return self.b[raw + rva - va:raw + rva - va + n]
        return None


def decode(elf: Elf, va: int):
    import capstone  # noqa: PLC0415
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    code = elf.read(va, 16)
    if code is None:
        return None
    for ins in md.disasm(code, va):
        return ins
    return None


# ------------------------------------------------------------------- MASM helpers
MEMFN = re.compile(r"\b(poi|qwo|dwo|wo|by)\(")
SIZES = {"poi": 8, "qwo": 8, "dwo": 4, "wo": 2, "by": 1}


def mem_reads(expr: str):
    """Yield (fn, inner, depth) for each memory function call in expr."""
    out = []

    def walk(text, depth):
        i = 0
        while True:
            m = MEMFN.search(text, i)
            if not m:
                return
            start = m.end()
            level, j = 1, start
            while level:
                if text[j] == "(":
                    level += 1
                elif text[j] == ")":
                    level -= 1
                j += 1
            inner = text[start:j - 1]
            walk(inner, depth + 1)
            out.append((m.group(1), inner, depth))
            i = j
    walk(expr, 0)
    return out


def guard_levels(exprs):
    """Group $vvalid checks by nesting so each level only dereferences validated memory."""
    levels: dict[int, list[str]] = {}
    for e in exprs:
        reads = mem_reads(e)
        if not reads:
            continue
        maxd = max(r[2] for r in reads)
        for fn, inner, depth in reads:
            # A read at depth k (inside k other reads) must be validated first.
            lvl = maxd - depth
            chk = f"$vvalid({inner},{SIZES[fn]})"
            levels.setdefault(lvl, [])
            if chk not in levels[lvl]:
                levels[lvl].append(chk)
    return [levels[k] for k in sorted(levels)]


def indirect_target(ins) -> str | None:
    op = ins.op_str
    if ins.mnemonic not in ("call", "jmp"):
        return None
    if re.fullmatch(r"0x[0-9a-f]+", op):
        return None
    if re.fullmatch(r"r\w+", op):
        return f"@{op}-retail"
    m = re.fullmatch(r"qword ptr \[(r\w+)(?: \+ (0x[0-9a-f]+|\d+))?\]", op)
    if m:
        off = m.group(2) or "0"
        return f"poi(@{m.group(1)}+{off})-retail"
    m = re.fullmatch(r"qword ptr \[rip \+ (0x[0-9a-f]+)\]", op)
    if m:
        return f"poi({G(ins.address + ins.size + int(m.group(1), 16))})-retail"
    return None


def esc(s: str) -> str:
    return s.replace('"', '\\"')


# ------------------------------------------------------------------- emission
class Emitter:
    def __init__(self, elf: Elf, pe: Pe | None):
        self.elf, self.pe = elf, pe
        self.next_id = BP_FIRST
        self.regs = list(COUNTER_REGS)
        self.lines: list[str] = []
        self.manifest: list[list[str]] = []
        self.errors: list[str] = []
        self.used: dict[int, tuple[str, str]] = {}
        self.slot_reg: str | None = None
        self.slot_k = 0

    def bp_id(self) -> int:
        n = self.next_id
        self.next_id += 1
        if n > BP_LAST:
            raise SystemExit("breakpoint ID range 4200-4998 exhausted")
        return n

    def reg(self, what: str) -> str:
        """A whole pseudo-register (change detection state)."""
        if not self.regs:
            raise SystemExit(f"no pseudo-register left for {what}")
        return self.regs.pop()

    def counter(self, what: str):
        """An 8-bit hit counter packed into a shared pseudo-register: (read expr, increment cmd)."""
        if self.slot_reg is None or self.slot_k == 8:
            self.slot_reg = self.reg(what)
            self.slot_k = 0
            self.lines.append(f"r @${self.slot_reg}=0")
        r, k = self.slot_reg, self.slot_k
        self.slot_k += 1
        return f"((@${r} >> 0n{8 * k}) & 0xff)", f"r @${r}=@${r}+0x{1 << (8 * k):x}", f"{r}:{k}"

    def classify(self, va: int, size: int):
        stock = self.elf.read(va, size)
        if self.pe is None:
            return "unchecked", stock
        cur = self.pe.read(va + PE_DELTA, size)
        prev_e = self.elf.read(va - 1, 1)
        prev_p = self.pe.read(va + PE_DELTA - 1, 1)
        if cur == stock:
            return "stock", stock
        if prev_e == prev_p and cur and cur[0] in (0xE9, 0xE8, 0xFF, 0xCC, 0x0F):
            return "patch-start", cur
        return "inside-patch", cur

    @staticmethod
    def byte_check(addr: str, data: bytes) -> str:
        parts, i = [], 0
        n = min(len(data), 8)
        while i < n:
            if n - i >= 4:
                parts.append(f"(dwo({addr}+{i}) = 0x{struct.unpack_from('<I', data, i)[0]:08x})")
                i += 4
            elif n - i >= 2:
                parts.append(f"(wo({addr}+{i}) = 0x{struct.unpack_from('<H', data, i)[0]:04x})")
                i += 2
            else:
                parts.append(f"(by({addr}+{i}) = 0x{data[i]:02x})")
                i += 1
        return " and ".join(parts)

    def printf(self, head: str, fields) -> str:
        """head: 'pkg=.. site=.. tag=..'; returns escaped .printf chain ending in newline."""
        fmts = ["tid=%x"]
        args = ["@$tid"]
        for name, expr, f in fields:
            fmts.append(f"{name}=%{'p' if f == 'p' else 'x'}")
            args.append(expr)
        chunks = []
        first = True
        for k in range(0, len(fmts), 8):
            fs, ar = fmts[k:k + 8], args[k:k + 8]
            text = ("R25W " + head + " " if first else " ") + " ".join(fs)
            last = k + 8 >= len(fmts)
            if last:
                text += "\\\\n"
            chunks.append(f'.printf \\"{text}\\", ' + ", ".join(ar))
            first = False
        return "; ".join(chunks)

    def guarded(self, head: str, fields) -> str:
        levels = guard_levels([e for _, e, _ in fields])
        body = self.printf(head, fields)
        for depth in reversed(range(len(levels))):
            cond = " and ".join(levels[depth])
            body = (f".if ({cond}) {{ {body} }} .else {{ .printf \\\"R25W {head} tid=%x unreadable={depth + 1}\\\\n\\\", @$tid }}")
        return body

    def emit_bp(self, w: W, va: int, tag: str, fields, budget: int, cond: str | None, ins, role: str):
        size = ins.size if ins is not None else 1
        if va in self.used:
            # One breakpoint per address: a second definition would replace the first.
            other = self.used[va]
            self.manifest.append([w.pkg, f"{w.site:08X}", tag, f"{va:08X}", f"0x{va + PE_DELTA:x}", other[0], role,
                                  str(budget), f"shared-address:{other[1]}", "", "", w.note])
            return
        status, armed_bytes = self.classify(va, size)
        stock = self.elf.read(va, size)
        site = f"{w.site:08X}"
        head = f"pkg={w.pkg} site={site} tag={tag}" + (f" at={va:08X}" if va != w.site else "")
        bid = self.bp_id()
        addr = G(va)
        self.used[va] = (str(bid), f"{w.pkg}/{site}/{tag}")
        if status == "inside-patch" and self.pe is not None and role == "site":
            # Break at the installer's jump instead: it replaced the instruction run containing the site,
            # so the guest state there is the stock state on entry to that run.
            for back in range(1, 24):
                x = va - back
                if (self.pe.read(x + PE_DELTA, 1) != self.elf.read(x, 1)
                        and self.pe.read(x + PE_DELTA - 1, 1) == self.elf.read(x - 1, 1)):
                    start = decode(self.elf, x)
                    if start is not None and x + start.size <= va:
                        self.next_id -= 1
                        del self.used[va]
                        return self.emit_bp(w, x, tag, fields, budget, cond, start, "patch-start-of-site")
                    break
        if status == "inside-patch":
            msg = f"{w.pkg} {site} {tag}: {va:08X} lies inside an installed patch; not armed"
            if role == "site":
                self.errors.append(msg)
            else:
                # A return breakpoint behind a later installer's patch only loses its post-call
                # fields; the call-site breakpoint itself stays armed. Report, do not abort the boot.
                print("WARN " + msg)
            self.lines.append(f".echo R25W_NOT_ARMED {head} reason=inside-patch-at-generation")
            self.manifest.append([w.pkg, site, tag, f"{va:08X}", f"0x{va + PE_DELTA:x}", str(bid), role, str(budget),
                                  "inside-patch", "", ";".join(n for n, _, _ in fields), w.note])
            return
        checks = [self.byte_check(addr, stock)]
        if status == "patch-start" and armed_bytes != stock:
            checks.append(self.byte_check(addr, armed_bytes))
        check = " or ".join(f"({c})" for c in checks)
        reg = None
        if w.kind == "change" and role == "site":
            cnt, inc, reg = self.counter(f"{w.pkg} {tag}")
            sreg = self.reg(f"{w.pkg} {tag} state")
            reg += f",{sreg}"
            expr = fields[0][1]
            self.lines.append(f"r @${sreg}=0xffffffff")
            log = self.guarded(head, [("hit", cnt, "x")] + fields)
            cmd = (f".if ({expr} != @${sreg}) {{ .if ({cnt} < 0n{budget}) {{ {inc}; r @${sreg}={expr}; "
                   f"{log} }} .else {{ bc {bid} }} }}; gc")
        elif budget > 1:
            if budget > 255:
                raise SystemExit(f"budget {budget} exceeds an 8-bit counter")
            cnt, inc, reg = self.counter(f"{w.pkg} {tag}")
            log = self.guarded(head, [("hit", cnt, "x")] + fields)
            inner = f".if ({cnt} < 0n{budget}) {{ {inc}; {log} }} .else {{ bc {bid} }}"
            cmd = (f".if ({cond}) {{ {inner} }}; gc" if cond else f"{inner}; gc")
        else:
            log = self.guarded(head, fields)
            cmd = (f".if ({cond}) {{ {log}; bc {bid} }}; gc" if cond else f"{log}; bc {bid}; gc")
        if va == 0x019886AF:
            # The survey runner rewrites exactly this one-shot form to share its frame hook.
            bp = f'bp /1 {addr} "{self.guarded(head, fields)}; gc"'
        else:
            bp = f'bp{bid} {addr} "{cmd}"'
        self.lines.append(f".if ({check}) {{")
        self.lines.append(f"    {bp}")
        self.lines.append(f"}} .else {{ .echo R25W_NOT_ARMED {head} reason=bytes }}")
        self.manifest.append([w.pkg, site, tag, f"{va:08X}", f"0x{va + PE_DELTA:x}", str(bid), role, str(budget),
                              status, reg or "", ";".join(n for n, _, _ in fields), w.note])

    def add(self, w: W):
        ins = decode(self.elf, w.site)
        if ins is None:
            self.errors.append(f"{w.pkg} {w.site:08X} {w.tag}: cannot decode")
            return
        text = f"{ins.mnemonic} {ins.op_str}"
        if w.expect and w.expect not in text:
            self.errors.append(f"{w.pkg} {w.site:08X} {w.tag}: expected '{w.expect}', found '{text}'")
            return
        fields = list(w.fields)
        if w.kind == "auto":
            if ins.mnemonic in ("call", "jmp"):
                w.kind = "call"
            else:
                w.kind = "at"
                fields = [q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx"),
                          q("rax", "@rax"), q("rbx", "@rbx"), q("ret0", "poi(@rsp)-retail")] + fields
        if w.kind == "call":
            if ins.mnemonic not in ("call", "jmp"):
                self.errors.append(f"{w.pkg} {w.site:08X} {w.tag}: kind=call on '{text}'")
                return
            tgt = indirect_target(ins)
            base = [q("rdi", "@rdi"), q("rsi", "@rsi"), q("rdx", "@rdx"), q("rcx", "@rcx"), q("r8", "@r8"),
                    q("r9", "@r9")]
            if tgt:
                base.insert(0, q("target_rva", tgt))
            stack = [q(f"s{i * 8:x}", f"poi(@rsp+0x{i * 8:x})") for i in range(4)]
            fields = base + stack + fields
        self.emit_bp(w, w.site, w.tag, fields, w.budget, w.cond, ins, "site")
        post = w.post if w.post is not None else (w.kind == "call" and ins.mnemonic == "call")
        if post:
            ret = w.site + ins.size
            rins = decode(self.elf, ret)
            pf = [q("rax", "@rax")] + list(w.post_fields)
            self.emit_bp(w, ret, w.tag + "_ret", pf, w.post_budget, w.post_cond, rins, "return")


PCM_BLOCK = r'''$$ g13 title PCM probe removed: its bp command does not parse under the condensed include and halted two runs.
.echo R25W_NOT_ARMED pkg=g13 site=08387811 tag=title_audio_advance_pcm reason=removed
'''


# Opt-in runner profile: the already-installed owners take these samples instead
# of stopping the process. A stock PE still gets the CDB probes. The regular
# begin anchor is the inner owner detour, not the untouched outer test AL.
# Map: sample ELF VA -> (owner detour ELF VA, overwritten bytes, native fields, budget).
NATIVE_HOT = {
    0x000B5631: (0x000B561C, 7, "bank;row;active;pending;armed", 12),
    0x0113C928: (0x019886AF, 0x01988713 - 0x019886AF,
                 "phase;status;" + ";".join(n for n, _, _ in FRAME_WORDS), 36),
    0x0847EC62: (0x0847EC62, 0x0847ECCB - 0x0847EC62, "rbx;r14d;qAAF1C00", 16),
    0x0847ECCB: (0x0847EC62, 0x0847ECCB - 0x0847EC62, "phase;ptr", 16),
    0x00512C2A: (0x00512C2A, 0x00512C39 - 0x00512C2A, "rcx;parent_rva;receiver;descriptor", 2),
}


def native_hot(w: W, pe: Pe | None):
    if pe is None or w.site not in NATIVE_HOT:
        return None
    anchor, length, fields, budget = NATIVE_HOT[w.site]
    window = pe.read(anchor + PE_DELTA, length)
    if window and window[:1] == b"\xe9" and window[5:] == b"\x90" * (length - 5):
        return fields, budget
    return None


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--pe", type=Path, help="attached retail.exe to classify sites against")
    ap.add_argument("--native-hot", action="store_true", help="use matching native owners for hot traces (requires matching DLL and SKYLINEVICE_TRACE_WITNESS=1)")
    here = Path(__file__).resolve().parent
    ap.add_argument("--out", type=Path, default=here / "r25-witness.cdb")
    ap.add_argument("--manifest", type=Path, default=here / "r25-witness-manifest.tsv")
    ap.add_argument("--r51-s12", action="store_true", help="standalone second-half census profile (do not combine with broad r25)")
    ap.add_argument("--r51-s12-row252-rows", action="store_true", help="include the full row252 decoder in the s12 planner breakpoint")
    args = ap.parse_args()
    if args.r51_s12_row252_rows and not args.r51_s12:
        ap.error("--r51-s12-row252-rows requires --r51-s12")
    em = Emitter(Elf(args.elf), Pe(args.pe) if args.pe else None)
    if args.r51_s12:
        if em.pe is None:
            ap.error("--r51-s12 requires the exact staged --pe")
        sys.path.insert(0, str(here))  # also usable with py -I
        from r51_s12_witness import populate
        row252_js = here.parent / "title-startup/ps5-row252-placement-witness.js" if args.r51_s12_row252_rows else None
        specs = populate(em, row252_js)
    else:
        specs = spec()
        for w in specs:
            native = native_hot(w, em.pe) if args.native_hot else None
            if native is None:
                em.add(w)
                continue
            fields, budget = native
            em.manifest.append([w.pkg, f"{w.site:08X}", w.tag, "", "", "", "native", str(budget),
                                "native", "", fields, w.note if w.site != 0x0113C928 else
                                "Native decision and frame words before stock success tail; not outer AL"])
    bp_count = sum(r[8] in ("unchecked", "stock", "patch-start") for r in em.manifest)
    header = [
        "$$ R25 w1 witness boot profile (generated by tools/boot/r25_witness_gen.py; do not edit by hand).",
        "$$ Diagnostic only: every value printed is a live witness for an r24 open gate, not a fix.",
        "$$ Load with run-menu-batch -ExtraCdb <this file>. Sites are ELF VA + 0x10000 (retail+RVA).",
        "$$ Each site is armed only if the staged PE holds the bytes seen at generation (stock or patch start).",
        "$$ Output lines: 'R25W pkg=.. site=<ELF VA> tag=.. tid=.. k=v ...' parsed by tools/boot/r25_witness_parse.py.",
        "$$ Reserves BP IDs 4200-4999 and $t0-$t13, $t15-$t18. Not combinable with the postgroup, milestone,",
        "$$ deferred, pad or audio-pcm witness files (shared addresses/registers). Cancel: bc 4200-4999",
        f"$$ Generated from {len(specs)} witness specs, {bp_count} breakpoints.",
        "",
    ]
    body = header + em.lines + ["", PCM_BLOCK.rstrip(), "", ".echo R25W_WITNESS_ARMED"]
    # The runner joins included lines with ';' on one cdb command line: a ';' inside a '$$'
    # comment ends the comment and the rest parses as a command.
    body = [ln.replace(";", ",") if ln.lstrip().startswith("$$") else ln for ln in body]
    args.out.write_text("\n".join(body) + "\n", encoding="ascii")  # text mode already writes CRLF
    cols = ["pkg", "site_elf", "tag", "bp_elf", "bp_rva", "bp_id", "role", "budget", "generation_status",
            "counter", "fields", "note"]
    args.manifest.write_text("\n".join("\t".join(r) for r in [cols] + em.manifest) + "\n", encoding="utf-8")
    statuses: dict[str, int] = {}
    for r in em.manifest:
        statuses[r[8]] = statuses.get(r[8], 0) + 1
    print(f"wrote {args.out} ({bp_count} breakpoints, {len(em.manifest)} manifest rows; {statuses}); counters left {em.regs}")
    for e in em.errors:
        print("ERROR", e)
    return 1 if em.errors else 0


if __name__ == "__main__":
    sys.exit(main())
