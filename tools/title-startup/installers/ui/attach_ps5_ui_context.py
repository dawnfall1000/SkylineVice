"""Ordered UI context at the selected 00512B40 engine record, not an AGC adapter."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


from installers.symbols import ANYPS5_TLS_INDEX_RVA, sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.prim.attach_ps5_txd_views import _SAVE, _move

SHIFT = 0x10000
BEGIN = b"skylinevice_begin_ordered_ui_context"
GATE = b"skylinevice_ordered_ui_context_gate"
END = b"skylinevice_end_ordered_ui_context"
# package 12c: temporary group target and typed surface restore (startup_ui_restore.rs)
ACQUIRE = b"skylinevice_ordered_ui_temp_acquire"
TEMP_BEGIN = b"skylinevice_ordered_ui_temp_begin"
RESTORE_POP = b"skylinevice_ordered_ui_restore_pop"
RESTORE_POSITION = b"skylinevice_ordered_ui_restore_position"
RESTORE_DRAW = b"skylinevice_ordered_ui_restore_draw"
RESTORE_EXPORTS = (ACQUIRE, TEMP_BEGIN, RESTORE_POP, RESTORE_POSITION, RESTORE_DRAW)
CHILD_VIEWPORT = b"skylinevice_ordered_sf_child_viewport"
# === package 12b: composite/fallback null-context owner (attach_ps5_ui_composite.py) ===
from installers.ui.attach_ps5_ui_composite import (  # noqa: E402
    EXPORTS as COMPOSITE_EXPORTS, OWNED as COMPOSITE_OWNED, install_ui_composite)
# UI video layer frame-texture quad (attach_ps5_bink_ui_frame.py, ui/startup_bink_ui_frame.rs).
from installers.ui.attach_ps5_bink_ui_frame import (  # noqa: E402
    EXPORTS as BINK_UI_FRAME_EXPORTS, install_bink_ui_frame)
BASE_EXPORTS = (BEGIN, GATE, END) + RESTORE_EXPORTS + COMPOSITE_EXPORTS + BINK_UI_FRAME_EXPORTS
EXPORTS = BASE_EXPORTS + (CHILD_VIEWPORT,)
# === end package 12b ===

CALLER_RETURN = sym("ResumeRetailTypeOneUiAfterViewportContent")
# r181: the queued route reaches 00512B40 from 00507400 (call [rax+0x30] at 00507428).
QUEUED_CALLER_RETURN = sym("ApplyRetailScaleformCaptureViewportReturn")
RING = 0
TARGET = 1
RESTORE = 2
# The target's qualified full-color no-list arm rejoins at the stock mask
# sentinel store (005135B7), beyond legacy +9BA0 loads. Surface restore is
# distinct: its +258/+2A0 input and surface draw are still guarded.
TARGET_REJOIN = sym("UiContextTargetRejoin")
RING_PROLOGUE = "554889e541574156"
# r78: the gates key on the console context [HAL+9BA0]. [HAL+258] is the
# CPU MatrixState that the now-successful InitHAL (02F38090) allocates; it
# no longer selects the stock-only path.
CALLS = (
    (sym("UiContextCallsAnchor19"), "e8300e0000", sym("ProcessRetailUiOrderedPrimitiveRing"), 0x9BA0, RING),
    (sym("UiContextCallsAnchor21"), "e825e9ffff", sym("UiContextCallsSite22"), 0x9BA0, TARGET),
    (sym("UiContextCallsAnchor23"), "e8bed5ffff", sym("UiContextCallsSite24"), 0x9BA0, RESTORE),
)
RETURN = (sym("UiContextReturnAnchor8"), "488d65d85b")  # normal post-cookie epilogue, before RBP is popped
SURFACE_DRAW = (sym("UiContextSurfaceDrawAnchor9"), "41ff9130020000")
SURFACE_DRAW_RESUME = sym("UiContextSurfaceDrawResume")
# Retail temporary-target producer and setup (static; see startup_ui_restore.rs).
# 00514E2F: the stock 02F66F80 call (returns the retained surface holder in RAX).
TEMP_ACQUIRE = (sym("UiContextTempAcquireAnchor10"), "e84c21a502", sym("UiContextTempAcquireSite11"))
# 0050CB8E: ctx reset 034668A0 of the flag-8 arm of 0050C0F0, null renderer+0x258.
TEMP_BEGIN_SITE = (sym("UiContextTempBeginSiteAnchor12"), "488bbb58020000e8069df502")
TEMP_BEGIN_RETURN = sym("UiContextTempBeginReturn")      # the only caller admitted: 00514E8A -> 0050C0F0
TEMP_BEGIN_REJOIN = sym("UiContextTempBeginRejoin")      # after the CPU-only store 0050CC26
# 00510DE9: ctx restore block of 00510D00, rejoining at the CPU part (0051122D).
RESTORE_POP_SITE = (sym("UiContextRestorePopSiteAnchor13"), "4c8bbb58020000")
RESTORE_POP_REJOIN = sym("UiContextRestorePopRejoin")
# 00513778: the legacy ctx +0x2A0 block read of the restore (rdx = stack copy).
RESTORE_POSITION_SITE = (sym("UiContextRestorePositionSiteAnchor14"), "c5fc1081a0020000")


def build_surface_frontier(base, draw_iat=None):
    """Typed draw 005137F7 (renderer vtbl+0x230 = 08D091C0).

    Stock when the legacy context exists. With a null context the draw is
    native only if the temp target, both constant blocks, the selector program
    and the draw state are native (the bridge returns 1 and the thunk resumes
    at 005137FE, the stock call's exact return); otherwise the focused UD2.
    """
    va, original = SURFACE_DRAW
    t = _Thunk(base, va + SHIFT, original, {} if draw_iat is None else {"draw": draw_iat})
    _check_caller(t, "stock")
    t.emit("4883bb5802000000")  # legacy renderer context
    t.rel("0f84", "null_ctx" if draw_iat is not None else "reject")
    t.at("stock")
    t.restore()
    t.emit("50")
    t.rel("488d05", t.site + len(bytes.fromhex(original)))
    t.emit("4887042441ffa130020000")  # exact return PC, then JMP [r9+230]
    if draw_iat is not None:
        t.at("null_ctx")
        # (image, renderer, texture, block A, block B)
        t.emit(_move("r8", "rcx"))
        t.emit(_move("rcx", "rdx"))
        t.emit(_move("rdx", "rsi"))
        t.emit(_move("rsi", "rbx"))
        t.image()
        t.call("draw")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.rel("e9", SURFACE_DRAW_RESUME + SHIFT)
    return t


def build_temp_acquire(base, acquire_iat):
    """Run the stock 02F66F80, then register its result natively (RAX kept)."""
    va, original, callee = TEMP_ACQUIRE
    t = _Thunk(base, va + SHIFT, original, {"acquire": acquire_iat})
    t.code = bytearray()  # the stock call comes first, at the original alignment
    t.rel("e8", callee + SHIFT)
    t.emit(_SAVE)
    # (image, renderer, dims, surface): dims is still at [RBP-0x60] (00514DF7).
    t.emit(_move("rcx", "rax"))
    t.emit("488b55a0")
    t.emit(_move("rsi", "rbx"))
    t.image()
    t.call("acquire")
    t.emit("83f802")
    t.rel("0f84", "reject")
    t.restore()
    t.resume()
    return t


def build_temp_begin(base, begin_iat):
    """Null-context arm of 0050C0F0 (flags 8): replaces 0050CB8E..0050CC3B."""
    va, original = TEMP_BEGIN_SITE
    t = _Thunk(base, va + SHIFT, original, {"begin": begin_iat})
    t.emit("4883bba09b000000")  # r78: live console context [rbx+9BA0]: stock
    t.rel("0f85", "stock")
    t.rel("488d05", TEMP_BEGIN_RETURN + SHIFT)
    t.emit("48394508")  # cmp [rbp+8],rax: only the 00514E8A call
    t.rel("0f85", "reject")
    # (image, renderer, surface r13, flags [rbp-0xc4], rect [rbp-0xf0])
    t.emit(_move("rdx", "r13"))
    t.emit("8b8d3cffffff")
    t.emit("4c8b8510ffffff")
    t.emit(_move("rsi", "rbx"))
    t.image()
    t.call("begin")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    # r78: an initialised HAL has its MatrixState at [rbx+258]; the window
    # 0050CB8E..0050CC3B is then pure CPU on it (034668A0 SetLegacyCtxTransform
    # writes MatrixState +120..+1FC, 0050CC20/0050CC34 its +1BC/+280, 0050CC26
    # HAL+118C) and runs stock after the native begin.
    t.emit("4883bb5802000000")
    t.rel("0f85", "matrix_state")
    # 0050CBC1..: r9d/r8/r10 reload, then the CPU store of 0050CC26.
    t.emit("448b8d3cffffff")
    t.emit("4c8b8528ffffff")
    t.emit(_move("r10", "r13"))
    t.emit("808b8c11000001")
    t.rel("e9", TEMP_BEGIN_REJOIN + SHIFT)
    t.at("matrix_state")
    t.replay(8, 12)  # mov rdi,[rbx+258]; call 034668A0; resume 0050CB9A
    t.at("stock")
    t.restore()
    t.replay(8, 12)  # mov rdi,[rbx+258] then the relative call 034668A0
    return t


def build_restore_pop(base, pop_iat):
    """00510DE9: with a null ctx skip the ctx restore block, keep the CPU pop."""
    va, original = RESTORE_POP_SITE
    t = _Thunk(base, va + SHIFT, original, {"pop": pop_iat})
    t.emit("4883bba09b000000")  # r78: live console context [rbx+9BA0]: stock
    t.rel("0f85", "stock")
    t.emit(_move("rsi", "rbx") + _move("rdx", "rbp"))  # r83: frame of 00510D00 (EndDisplay pop return)
    t.image()
    t.call("pop")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    # r78: with a MatrixState ([rbx+258], InitHAL) the block 00510DE9..0051122D
    # is CPU-only on it (no +9BA0 read, no call): run it stock.
    t.emit("4883bb5802000000")
    t.rel("0f85", "stock_block")
    t.rel("e9", RESTORE_POP_REJOIN + SHIFT)
    t.at("stock_block")
    t.replay()
    t.at("stock")
    t.restore()
    t.replay()
    return t


def build_restore_position(base, position_iat):
    """00513778: RCX is the legacy ctx; with none, block A is written to [RDX]."""
    va, original = RESTORE_POSITION_SITE
    t = _Thunk(base, va + SHIFT, original, {"position": position_iat})
    t.emit("4885c9")  # test rcx,rcx
    t.rel("0f85", "stock")
    t.emit(_move("rsi", "rbx"))  # (image, renderer, dst = RDX)
    t.image()
    t.call("position")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.emit("c5fc1002")  # vmovups ymm0,[rdx]: the block just written
    t.resume()
    t.at("stock")
    t.restore()
    t.replay()
    return t


def emit_begin(t):
    """Use this as the widened viewport thunk's native-only callback."""
    # rdx = resolved descriptor, rsi = receiver, rcx = saved XMM0.
    # RBP is the live 00512B40 frame. The bridge independently verifies the
    # saved parent capture against the selected packet from the child frame.
    t.emit("4889f24889de4889e14989e8")
    # spill +0xd0 is the original RSP, whose +0x60 is the selected packet.
    t.emit("4c8b9c24000200004d8b8b30010000")
    t.image()
    t.call("viewport")


def _check_caller(t, miss):
    # r181: the ordered 00512B40 frame of either known route (direct 018E4B82, queued 0050742B).
    t.rel("488d05", CALLER_RETURN + SHIFT)
    t.emit("48394508")  # cmp [rbp+8],rax
    t.rel("0f84", f"caller_ok_{len(t.code)}")
    label = f"caller_ok_{len(t.code) - 6}"
    t.rel("488d05", QUEUED_CALLER_RETURN + SHIFT)
    t.emit("48394508")
    t.rel("0f85", miss)
    t.at(label)


def _exact_call(t, callee, *, ring_prologue=False):
    # Tail transfer with the original call's exact stack and return PC.
    t.emit("50")
    t.rel("488d05", t.site + 5)
    t.emit("48870424")
    if ring_prologue:
        t.emit(RING_PROLOGUE)  # incumbent public entry independently byte-checks this window
        callee += len(bytes.fromhex(RING_PROLOGUE))
    t.rel("e9", callee + SHIFT)


def build_gate(base, row, gate_iat, *, live_ring=False):
    va, original, callee, slot, kind = row
    site = va + SHIFT
    t = _Thunk(base, site, original, {"gate": gate_iat})
    _check_caller(t, "stock")
    t.emit(b"\x48\x83\xbb" + struct.pack("<I", slot) + b"\x00")  # cmp qword [rbx+slot],0
    t.rel("0f85", "stock")
    # (image, renderer, child RBP, operation, original RSI). RSI is a pair
    # only at the ring call. Other operations use it only as a raw witness.
    t.emit(_move("r8", "rsi"))
    t.emit(_move("rsi", "rbx"))
    t.emit(_move("rdx", "rbp"))
    t.emit(b"\xb9" + struct.pack("<I", kind))
    t.image()
    t.call("gate")
    if kind == RESTORE:
        # Armed (status 1): run the stock pop. 00510DE9 skips only its ctx part.
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        _exact_call(t, callee)
    elif kind in (RING, TARGET):
        if kind == RING and live_ring:
            t.emit("83f803")
            t.rel("0f84", "native_ring")
        if kind == TARGET and live_ring:
            t.emit("83f804")                # r59: end of a native child begin
            t.rel("0f84", "native_end")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.resume(TARGET_REJOIN if kind == TARGET else None)
    else:
        t.rel("e9", "reject")
    if kind == RING and live_ring:
        t.at("native_ring")
        t.restore()
        _exact_call(t, callee, ring_prologue=True)
    if kind == TARGET and live_ring:
        # Stock 00511EA0 with its exact return 0051357B (END_JOIN below).
        t.at("native_end")
        t.restore()
        _exact_call(t, callee)
    t.at("stock")
    t.restore()
    _exact_call(t, callee)
    return t


def build_end(base, end_iat):
    va, original = RETURN
    t = _Thunk(base, va + SHIFT, original, {"end": end_iat})
    _check_caller(t, "stock")
    t.emit(_move("rsi", "rbp"))
    t.image()
    t.call("end")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.at("stock")
    t.restore()
    t.replay()
    return t


# Direct renderer calls and legacy TLS dereferences not covered by the
# ordinary room/target contract. Keep their stock predicates in front of
# these focused stops. The tail bind sites check the actual RDI context.
LEGACY_FRONTIERS = (
    (sym("UiContextLegacyFrontiersAnchor25"), "e8f40091ff", "rdi", sym("SwitchRetailLegacyCommandRange")),  # active inter-range B8
    (sym("UiContextLegacyFrontiersAnchor27"), "80bf2c22010001", "rdi", None),    # 018E4600(0) pre-range
    (sym("UiContextLegacyFrontiersAnchor28"), "80b82c22010001", "rax", None),    # 018E4600(0) restore
    (sym("UiContextLegacyFrontiersAnchor29"), "e86da86701", "tls", sym("CompositeRetailSelectedColorIntoOutput")),
    (sym("UiContextLegacyFrontiersAnchor31"), "80b82c22010001", "rax", None),    # fallback weak branch
    (sym("UiContextLegacyFrontiersAnchor32"), "8a832c220100", "rbx", None),      # fallback direct branch
    (sym("UiContextLegacyFrontiersAnchor33"), "e8ca9bf9fb", "rdi", sym("UiCompositeSitesSite41")),
    (sym("UiContextLegacyFrontiersAnchor35"), "e8be9af9fb", "rdi", sym("UiCompositeSitesSite41")),
)

# Keep the ordinary CPU queue and preparation; stop at the first unserved
# draw or alternative dispatch. For short indirect calls check/replay the preceding
# setup bytes, preserving the exact original *call* and its return address.
# r78 (HAL live): narrowed to the routes the static map does not serve.
# Served and therefore no longer frontiers (census/r78-sfhal-map.tsv):
#   00513FC3 call 01A1FFA0: its console windows have the null-context owner
#            attach_ps5_sf_hal_draw.py (ui/startup_sf_hal_draw.rs);
#   00513F5E / 00514010 transform pushes 00514430 / 005141F0: CPU only
#            (MatrixState [HAL+258] rows and the HAL+190/+1D8 stacks);
#   00514075 emit vcall and 005140D0 prepare vcall: admitted only for the
#            complex-mesh item methods (RING_VCALLS below).
RING_FRONTIERS = (
    (sym("UiContextRingFrontiersAnchor37"), "498b3f488b55d0", None, None),  # retry prepare vcall (cache full, wait=1)
    (sym("UiContextRingFrontiersAnchor45"), "e8ed3a9c08", sym("UiContextRingFrontiersSite46"), None),  # full/grow drains
    (sym("UiContextRingFrontiersAnchor48"), "488bbbd80f0000", None, 0xFD8),  # mesh cache unlock (r101 op 3)
    (sym("UiContextRingFrontiersAnchor49"), "488bbbe00f0000", None, 0xFE0),  # glyph cache unlock (r101 op 3)
    (sym("UiContextRingFrontiersAnchor50"), "498b4c240889c0", None, None),  # follow-up draw vcall
)
# (site, original, admitted RAX targets): the complex-mesh ring item.
# Emit (vptr +18): 01A1FD90 / 08F0A490 tail-jump to 01A1FDF0, which calls 01A1FFA0.
# Prepare (vptr +10): 005162B0 / 08F0A360, the complex-mesh prepare (guard
# [item+2C]==0) that fills the mesh cache through 02FE2440 (ui cache mirror op 7).
RING_VCALLS = (
    (sym("UiContextRingFrontiersAnchor44"), "488b55d04889f7",
     (sym("SfHalComplexEmitDispatch"), sym("SfHalComplexEmitDispatchAlt"))),
    (sym("UiContextRingFrontiersAnchor47"), "488b55d083e101",
     (sym("SfHalAlternatePrepare"), sym("SfHalAlternatePrepareAlt"))),
)
# r99: the batch flush 005126D0 (callers EndScene 00511EE3, ordered parent
# 00513490, restore 00513832) walks the same ring with its own copy of the
# ring's dispatch. With a null console context ([HAL+9BA0], RBX = HAL) the
# same frontier set applies there; the complex-mesh item methods are admitted
# exactly as in RING_VCALLS. (site, original, kind, arg):
#   "trap"  always a focused stop;   "vcall" admit RAX in arg only;
#   "unlock" nonnull [HAL+arg] admitted only by the op-3 identity bridge.
FLUSH_FRONTIERS = (
    (sym("SfHalFlushRetryPrepare"), "498b3f488b55d0", "trap", None),   # retry prepare (cache full, wait=1)
    (sym("SfHalFlushItemEmitVcall"), "488b55d04889f7", "vcall",
     (sym("SfHalComplexEmitDispatch"), sym("SfHalComplexEmitDispatchAlt"))),
    (sym("SfHalFlushItemPrepareVcall"), "488b55d0410fb6cd", "vcall",
     (sym("SfHalAlternatePrepare"), sym("SfHalAlternatePrepareAlt"))),
    (sym("SfHalFlushFollowUpDrawVcall"), "498b4c240889c0", "trap", None),  # follow-up draw vcall
    # r101: cache unlock vcalls, admitted by identity in skylinevice_sf_hal_init op 3
    # (mesh cache HAL+9BA8 / 02547D30 with every locked buffer's vt+20 = 02547DA0;
    # glyph cache HAL+C120 / 036E4BF0), then the stock instructions run unchanged.
    (sym("SfHalFlushAuxCallbackFd8"), "488bbbd80f0000", "unlock", 0xFD8),
    (sym("SfHalFlushAuxCallbackFe0"), "488bbbe00f0000", "unlock", 0xFE0),
    (sym("SfHalFlushAuxCallbackFd8Tail"), "488bbbd80f0000", "unlock", 0xFD8),
    (sym("SfHalFlushAuxCallbackFe0Tail"), "488bbbe00f0000", "unlock", 0xFE0),
)
# r99: the complex-mesh emit 01A1FDF0 (R14 = HAL) side paths: an item of kind
# [rsi+54] >= 0xC calls 02588A20, and the exit with [emit+18] != 0 calls
# 01A1DD50; both read [HAL+9BA0] first. Stock menu meshes are kinds 4 and 9,
# so neither is served: focused stops under a null context.
EMIT_SIDE_FRONTIERS = (
    (sym("SfHalComplexEmitFilterCall"), "e8df8ab600", "call", sym("ScaleformHalComplexEmitFilterPush")),
    (sym("SfHalComplexEmitFilterPopCall"), "e8ebddffff", "call", sym("ScaleformHalComplexEmitFilterPop")),
)


UNLOCK_OP = 3


def _unlock_bridge(t, va, slot):
    """r101: null [HAL+slot] (RBX = HAL) replays stock; otherwise the op-3
    bridge (image, 3, ELF site, HAL) returns 1 to replay stock, else reject."""
    if "frontier_log" not in t.iats:
        raise ValueError(f"cache unlock site {va:08X} needs the sf-hal bridge")
    t.emit(b"\x48\x83\xbb" + struct.pack("<I", slot) + b"\x00")   # cmp qword [rbx+slot],0
    t.rel("0f84", "stock")
    t.emit(b"\xba" + struct.pack("<I", va) + b"\xbe" + struct.pack("<I", UNLOCK_OP))
    t.emit("4889d9")                                          # mov rcx,rbx (HAL)
    t.image()
    t.call("frontier_log")
    t.emit("83f801")
    t.rel("0f84", "stock")
    t.rel("e9", "reject")


VCALL_TARGET_OP = 4


class _StockVcallThunk(_Thunk):
    """r333: an item vcall frontier has no refusal arm: the thunk ends in the
    stock call for every target, so finish() emits no reject block / UD2."""

    def finish(self):
        for offset, target in self.fixups:
            if isinstance(target, str):
                target = self.labels[target]
            struct.pack_into("<i", self.code, offset, target - self.base - offset - 4)
        return self.code


def _vcall_tail(t, va, targets):
    """Guest RAX is the call target. Listed complex-mesh targets replay stock
    silently (their native cuts own them); any other target is logged once per
    (site, target) through op 4 (rcx = target) and replays stock as well."""
    t.emit("4c8b9c2400020000")                            # guest GPR spill
    t.emit("498b4340")                                    # guest RAX
    for target in targets:
        t.rel("488d0d", target + SHIFT)
        t.emit("4839c8")
        t.rel("0f84", "stock")
    if "frontier_log" in t.iats:
        t.emit("4889c1")                                  # mov rcx,rax (target)
        t.emit(b"\xba" + struct.pack("<I", va) + b"\xbe" + struct.pack("<I", VCALL_TARGET_OP))
        t.image()
        t.call("frontier_log")
    t.at("stock")
    t.restore()
    t.replay()


def build_null_frontier(base, row, *, hal_reg="rbx", log_iat=None):
    """r99: a frontier scoped only by the null console context [HAL+9BA0]."""
    va, original, kind, arg = row
    iats = {} if log_iat is None else {"frontier_log": log_iat}
    t = (_StockVcallThunk if kind == "vcall" else _Thunk)(base, va + SHIFT, original, iats)
    t.emit({"rbx": "4883bba09b000000", "r14": "4983bea09b000000"}[hal_reg])
    t.rel("0f85", "stock")
    if kind == "vcall":
        _vcall_tail(t, va, arg)
        return t
    if kind == "unlock":
        _unlock_bridge(t, va, arg)
    t.rel("e9", "reject")
    t.at("stock")
    t.restore()
    if kind == "call":
        _exact_call(t, arg)
    else:
        t.replay()
    if log_iat is not None:
        _log_frontier(t, va)
    return t


# The two ordered callers of the ring: 00512F1B (return 00512F20) and the
# explicit-state dispatch 00514190 (005141C6, return 005141CB) reached from
# 00512F40 inside the same 00512B40 frame.
RING_CALLER_RETURNS = (sym("UiContextBuildFrontierSite128"), sym("SfHalExplicitRingReturn"))


# This incoming edge also reaches the stock no-work epilogue. Verify the
# identity/flags/count tests before admitting only that route without +258.
ORDERED_DRAW = sym("DispatchRetailUiPreparedPrimitiveDraw")
VIEWPORT_DRAW = (sym("DrawPreparedViewportRingBatchCall"), "e8bed65001", sym("DrawRetailUiPreparedPrimitiveBatches"), None)
ORDERED_DRAW_EMPTY_ANCHORS = (
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor51"), "488bbbd00f0000"),                  # RDI=[ring+FD0] (HAL)
    (sym("MenuWitnessOrderedRingContextPrecut"), "4883c6f0"),                        # adjusted draw packet
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor53"), "488d0d11e7ffff"),                  # HAL slot +118 identity
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor54"), "488b07488b80180100004839c80f85f8220000"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor55"), "418b44245ca8080f8483140000"),      # bit 3 clear -> 01A21480
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor56"), "837e40000f8479140000"),            # zero draw count -> 01A21480
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor57"), "4885db0f84e9220000483b9dc0feffff0f842d140000"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor58"), "488b4b204885c90f8409130000"),      # absent cache -> 01A21394
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor59"), "488b5b08483b9dc0feffff0f85d9ecffffe9a0000000"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor60"), "498b0424488d1d9bd2ffff488b80d00000004839d80f859d0e0000"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor61"), "4981c4d09d000041837c2478017f0c49837c2460000f8597010000"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor62"), "488b05218b9c08488b00483b45d00f85b1090000"),  # only cookie + return
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor63"), "554889e541574156"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor64"), "488bbbd00f0000"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor65"), "4883c6f0"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor66"), "e83bf2ffff"),
    (sym("UiContextOrderedDrawEmptyAnchorsAnchor67"), "e89eeeffff"),
    (sym("CallRetailTypeOneUiViewportRenderer"), "e8bedfc2fe"),
)

# 00512E63 is the actual child viewport producer call, not the root-bounds
# store or the 005128DD draw dispatch. Keep the 00514755 begin-failure gate.
CHILD_VIEWPORT_SITES = (
    (sym("UiContextChildViewportSitesAnchor69"), "488bb358020000488b06", sym("UiContextChildViewportAnchorsAnchor76")),
    (sym("UiContextChildViewportSitesAnchor71"), "e8b9030000", sym("UiContextChildViewportAnchorsAnchor78")),
)
CHILD_VIEWPORT_ANCHORS = (
    (sym("UiContextChildViewportAnchorsAnchor73"), "e808180000"),
    (sym("UiContextChildViewportAnchorsAnchor74"), "4c8b7590"),                 # R14 = selected input, saved in the callee
    (sym("UiContextChildViewportAnchorsAnchor75"), "84c00f8413050000"),        # refusal bypasses both new sites
    (sym("UiContextChildViewportAnchorsAnchor76"), "c5f81045a8c5fc104dac"),    # original integer record reload
    (sym("UiContextChildViewportAnchorsAnchor77"), "c5fa119b90110000"),        # CPU rectangle commit precedes op 1
    (sym("UiContextChildViewportAnchorsAnchor78"), "41807e4001"),              # optional temp branch remains stock
    (sym("UiContextChildViewportAnchorsAnchor79"), "83635cf7"),                # original begin-failure flag clear
    (sym("UiContextChildViewportAnchorsAnchor80"), "488b87a09b0000"),          # first command viewport load
)


def build_child_viewport(base, op, iat):
    va, original, rejoin = CHILD_VIEWPORT_SITES[op]
    t = _Thunk(base, va + SHIFT, original, {"viewport": iat})
    t.rel("488d05", sym("UiContextBuildChildViewportSite122") + SHIFT)
    t.emit("48394508")                     # [RBP+8] is producer caller
    t.rel("0f85", "stock")
    # r78: HAL+258 is the CPU MatrixState (InitHAL 02F38090); only a live
    # console context +9BA0 keeps the stock-only path.
    t.emit("4883bba09b000000")
    t.rel("0f85", "stock")
    # (image, HAL, selected child record, producer RBP, op)
    t.emit(_move("rsi", "rbx") + _move("rdx", "r14") + _move("rcx", "rbp"))
    t.emit(b"\x41\xb8" + struct.pack("<I", op))
    t.image()
    t.call("viewport")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    # r78: with a MatrixState the original CPU work runs after the native
    # record: op 0 the MatrixState window 00514850..00514A74 (no +9BA0 read,
    # no call), op 1 the stock 00514F10 whose console tail 00515217 has its
    # own null-context cut (CHILD_VIEWPORT_TAIL).
    t.emit("4883bb5802000000")
    t.rel("0f85", "matrix_state")
    t.resume(rejoin)
    t.at("matrix_state")
    if op == 0:
        t.replay()
    else:
        _exact_call(t, sym("UiContextBuildChildViewportSite123"))
    t.at("stock")
    t.restore()
    if op == 0:
        t.replay()
    else:
        _exact_call(t, sym("UiContextBuildChildViewportSite123"))
    return t


# r78: 00515217 `mov rax,[rdi+9BA0]` in UpdateRetailViewportMatrices 00514F10:
# the console viewport compare/store (ctx+121E8..). The CPU part above it
# computed the integer viewport [rbp-0x30] (x, y, w, h as f32) and the depth
# lanes [rbp-0x20]. Every null-context caller publishes to the current native
# target; the stock caller and CPU matrix prefix are not changed.
CHILD_VIEWPORT_TAIL = (sym("SfHalViewportMatricesContextLoad"), "488b87a09b0000",
                       sym("SfHalViewportMatricesEpilogue"))


def build_child_viewport_tail(base, iat):
    va, original, epilogue = CHILD_VIEWPORT_TAIL
    t = _Thunk(base, va + SHIFT, original, {"viewport": iat})
    t.emit("4883bfa09b000000")              # live console context: stock
    t.rel("0f85", "stock")
    # (image, HAL = RDI, unused child, caller RBP, op 2, tail RBP in R9).
    # Do not dereference child-only locals on this shared tail.
    t.emit("4889fe")                        # mov rsi,rdi
    t.emit("488b4d00")                      # mov rcx,[rbp]
    t.emit("31d2")                          # xor edx,edx
    t.emit(b"\x41\xb8" + struct.pack("<I", 2))
    t.emit(_move("r9", "rbp"))
    t.image()
    t.call("viewport")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(epilogue)
    t.at("stock")
    t.restore()
    t.replay()
    return t


# 00514750 -> 0050E380 nonempty child begin (startup_sf_child_begin.rs). Only
# the two windows that dereference the null +9BA0 are cut; the callback walk,
# CPU resets, mode setter and the empty-stack refusal 0050E064 stay stock.
# op 0: the inlined 08CF7C50(hal, 1, 0) inside 0050DFB0, rejoining 0050E1F0
# (flag 4, AL=1, epilogue). op 1: the 0050E380 success tail, rejoining the
# cookie epilogue 0050E4FC with AL=1. A live context replays stock; any other
# null-context caller is the focused stop, since stock would fault there.
CHILD_BEGIN = b"skylinevice_ordered_sf_child_begin"
EXPORTS = EXPORTS + (CHILD_BEGIN,)
MASK_MODE = (sym("UiContextChildBeginHalMethod08CF7C50"), "448b87f8010000")
CHILD_BEGIN_SITES = (
    # (ELF VA, original, rejoin, required [RBP+8] return)
    (sym("UiContextChildBeginSitesAnchor81"), "488b83a09b0000", sym("UiContextChildBeginAnchorsAnchor92"), sym("UiContextChildBeginSitesSite83")),
    (sym("UiContextChildBeginSitesAnchor84"), "488b8ba09b0000", sym("UiContextChildBeginAnchorsAnchor95"), sym("UiContextChildViewportAnchorsAnchor75")),
)
CHILD_BEGIN_ANCHORS = (
    (sym("UiContextChildBeginAnchorsAnchor87"), "e82b9cffff84c00f8413050000"),  # sole direct begin call + success test
    (sym("UiContextChildBeginAnchorsAnchor88"), "e80dfbffff84c0"),               # sole 0050DFB0 call + result test
    (sym("UiContextChildBeginAnchorsAnchor89"), "4883bbb001000000"),             # empty surface stack: stock false
    (sym("UiContextChildBeginAnchorsAnchor90"), "483981c8020000"),               # vslot +2C8 == 08CF7C50 guards op 0
    (sym("UiContextChildBeginAnchorsAnchor91"), "0fb793569f0000"),               # depth/stencil id at HAL+9F56
    (sym("UiContextChildBeginAnchorsAnchor92"), "834b5c04b001"),                 # flag 4, AL=1, epilogue
    (sym("UiContextChildBeginAnchorsAnchor93"), "4883b9c824010000"),             # ctx index object (+124C8)
    (sym("UiContextChildBeginAnchorsAnchor94"), "88936b9f0000"),                 # saved primitive store (+9F6B)
    (sym("UiContextChildBeginAnchorsAnchor95"), "498b0f483b4dd8"),               # cookie epilogue, EAX preserved
    (sym("UiContextTargetRejoin"), "c6836b9f0000ff"),               # end restores the 0xFF sentinel
)
# Matching end: gate kind 1 status 4 runs stock 00511EA0 (flags & 6 == 6), then
# 0051357B, the inlined 08CF7AB0 restore of ctx+1222D from +9F6B, joins
# 005135B7 natively (op 2). The flush leaf 00511EE3 -> 005126D0 may take
# the guarded stock CPU iterator; no legacy material or draw may run there.
END_JOIN = (sym("UiContextEndJoinAnchor17"), "488b83a09b0000", sym("UiContextTargetRejoin"))
END_ANCHORS = (
    (sym("UiContextEndAnchorsAnchor97"), "488b03488d0d4d457e084889df488b80880000004839c8"),  # vslot +88 == 08CF7AB0
    (sym("UiContextEndAnchorsAnchor98"), "8a936b9f0000"),                 # saved primitive read (+9F6B)
    (sym("UiContextEndAnchorsAnchor99"), "8b475c83e0068945bc83f8060f854d"),  # flags & 6 selects the flush
    (sym("UiContextEndAnchorsAnchor100"), "e8e8070000"),                   # flush leaf 005126D0, return 00511EE8
    (sym("UiContextEndAnchorsAnchor101"), "4c39f00f8571050000"),           # vslot +D0 == 01A1E6F0 (inlined tail)
    (sym("UiContextEndAnchorsAnchor102"), "41837e78027f0b49837e6000"),     # cache-tail no-op predicate
    (sym("UiContextEndAnchorsAnchor103"), "83635cfb"),                     # flag 4 cleared after the stack release
    (sym("UiContextEndAnchorsAnchor104"), "837dbc060f94c0"),               # returns flags&6 == 6
    (sym("UiContextEndAnchorsAnchor105"), "83bff80f000000"),               # +FF8 / +FE8 callback arm
    (sym("UiContextEndAnchorsAnchor106"), "8b8310100000413b442410"),       # prepare cursor == ring+10
    (sym("UiContextEndAnchorsAnchor107"), "488b8b08100000488d3523eeafff"), # prepare storage +1008, skip method
    (sym("UiContextEndAnchorsAnchor108"), "e8fc2b00004c89e64d89f085c074a0"), # result zero skips retry/drain
    (sym("UiContextEndAnchorsAnchor109"), "418b4424143b8310100000"),       # draw cursor == +1010
    (sym("UiContextEndAnchorsAnchor110"), "498b4c240889c048c1e004488b34014c8d3c01"),  # [ring+8][index], R15=slot
    (sym("UiContextEndAnchorsAnchor111"), "83bb0010000000755a"),          # ordinary draw suppression
    (sym("UiContextEndAnchorsAnchor112"), "4c3bbbd81000000f849b020000"),   # same-slot +10E0 reuse
    (sym("UiContextEndAnchorsAnchor113"), "4c3bbb181000000f8507010000"),   # scoped limit vs intrusive list
    (sym("UiContextEndAnchorsAnchor114"), "488b8b7010000048898be0100000"), # scoped RCX published to +10E0
    (sym("UiContextEndAnchorsAnchor115"), "8b4630448b46404139c00f8243010000"),  # alternate watermark walk
    (sym("UiContextEndAnchorsAnchor116"), "49833f00418b442414"),           # exact stock slot retirement/rejoin
    (sym("UiContextEndAnchorsAnchor117"), "488b4610488b4808"),             # non-scoped sentinel load into RCX
    (sym("UiContextEndAnchorsAnchor118"), "4531ed498b06488945d0837a2c000f853d030000"), # early prepare refusal
    (sym("UiContextEndAnchorsAnchor119"), "4489e8"),                       # return cleared result on refusal
)


def build_end_join(base, iat):
    va, original, rejoin = END_JOIN
    t = _Thunk(base, va + SHIFT, original, {"begin": iat})
    t.emit("4883bba09b000000")              # live command context: stock restore
    t.rel("0f85", "stock")
    # r181: no caller test; the bridge (op 2) closes the open record of any route
    # (is_ordered_parent) and logs anything else before a refusal.
    # (image, HAL, parent RBP, op 2)
    t.emit(_move("rsi", "rbx") + _move("rdx", "rbp"))
    t.emit(b"\xb9" + struct.pack("<I", 2))
    t.image()
    t.call("begin")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    t.replay()
    return t


# 01A1E140 has already compared mode/reference or raster against the CPU
# cache. Check the full inline windows but displace only the context loads.
MASK_END = (
    (0x01A1E1B6, "488b83a09b00000fb7bb609f00006639b81e2201000f85890000003990182201000f85b3000000"
                 "8993fc010000ba62030000480fa3f27249c783f80100000600000031d2be14000000488d3d9a9b2d07"
                 "80bb1002000000440fb780282201000f44f203b30c0200004839b9a00200000fb79473029f0000"
                 "664139d00f858b000000c783f801000006000000", 0x01A1E241, 4),
    (0x01A1E31E, "488b8ba09b00008a9403689f000038911c2201007529", 0x01A1E334, 5),
)


# 01A1DD50. After removing the mask, the CPU compares the remaining count
# with the cached mode/reference. Preserve both unchanged-state branches and
# the cleanup before them. Mode 1 and mode 6 have colour class 1 in the
# 09EC3B60 rows, so op 3 reproduces the inline BT 362h colour decision.
MASK_POP_ROOT = sym("ScaleformHalComplexEmitFilterPop")
MASK_POP_JOIN = MASK_POP_ROOT + 0x144  # 01A1DE94
MASK_POP_ANCHORS = (
    (MASK_POP_ROOT + 0x8C, "418b76d4488b038b8bf80100008b93fc01000085f60f856201000089ce83f60109d60f8490000000"),
    (MASK_POP_ROOT + 0x209, "83f906750839f20f842effffff"),
    (MASK_POP_JOIN, "4883c4085b415e415f5dc3"),
)
MASK_POP = (
    (MASK_POP_ROOT + 0xB4,
     "488b93a09b00000fb7b3569f00006639b21e2201000f85cf00000083ba18220100000f85f6000000"
     "be62030000c783fc01000000000000480fa3ce7249c783f80100000100000031c9be14000000488d3d479f2d07"
     "80bb1002000000440fb782282201000f44f103b30c0200004839b8a00200000fb78c73029f0000664139c8"
     "0f856c010000c783f801000001000000", MASK_POP_JOIN, "ba01000000"),  # mode 1, ref 0
    (MASK_POP_ROOT + 0x216,
     "488b93a09b00000fb7bb609f00006639ba1e2201000f858800000039b2182201000f85b2000000"
     "89b3fc010000be62030000480fa3ce7249c783f80100000600000031c9be14000000488d3dea9d2d07"
     "80bb1002000000440fb782282201000f44f103b30c0200004839b8a00200000fb78c73029f0000664139c8"
     "0f85d9000000c783f801000006000000e99efeffff", MASK_POP_JOIN, "89f248c1e2204883ca06"),  # mode 6, ref ESI
)


def build_mask_inline(base, iat, va, window, rejoin, op, pack):
    t = _StockVcallThunk(base, va + SHIFT, window[:14], {"begin": iat})
    t.emit("4883bba09b000000")              # [rbx+9BA0] live: stock
    t.rel("0f85", "stock")
    t.emit(pack)                            # Pack RDX before replacing RSI with HAL
    t.emit(_move("rsi", "rbx"))
    t.emit(b"\xb9" + struct.pack("<I", op))
    t.image()
    t.call("begin")
    t.restore()                             # EAX still feeds the +208 cache store
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    t.replay()
    return t


def build_mask_end(base, iat, row):
    va, window, rejoin, op = row
    pack = "48c1e2204883ca06" if op == 4 else "89c2"  # (ref << 32) | 6, or EAX
    return build_mask_inline(base, iat, va, window, rejoin, op, pack)


def build_mask_mode(base, iat):
    # 08CF7C50 is a SysV leaf. _SAVE aligns the call and preserves its red zone.
    va, original = MASK_MODE
    t = _StockVcallThunk(base, va + SHIFT, original, {"begin": iat})
    t.emit("4883bfa09b000000")             # cmp qword [rdi+9BA0],0
    t.rel("0f85", "stock")
    t.emit("89f048c1e2204809c2")           # RDX = (EDX << 32) | zero_extend(ESI)
    t.emit(_move("rsi", "rdi"))            # HAL
    t.emit("b903000000")                   # op 3
    t.image()
    t.call("begin")
    t.restore()
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    return t


def build_child_begin(base, op, iat):
    va, original, rejoin, caller = CHILD_BEGIN_SITES[op]
    t = _Thunk(base, va + SHIFT, original, {"begin": iat})
    t.emit("4883bba09b000000")              # live command context: stock
    t.rel("0f85", "stock")
    # r78: [HAL+258] is the CPU MatrixState of an initialised HAL (InitHAL), not a
    # second console context; the begin windows read only +9BA0.
    t.rel("488d05", caller + SHIFT)
    t.emit("48394508")                      # exact frame of this begin
    t.rel("0f85", "reject")
    # (image, HAL, frame RBP, op)
    t.emit(_move("rsi", "rbx") + _move("rdx", "rbp"))
    t.emit(b"\xb9" + struct.pack("<I", op))
    t.image()
    t.call("begin")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    if op == 1:
        t.emit("b001")                      # 0050E4C6: begin result true
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    t.replay()
    return t


# r320 (refusal audit G1, R63-R67): the 005128DD -> 01A1FFA0 call of the batch
# flush 005126D0 is no longer patched. All four flush callers (0050E67A,
# 00511EE3 EndDisplay, 00513490, 00513832) run the stock flush into 01A1FFA0,
# whose native cuts (attach_ps5_sf_hal_draw: bind primitive 01A22D20 op 15,
# submit op 5 at 01A21269, guards B/C) serve each draw. The former caller
# return-word / HAL vslot +118 / ring-count admission and the end-flush
# native draw export are gone; VIEWPORT_DRAW stays an original-byte check.


def _log_frontier(t, va):
    """r78: every ring frontier refusal logs its ELF site before the UD2."""
    for index, (offset, target) in enumerate(t.fixups):
        if target == "reject":
            t.fixups[index] = (offset, "frontier_log")
    t.at("frontier_log")
    # (image, op 2, ELF site): skylinevice_sf_hal_init logs and returns 2.
    t.emit(b"\xba" + struct.pack("<I", va) + b"\xbe\x02\x00\x00\x00")
    t.image()
    t.call("frontier_log")
    t.rel("e9", "reject")


def _ring_scope(t):
    """r78: a live console context [HAL+9BA0] and any caller other than the two
    ordered ring callers replay stock; the admitted callers fall through to
    the frontier checks below."""
    t.emit("4883bba09b000000")
    t.rel("0f85", "stock")
    for ret in RING_CALLER_RETURNS:
        t.rel("488d05", ret + SHIFT)
        t.emit("48394508")
        t.rel("0f84", f"caller_{ret:x}")
    t.rel("e9", "stock")
    for ret in RING_CALLER_RETURNS:
        t.at(f"caller_{ret:x}")
    # fall through: admitted caller


def build_ring_vcall(base, row, *, log_iat=None):
    """r78: admit an indirect ring call only for the mapped item methods."""
    va, original, targets = row
    t = _StockVcallThunk(base, va + SHIFT, original, {} if log_iat is None else {"frontier_log": log_iat})
    _ring_scope(t)
    # The thunk prologue clobbered RAX: read the guest's from the GPR spill.
    _vcall_tail(t, va, targets)
    return t


def build_frontier(base, row, *, ring=False, log_iat=None):
    va, original, a, b = row
    t = _Thunk(base, va + SHIFT, original, {} if log_iat is None else {"frontier_log": log_iat})
    if ring:
        callee, optional_slot = a, b
        _ring_scope(t)
        if optional_slot is not None:
            _unlock_bridge(t, va, optional_slot)     # r101: +FD8 / +FE0 cache unlock
        else:
            t.rel("e9", "reject")
    else:
        reg, callee = a, b
        if reg == "tls":
            # Same translated title TLS as the D213 compositor bridge.
            t.emit("65488b042558000000")
            t.rel("8b0d", ANYPS5_TLS_INDEX_RVA)
            t.emit("488b04c84883b81813000000")  # TLS + 0x1340 - 0x28
        else:
            t.emit({"rdi": "4885ff", "rbx": "4885db", "rax": "4885c0"}[reg])
        t.rel("0f84", "reject")
    t.at("stock")
    t.restore()
    if callee is None:
        t.replay()
    else:
        _exact_call(t, callee)
    if ring and log_iat is not None:
        _log_frontier(t, va)
    return t


def install_ui_context(scene_code, scene_code_rva, export_iat_rva, app_retarget, *,
                       live_ring=False, read_bytes=None, frontier_log=None):
    """``frontier_log``: export name whose op 2 logs a ring frontier before its UD2 (r78)."""
    """Install context and checked edges, with optional guarded CPU ring traversal."""
    if live_ring:
        anchors = ((sym("UiContextAnchorsAnchor130"), "415541545350"),  # first intact instructions after public entry cut
                   (sym("ClearOrderedRingPairPayload"), "48c78424c800000000000000"),  # caller zeros pair payload
                   (sym("UiContextAnchorsAnchor132"), "483948200f8590030000"),
                   (sym("UiContextAnchorsAnchor133"), "488d0d818bdc094839c8"),
                   (sym("UiBatchesCallsAnchor30"), "e810150000"))
        if read_bytes is None:
            raise ValueError("live ordered ring requires original byte checks")
        for va, hex_bytes in anchors + ORDERED_DRAW_EMPTY_ANCHORS + tuple((va, sig) for va, sig, _, _ in (*RING_FRONTIERS, VIEWPORT_DRAW)) + tuple((va, sig) for va, sig, _ in RING_VCALLS) + tuple((va, sig) for va, sig, _, _ in (*FLUSH_FRONTIERS, *EMIT_SIDE_FRONTIERS)):
            value = bytes.fromhex(hex_bytes)
            if read_bytes(va + SHIFT, len(value)) != value:
                raise ValueError(f"unexpected ordered ring bytes at ELF {va:08X}")
        for va, hex_bytes in CHILD_VIEWPORT_ANCHORS + tuple((va, sig) for va, sig, _ in CHILD_VIEWPORT_SITES):
            value = bytes.fromhex(hex_bytes)
            if read_bytes(va + SHIFT, len(value)) != value:
                raise ValueError(f"unexpected Scaleform child viewport bytes at ELF {va:08X}")
        for va, hex_bytes in (CHILD_BEGIN_ANCHORS + END_ANCHORS + MASK_POP_ANCHORS + (END_JOIN[:2], MASK_MODE)
                              + tuple((va, sig) for va, sig, _, _ in CHILD_BEGIN_SITES + MASK_END + MASK_POP)):
            value = bytes.fromhex(hex_bytes)
            if read_bytes(va + SHIFT, len(value)) != value:
                raise ValueError(f"unexpected Scaleform child begin bytes at ELF {va:08X}")
    for row in CALLS:
        t = build_gate(scene_code_rva + len(scene_code), row, export_iat_rva(GATE), live_ring=live_ring)
        scene_code.extend(t.finish())
        app_retarget(t.site, row[1], t.base, b"\xe9")
    t = build_end(scene_code_rva + len(scene_code), export_iat_rva(END))
    scene_code.extend(t.finish())
    app_retarget(t.site, RETURN[1], t.base, b"\xe9")
    t = build_surface_frontier(scene_code_rva + len(scene_code), export_iat_rva(RESTORE_DRAW))
    scene_code.extend(t.finish())
    app_retarget(t.site, SURFACE_DRAW[1], t.base, b"\xe9")
    for build, iat_name, site in (
            (build_temp_acquire, ACQUIRE, TEMP_ACQUIRE),
            (build_temp_begin, TEMP_BEGIN, TEMP_BEGIN_SITE),
            (build_restore_pop, RESTORE_POP, RESTORE_POP_SITE),
            (build_restore_position, RESTORE_POSITION, RESTORE_POSITION_SITE)):
        t = build(scene_code_rva + len(scene_code), export_iat_rva(iat_name))
        scene_code.extend(t.finish())
        app_retarget(t.site, site[1], t.base, b"\xe9")
    for is_ring, rows in ((False, LEGACY_FRONTIERS), (True, RING_FRONTIERS if live_ring else ())):
        for row in rows:
            if not is_ring and row[0] in COMPOSITE_OWNED:
                continue  # package 12b lowers this site (attach_ps5_ui_composite.SITES)
            t = build_frontier(scene_code_rva + len(scene_code), row, ring=is_ring,
                               log_iat=export_iat_rva(frontier_log) if is_ring and frontier_log else None)
            scene_code.extend(t.finish())
            app_retarget(t.site, row[1], t.base, b"\xe9")
    if live_ring:
        for row in RING_VCALLS:
            t = build_ring_vcall(scene_code_rva + len(scene_code), row,
                                 log_iat=export_iat_rva(frontier_log) if frontier_log else None)
            scene_code.extend(t.finish())
            app_retarget(t.site, row[1], t.base, b"\xe9")
        for rows, hal_reg in ((FLUSH_FRONTIERS, "rbx"), (EMIT_SIDE_FRONTIERS, "r14")):
            for row in rows:
                t = build_null_frontier(scene_code_rva + len(scene_code), row, hal_reg=hal_reg,
                                        log_iat=export_iat_rva(frontier_log) if frontier_log else None)
                scene_code.extend(t.finish())
                app_retarget(t.site, row[1], t.base, b"\xe9")
        iat = export_iat_rva(CHILD_VIEWPORT)
        for op, (_, raw, _) in enumerate(CHILD_VIEWPORT_SITES):
            t = build_child_viewport(scene_code_rva + len(scene_code), op, iat)
            scene_code.extend(t.finish())
            app_retarget(t.site, raw, t.base, b"\xe9")
        t = build_child_viewport_tail(scene_code_rva + len(scene_code), iat)
        scene_code.extend(t.finish())
        app_retarget(t.site, CHILD_VIEWPORT_TAIL[1], t.base, b"\xe9")
        iat = export_iat_rva(CHILD_BEGIN)
        for op, (_, raw, _, _) in enumerate(CHILD_BEGIN_SITES):
            t = build_child_begin(scene_code_rva + len(scene_code), op, iat)
            scene_code.extend(t.finish())
            app_retarget(t.site, raw, t.base, b"\xe9")
        t = build_mask_mode(scene_code_rva + len(scene_code), iat)
        scene_code.extend(t.finish())
        app_retarget(t.site, MASK_MODE[1], t.base, b"\xe9")
        for va, window, rejoin, pack in MASK_POP:
            t = build_mask_inline(scene_code_rva + len(scene_code), iat, va, window, rejoin, 3, pack)
            scene_code.extend(t.finish())
            app_retarget(t.site, window[:14], t.base, b"\xe9")
        for row in MASK_END:
            t = build_mask_end(scene_code_rva + len(scene_code), iat, row)
            scene_code.extend(t.finish())
            app_retarget(t.site, row[1][:14], t.base, b"\xe9")
        t = build_end_join(scene_code_rva + len(scene_code), iat)
        scene_code.extend(t.finish())
        app_retarget(t.site, END_JOIN[1], t.base, b"\xe9")
    # package 12b: null thread render state, HDR composite stop, fade fallback
    install_ui_composite(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    # 051D8DF5 state cut and 081A8A40 entry; 081A8A40 replaces the former ArenaSite110 guard.
    install_bink_ui_frame(scene_code, scene_code_rva, export_iat_rva, app_retarget)
