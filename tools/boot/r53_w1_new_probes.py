"""r53 w1: probes that no earlier witness profile had.

Every ELF VA below was decoded from the original eboot.elf and is checked again by the Emitter (`expect`).
Registers are the SysV registers live AT the site instruction. A probe only reads; nothing changes a title decision.

New probes (pkg "w1"):
  * startup-group main-thread return 0449C70B (and the 0449C6EE enter, 0449D655/0449D689 wait/join returns),
  * per-row retirement of the startup group at 08ABF098 (row, callback, hash, state, phase, pending count [sched+0xB0]
    BEFORE the counted decrement) and the zero arm 08ABF100,
  * lifecycle step 01848C70 (entry state [rdi+0x12], gate bytes, stage-4 store 01848D4E, gate-fail arm 01848D73),
  * row 238 gates (camera cell read 019654D4, camera +0x714 byte 01963F7B, callback entry 05449920, rollover edge
    01964ED6, 0196DAF4),
  * water grid CPU-versus-GPU writer question (r50-r1): view pointers/contents at the first sampler read 01158EE0,
    render-path binder 062DC87D, and a hardware write watch on the CPU views armed at 0386F249 (after 0386F520 has
    derived and zeroed them). The `ba` arming lives in a separate script file (one quoting level); see
    r53_w1_profiles.py (`WATER_ARM`).

The stage value eax&3FFFFF at 03C5E153 already exists (r51-s11 `stage_03C5E130_key_lookup`) and is carried by the
profile builder as-is; a second probe at that address would replace it (cdb: one plain bp per address).
"""
from __future__ import annotations

import struct
from pathlib import Path

import sys as _symbols_sys
_symbols_sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
from installers.symbols import sym as _symbol

ELF_PATH = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")

# Globals recovered from the instructions (rip-relative operands of the original ELF).
SCHED_CELL = 0x0DCDBCA0     # 0449C712: mov rbx, [rip+..]  (startup scheduler object; PE 0DCEBCA0)
LIFE_FLAGS = 0x09FAD5F4     # 01848C99: cmp byte [..], 1   (PE 0x0AFBD5F4)
CAM_GLOBAL = None           # resolved below from 019654D4
LIFE_CTX = None             # resolved below from 01848CA6
GRID_EDGE = 0x0BF68BD8      # r50-r1: [BF68BD8] = edge (square), [BF68BDC] second dimension
GRID_CELLS = 0x0BF68C50     # r50-r1: ten tile cells at +k*0x20, CPU view pointer at cell+0x10


def rip_target(site: int) -> int:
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


def view_slot(k: int) -> int:
    return GRID_CELLS + k * 0x20 + 0x10


def new_specs(W, q, d, dump, cells, G):
    out = []
    a = out.append
    cam = rip_target(_symbol("MenuWitnessRow238CameraCell"))
    life_ctx = rip_target(_symbol("WitnessR53W1NewProbesRipTarget2"))
    sched = f"poi({G(SCHED_CELL)})"
    edge = f"dwo({G(GRID_EDGE)})"
    note = lambda s: f"r53-w1: {s}"

    # ---- startup group on the main thread ------------------------------------------------------------------
    a(W("w1", _symbol("WitnessR53W1NewProbesStartupGroupMainEnter3"), "startup_group_main_enter", "call", post=False, budget=1, expect="call 0x449d4b0",
        fields=[q("sched", "@rbx"), d("pending_b0", "dwo(@rbx+0xb0)"), d("w48", "dwo(@rbx+0x48)")],
        note=note("main thread enters the startup group job; the first hit carries the main TID (all later "
                  "w1 main-thread lines compare against it)")))
    a(W("w1", _symbol("CheckRetailOuterStartupPendingWord"), "startup_group_wait_return", budget=1, expect="mov eax, dword ptr [rbx + 0x48]",
        fields=[q("sched", "@rbx"), d("w48", "dwo(@rbx+0x48)"), d("pending_b0", "dwo(@rbx+0xb0)")],
        note=note("return of the job wait 08ADC880 (the old ENGINE_INITIAL_GROUP_CALLBACK_RETURN, PE 044AD655)")))
    a(W("w1", _symbol("WitnessR53W1NewProbesStartupGroupOuterJoin5"), "startup_group_outer_join", budget=1, expect="mov byte ptr [rbx + 0xc1], 0",
        fields=[q("sched", "@rbx"), d("w48", "dwo(@rbx+0x48)"), d("pending_b0", "dwo(@rbx+0xb0)")],
        note=note("after the 0x80000000 credit exchange (old ENGINE_INITIAL_OUTER_JOIN, PE 044AD689)")))
    a(W("w1", _symbol("MenuWitnessStartupGroupMainReturn"), "startup_group_main_return", budget=1, expect="mov rbx, qword ptr [rip",
        fields=[q("sched", sched), d("pending_b0", f"dwo({sched}+0xb0)"), d("w48", f"dwo({sched}+0x48)"),
                d("running_c1", f"by({sched}+0xc1)"), d("ring_head", f"wo({sched}+0x5a0)"),
                d("ring_tail", f"wo({sched}+0x5a4)"), d("n634", f"dwo({sched}+0x634)"), q("rax", "@rax")],
        note=note("main-thread return of the startup group (old ENGINE_INITIAL_OUTER_RETURN, PE 044AC70B): "
                  "pending_b0 is the counted row wait, 0 = every counted row retired")))

    # ---- per-row completion and pending count (cold: at most one hit per counted row) ----------------------
    a(W("w1", _symbol("MenuWitnessStartupRowRetire"), "startup_row_retire", budget=250, expect="cmp byte ptr [r13 + 0xe0], 3",
        fields=[q("row", "@r13"), q("cb_rva", "poi(@r13+0x50)-retail"), q("inner_rva", "poi(@r13+0x58)-retail"),
                d("hash", "dwo(@r13+0xdc)"), d("state", "dwo(@r13+0xf0)"), d("phase", "by(@r13+0xe0)"),
                d("pending_b0", "dwo(@rbx+0xb0)"), q("sched", "@rbx")],
        note=note("scheduler worker, after the row callback and before the counted decrement `lock dec [rbx+0xB0]` "
                  "(phase 3 skips the decrement). Join cb_rva (ELF+0x10000) or inner_rva with "
                  "census/r52-u7-rows.tsv and r52-scheduler-rows-u8.tsv; pending_b0 is the count BEFORE this row")))
    a(W("w1", _symbol("MenuWitnessStartupGroupPendingZero"), "startup_group_pending_zero", budget=2, expect="mov rax, qword ptr [rbx]",
        fields=[q("sched", "@rbx"), q("row", "@r13"), d("pending_b0", "dwo(@rbx+0xb0)")],
        note=note("last counted row retired (`je 08ABF100` after the decrement): the waiting main thread is released")))

    # ---- lifecycle 01848C70 ----------------------------------------------------------------------------------
    gate = [d("flag_5F4", f"by({G(LIFE_FLAGS)})"), d("flag_5F5", f"by({G(LIFE_FLAGS + 1)})"),
            q("ctx_cell", f"poi({G(life_ctx)})"), d("ctx_1b3", f"by(poi({G(life_ctx)})+0x1b3)")]
    a(W("w1", _symbol("WitnessR25WitnessGenHandshakePolarity62"), "lifecycle_step_state", "change", budget=24, expect="cmp byte ptr [rip",
        fields=[d("stage", "wo(@rdi+0x12)"), q("rdi", "@rdi")] + gate,
        note=note("lifecycle step 01848C70 entry; fires when [rdi+0x12] changes (hot, so only in the hot profile). "
                  "Admission needs flag_5F4==1 and ctx_1b3==1; the body ends with [rdi+0x12]=4 at 01848D4E")))
    a(W("w1", _symbol("WitnessR53W1NewProbesLifecycleStage4Store10"), "lifecycle_stage4_store", budget=1, expect="mov word ptr [rax + 0x12], 4",
        fields=[q("rax", "@rax"), d("prev_stage", "wo(@rax+0x12)")] + gate,
        note=note("the lifecycle transition to 4 happened (stage value before the store)")))
    a(W("w1", _symbol("WitnessR53W1NewProbesLifecycleGateFail11"), "lifecycle_gate_fail", budget=4, expect="mov rdi, qword ptr [rip",
        fields=[d("stage", "wo(poi(@rbp-0x108)+0x12)")] + gate,
        note=note("admission refused: which gate byte kept the lifecycle step from running")))

    # ---- row 238 gates ---------------------------------------------------------------------------------------
    a(W("w1", _symbol("RunRetailStartupRow238_7DEB7A6F"), "row238_callback_entry", budget=2, expect="push rbp",
        fields=[q("ret0", "poi(@rsp)-retail"), q("rdi", "@rdi")],
        note=note("row 238 (hash 7DEB7A6F) callback entry; pairs with the scheduler row lines")))
    a(W("w1", _symbol("MenuWitnessRow238CameraCell"), "row238_camera_cell", budget=3, expect="mov rsi, qword ptr [rip",
        fields=[q("cell", f"poi({G(cam)})"), q("ret0", "poi(@rsp)-retail")],
        note=note(f"[{cam:08X}] read by 019654B0 (EvaluateRetailCameraAgainstTlsActiveCamera wrapper): zero = early "
                  "exit 01965A14 (the task's [0DCCA190]; value taken from the instruction operand)")))
    a(W("w1", _symbol("MenuWitnessRow238Camera714"), "row238_camera_714", budget=3, expect="cmp byte ptr [rdi + 0x714], 1",
        fields=[q("cam", "@rdi"), d("b714", "by(@rdi+0x714)"), q("ret0", "poi(@rsp)-retail")],
        note=note("copied camera +0x714 must be 1 for the evaluation body (else jne 01964824)")))
    a(W("w1", _symbol("call_RolloverRendererCommandContext_CameraUpdate"), "row238_rollover_edge", "call", post=False, budget=2, expect="call 0x11f7180",
        fields=[d("occ_12138", "dwo(@r14+0x12138)"), d("occ_1213c", "dwo(@r14+0x1213c)"),
                d("occ_12140", "dwo(@r14+0x12140)"), d("class_word", "dwo(@rsi)")],
        note=note("rollover edge: reached only above half ring occupancy and class 0x02000000")))
    a(W("w1", _symbol("produce_transient_camera_constant_range"), "row238_sibling_call", "call", post=False, budget=2, expect="call 0x90520",
        fields=[q("r14", "@r14"), q("r13", "@r13"), d("shifted", "@r15d")],
        note=note("sibling 0196D7D6 family: arguments of the call that retires an old constant binding")))

    # ---- water grid: CPU or GPU writer (r50-r1) ---------------------------------------------------------------
    views = [(k, view_slot(k)) for k in (0, 5, 9)]
    view_fields = [d("edge", edge)]
    for k, slot in views:
        v = f"poi({G(slot)})"
        view_fields += [q(f"view{k}", v), d(f"v{k}_d0", f"dwo({v})"), d(f"v{k}_d1", f"dwo({v}+4)")]
    view_fields += [d("v0_mid", f"dwo(poi({G(view_slot(0))})+4*({edge}*{edge}/2))")]
    a(W("w1", _symbol("WitnessR53W1NewProbesWaterViewsAfterDerive17"), "water_views_after_derive", budget=1, expect="xor edi, edi",
        fields=view_fields,
        note=note("after 0386F520 derived and memset the ten CPU views: pointers (0 = native backing left +0x18 null) "
                  "and first dwords. WATER_ARM is attached here: hardware write watches on views 0/5/9")))
    a(W("w1", _symbol("WitnessR53W1NewProbesWaterSamplerFirstRead18"), "water_sampler_first_read", budget=3, expect="push rbp",
        fields=[q("ret0", "poi(@rsp)-retail"), q("rdi", "@rdi")] + view_fields,
        note=note("first CPU sampler read of the views: all-zero values here with a rendering water pass means the "
                  "grid is written by the GPU (needs a readback); nonzero values mean a CPU writer ran (see "
                  "water_view_cpu_write lines for who)")))
    a(W("w1", _symbol("WitnessR53W1NewProbesWaterRenderBind19"), "water_render_bind", "call", post=False, budget=2, expect="call 0x23f890",
        fields=[q("ctx", "@rdi"), q("tile_owner", "@rdx"), d("class", "@r8d")] + view_fields[:4],
        note=note("render-path binder of the grid backing through 0023F890 class 0x83 (r50-r1 open consumer)")))
    return out
