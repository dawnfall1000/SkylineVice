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
EXPORTS = (BEGIN, GATE, END) + RESTORE_EXPORTS
# === package 12b: composite/fallback null-context owner (attach_ps5_ui_composite.py) ===
from installers.ui.attach_ps5_ui_composite import (  # noqa: E402
    EXPORTS as COMPOSITE_EXPORTS, OWNED as COMPOSITE_OWNED, install_ui_composite)
EXPORTS = EXPORTS + COMPOSITE_EXPORTS
# === end package 12b ===

CALLER_RETURN = 0x018E4B82
RING = 0
TARGET = 1
RESTORE = 2
# The target's qualified full-color no-list arm rejoins at the stock mask
# sentinel store (005135B7), beyond legacy +9BA0 loads. Surface restore is
# distinct: its +258/+2A0 input and surface draw are still guarded.
TARGET_REJOIN = 0x005135B7
RING_PROLOGUE = "554889e541574156"
CALLS = (
    (0x00512F1B, "e8300e0000", 0x00513D50, 0x258, RING),
    (0x00513576, "e825e9ffff", 0x00511EA0, 0x9BA0, TARGET),
    (0x0051373D, "e8bed5ffff", 0x00510D00, 0x258, RESTORE),
)
RETURN = (0x00513683, "488d65d85b")  # normal post-cookie epilogue, before RBP is popped
SURFACE_DRAW = (0x005137F7, "41ff9130020000")
SURFACE_DRAW_RESUME = 0x005137FE
# Retail temporary-target producer and setup (static; see startup_ui_restore.rs).
# 00514E2F: the stock 02F66F80 call (returns the retained surface holder in RAX).
TEMP_ACQUIRE = (0x00514E2F, "e84c21a502", 0x02F66F80)
# 0050CB8E: ctx reset 034668A0 of the flag-8 arm of 0050C0F0, null renderer+0x258.
TEMP_BEGIN_SITE = (0x0050CB8E, "488bbb58020000e8069df502")
TEMP_BEGIN_RETURN = 0x00514E8F      # the only caller admitted: 00514E8A -> 0050C0F0
TEMP_BEGIN_REJOIN = 0x0050CAAB      # after the CPU-only store 0050CC26
# 00510DE9: ctx restore block of 00510D00, rejoining at the CPU part (0051122D).
RESTORE_POP_SITE = (0x00510DE9, "4c8bbb58020000")
RESTORE_POP_REJOIN = 0x0051122D
# 00513778: the legacy ctx +0x2A0 block read of the restore (rdx = stack copy).
RESTORE_POSITION_SITE = (0x00513778, "c5fc1081a0020000")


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
    t.emit("4883bb5802000000")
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
    # 0050CBC1..: r9d/r8/r10 reload, then the CPU store of 0050CC26.
    t.emit("448b8d3cffffff")
    t.emit("4c8b8528ffffff")
    t.emit(_move("r10", "r13"))
    t.emit("808b8c11000001")
    t.rel("e9", TEMP_BEGIN_REJOIN + SHIFT)
    t.at("stock")
    t.restore()
    t.replay(8, 12)  # mov rdi,[rbx+258] then the relative call 034668A0
    return t


def build_restore_pop(base, pop_iat):
    """00510DE9: with a null ctx skip the ctx restore block, keep the CPU pop."""
    va, original = RESTORE_POP_SITE
    t = _Thunk(base, va + SHIFT, original, {"pop": pop_iat})
    t.emit("4883bb5802000000")
    t.rel("0f85", "stock")
    t.emit(_move("rsi", "rbx"))
    t.image()
    t.call("pop")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.rel("e9", RESTORE_POP_REJOIN + SHIFT)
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
    t.rel("488d05", CALLER_RETURN + SHIFT)
    t.emit("48394508")  # cmp [rbp+8],rax
    t.rel("0f85", miss)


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
    (0x018E5027, "e8f40091ff", "rdi", 0x011F5120),  # active inter-range B8
    (0x018E47B4, "80bf2c22010001", "rdi", None),    # 018E4600(0) pre-range
    (0x018E4816, "80b82c22010001", "rax", None),    # 018E4600(0) restore
    (0x018E484E, "e86da86701", "tls", 0x02F5F0C0),
    (0x05251F93, "80b82c22010001", "rax", None),    # fallback weak branch
    (0x052520A1, "8a832c220100", "rbx", None),      # fallback direct branch
    (0x05252171, "e8ca9bf9fb", "rdi", 0x011EBD40),
    (0x0525227D, "e8be9af9fb", "rdi", 0x011EBD40),
)

# Keep the ordinary CPU queue and preparation; stop at the first unserved
# draw or alternative dispatch. For short indirect calls check/replay the preceding
# setup bytes, preserving the exact original *call* and its return address.
RING_FRONTIERS = (
    (0x00513E97, "498b3f488b55d0", None, None),  # retry prepare vcall
    (0x00513FC3, "e8d8bf5001", 0x01A1FFA0, None),  # nonempty draw, not safe to enter material publication
    (0x00513F5E, "e8cd040000", 0x00514430, None),  # 64-byte state stack, NOT temporary-target creation
    (0x00514010, "e8db010000", 0x005141F0, None),  # transform record
    (0x00514075, "488b55d04889f7", None, None),  # arbitrary draw vcall
    (0x0051409E, "e8ed3a9c08", 0x08ED7B90, None),  # full/grow drains
    (0x005140D0, "488b55d083e101", None, None),  # arbitrary prepare vcall
    (0x00514121, "488bbbd80f0000", None, 0xFD8),  # nonnull auxiliary callback
    (0x00514141, "488bbbe00f0000", None, 0xFE0),
    (0x0051415C, "498b4c240889c0", None, None),  # follow-up draw vcall
)


# This incoming edge also reaches the stock no-work epilogue. Verify the
# identity/flags/count tests before admitting only that route without +258.
ORDERED_DRAW = 0x00513FC3
ORDERED_DRAW_EMPTY_ANCHORS = (
    (0x00513FA8, "488bbbd00f0000"),                  # RDI=[ring+FD0] (HAL)
    (0x00513FBF, "4883c6f0"),                        # adjusted draw packet
    (0x01A1FFC8, "488d0d11e7ffff"),                  # HAL slot +118 identity
    (0x01A1FFDD, "488b07488b80180100004839c80f85f8220000"),
    (0x01A1FFF0, "418b44245ca8080f8483140000"),      # bit 3 clear -> 01A21480
    (0x01A1FFFD, "837e40000f8479140000"),            # zero draw count -> 01A21480
    (0x01A21480, "488b05218b9c08488b00483b45d00f85b1090000"),  # only cookie + return
)


def build_frontier(base, row, *, ring=False):
    va, original, a, b = row
    t = _Thunk(base, va + SHIFT, original, {})
    if ring:
        callee, optional_slot = a, b
        t.rel("488d05", 0x00512F20 + SHIFT)
        t.emit("48394508")
        t.rel("0f85", "stock")
        t.emit("4883bb5802000000")
        t.rel("0f85", "stock")
        if va == ORDERED_DRAW:
            # Native ring "+258 == 0" is a missing context, not a count.
            # Admit only the original no-work arm; keep live draws guarded.
            t.emit("4839df")                         # cmp rdi,rbx
            t.rel("0f85", "reject")
            t.emit("488b074885c0")                   # load HAL vptr
            t.rel("0f84", "reject")
            t.rel("488d0d", 0x01A1E6E0 + SHIFT)
            t.emit("48398818010000")                 # cmp [rax+118h],rcx
            t.rel("0f85", "reject")
            t.emit("f6475c08")                       # test [rdi+5Ch],8
            t.rel("0f84", "stock")
            t.emit("837e4000")                       # cmp dword [rsi+40h],0
            t.rel("0f84", "stock")
        if optional_slot is not None:
            t.emit(b"\x48\x83\xbb" + struct.pack("<I", optional_slot) + b"\x00")
            t.rel("0f84", "stock")
        t.rel("e9", "reject")
    else:
        reg, callee = a, b
        if reg == "tls":
            # Same translated title TLS as the D213 compositor bridge.
            t.emit("65488b042558000000")
            t.rel("8b0d", 0x0F621028)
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
    return t


def install_ui_context(scene_code, scene_code_rva, export_iat_rva, app_retarget, *,
                       live_ring=False, read_bytes=None):
    """Install context and checked edges, with optional guarded CPU ring traversal."""
    if live_ring:
        anchors = ((0x00513D58, "415541545350"),  # first intact instructions after public entry cut
                   (0x00512F0F, "48c78424c800000000000000"),  # caller zeros pair payload
                   (0x00513D6E, "483948200f8590030000"),
                   (0x00514108, "488d0d818bdc094839c8"),
                   (0x00513E8B, "e810150000"))
        if read_bytes is None:
            raise ValueError("live ordered ring requires original byte checks")
        for va, hex_bytes in anchors + ORDERED_DRAW_EMPTY_ANCHORS + tuple((va, sig) for va, sig, _, _ in RING_FRONTIERS):
            value = bytes.fromhex(hex_bytes)
            if read_bytes(va + SHIFT, len(value)) != value:
                raise ValueError(f"unexpected ordered ring bytes at ELF {va:08X}")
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
            t = build_frontier(scene_code_rva + len(scene_code), row, ring=is_ring)
            scene_code.extend(t.finish())
            app_retarget(t.site, row[1], t.base, b"\xe9")
    # package 12b: null thread render state, HDR composite stop, fade fallback
    install_ui_composite(scene_code, scene_code_rva, export_iat_rva, app_retarget)
