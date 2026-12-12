"""Solid surface fill 00514EC5 -> 08D05150 under the null legacy context (ELF VAs).

startup_sf_surface_fill.rs. 08D05150 is the fill that `00514670` issues for a
child record whose colour dword (`[r14+10]`) is at least 0x01000000 and whose
`[r14+3D]` bit 1 is clear (`00514B69 -> 00514E98`). It reads the legacy context
in three places and every one of them faults with `[HAL+258] == 0`:

* `08D05372` reads the composed clip rows `[[HAL+258]+1E0/1F0]`. The cut hands
  the stock instructions a native 32-byte scratch (`RCX = scratch - 0x1E0`), so
  the engine's own FMA sequence still produces the rows and the colour on its
  frame (`[RBP-0x60]`, `[RBP-0x40]`).
* `08D0543B` is `ApplyRetailUiMaterialSelection`; its first context read is
  already cut by `attach_ps5_sf_material.py` (the Rust owner admits this
  caller's return `08D05440`, nothing to patch here).
* `08D054C8..08D0551D` is `09210C0` (transient constant publication and the
  SH register call), the source bind at `[HAL+9DC8]` and the console draw
  `SubmitRetailScaleformNonIndexedBatch`. The cut replaces that whole window:
  the bridge replays the CPU stores of `009210C0`, records the typed solid draw
  and rejoins the CPU tail at `08D0551D`.

A live context replays stock at both windows. Any other null-context state is
the focused UD2 (stock would fault).
"""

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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.prim.attach_ps5_txd_views import _move

SHIFT = 0x10000
SF_SURFACE_FILL = b"skylinevice_ordered_sf_surface_fill"
EXPORTS = (SF_SURFACE_FILL,)
OP_CLIP = 0
OP_DRAW = 1
OP_RECT = 2
# (ELF VA, original, rejoin, op). Both sites are in the 08D05150 frame (RBP).
CLIP_SITE = (sym("SfSurfaceFillClipSiteAnchor1"), "488b8b58020000", sym("SfSurfaceFillClipSiteSite2"), OP_CLIP)    # mov rcx,[rbx+258]
DRAW_SITE = (sym("SfSurfaceFillDrawSiteAnchor3"), "e8f3bbc1f7", sym("SfSurfaceFillAnchorsAnchor14"), OP_DRAW)        # call 009210C0 .. Submit
RECT_SITE = (sym("SfRectPublishCall"), "e8ee1df0fe", sym("SfRectCpuResume"), OP_RECT)
SITES = (CLIP_SITE, DRAW_SITE, RECT_SITE)
ANCHORS = (
    (sym("SfRectSaveRows"), "488975a0"),
    (sym("SfRectMaterialCall"), "e836470000"),
    (sym("SfRectMaterialReturn"), "80bba812000000"),
    (sym("SfRectSourceBind"), "488b034889df42ff94f838030000"),
    (sym("SfRectSubmit"), "4501f64889df438d3476e801010000"),
    (sym("SfRectCpuResume"), "4c8b6598b8180000004589e64529ee"),
    (sym("SfSurfaceFillAnchorsAnchor5"), "554889e54157415641554154534883ec58"),   # prologue (frame layout: saved RBX at -0x28)
    (sym("SfSurfaceFillAnchorsAnchor6"), "488b07ff9018010000"),                   # vcall +118 (FrameCleanupVtableA_Slot118)
    (sym("SfSurfaceFillAnchorsAnchor7"), "83bb0802000000"),                       # [HAL+208] == 0 gate: no legacy context deref
    (sym("SfSurfaceFillAnchorsAnchor8"), "4885c00f8491000000"),                   # null ctx skips the colour-id store
    (sym("SfSurfaceFillAnchorsAnchor9"), "e870e4d1f8"),                           # ApplyRetailUiMaterialSelection; return 08D05440
    (sym("SfSurfaceFillAnchorsAnchor10"), "80bba812000000"),
    (sym("SfSurfaceFillAnchorsAnchor11"), "4c89f7"),                               # mov rdi,r14 (interface) before the cut
    (sym("SfSurfaceFillAnchorsAnchor12"), "488b83c89d0000"),                       # source object [HAL+9DC8]: first skipped insn
    (sym("SfSurfaceFillAnchorsAnchor13"), "e8d39ed1f8"),                           # SubmitRetailScaleformNonIndexedBatch
    (sym("SfSurfaceFillAnchorsAnchor14"), "488b034889df"),                         # CPU tail: vcall +D0, pool rotation, mode restore
    (sym("SfSurfaceFillAnchorsAnchor15"), "e886027f08"),                           # sole caller of 08D05150 on this path
    (sym("SfSurfaceFillAnchorsAnchor16"), "41f6463d020f85d3fcffff"),               # [r14+3D] & 2 skips the fill
)


def _exact_call(t, callee):
    t.rel("e8", callee + SHIFT)
    t.resume()


def build_clip(base, iat):
    """08D05372: native clip rows scratch for the `[HAL+258]+1E0/1F0` reads."""
    va, original, rejoin, op = CLIP_SITE
    t = _Thunk(base, va + SHIFT, original, {"fill": iat})
    # r78: only a live console context [rbx+9BA0] keeps the stock-only path.
    # With an initialised HAL [rbx+258] is its CPU MatrixState; the bridge then
    # verifies its +1E0/+1F0 rows against the native composition and returns
    # the MatrixState itself (RAX = MatrixState), so the stock reads proceed.
    t.emit("4883bba09b000000")
    t.rel("0f85", "stock")
    # (image, HAL=RBX, 08D05150 frame RBP, op)
    t.emit(_move("rsi", "rbx") + _move("rdx", "rbp"))
    t.emit(b"\xb9" + struct.pack("<I", op))
    t.image()
    t.call("fill")
    t.emit("4885c0")                            # RAX = scratch - 0x1E0, 0 = refused
    t.rel("0f84", "reject")
    # Saved RCX := RAX (the stock instruction loaded RCX).
    t.emit("4c8b9c2400020000" + "49894338")
    t.restore()
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    t.emit(original)
    t.resume()
    return t


def build_draw(base, iat):
    """08D054C8: replace `call 009210C0` .. `Submit` with the native typed draw."""
    va, original, rejoin, op = DRAW_SITE
    t = _Thunk(base, va + SHIFT, original, {"fill": iat})
    t.emit("4883bba09b000000")                  # r78: console context [rbx+9BA0]
    t.rel("0f85", "stock")
    t.emit(_move("rsi", "rbx") + _move("rdx", "rbp"))
    t.emit(b"\xb9" + struct.pack("<I", op))
    t.image()
    t.call("fill")
    t.emit("4883f801")                          # cmp rax,1
    t.rel("0f85", "reject")
    t.restore()
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    _exact_call(t, sym("SfSurfaceFillBuildDrawSite17"))
    return t


def build_rect(base, iat):
    """01A1F0B0 rectangle batches keep the CPU row and material preparation."""
    va, original, rejoin, op = RECT_SITE
    t = _Thunk(base, va + SHIFT, original, {"fill": iat})
    t.emit("4883bba09b000000")  # cmp qword [rbx+9BA0],0
    t.rel("0f85", "stock")
    t.emit(_move("rsi", "rbx") + _move("rdx", "rbp"))
    t.emit(b"\xb9" + struct.pack("<I", op))
    t.emit(_move("r8", "r13"))
    t.emit("4589f1")            # mov r9d,r14d (zero-extend rectangle count)
    t.image()
    t.call("fill")
    t.emit("4883f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    # Transfer to 009210C0 with the original 01A1F2D2 return word and registers.
    t.emit("50")
    t.rel("488d05", sym("SfRectSourceBind") + SHIFT)
    t.emit("48870424")
    t.rel("e9", sym("SfSurfaceFillBuildDrawSite17") + SHIFT)
    return t


def install_sf_surface_fill(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw in ANCHORS + tuple(site[:2] for site in SITES):
        value = bytes.fromhex(raw)
        if read_instructions(va + SHIFT, len(value)) != value:
            raise ValueError(f"unexpected Scaleform surface fill bytes at ELF {va:08X}")
    iat = export_iat_rva(SF_SURFACE_FILL)
    for build, (_, raw, _, _) in ((build_clip, CLIP_SITE), (build_draw, DRAW_SITE), (build_rect, RECT_SITE)):
        t = build(scene_code_rva + len(scene_code), iat)
        scene_code.extend(t.finish())
        app_retarget(t.site, raw, t.base, b"\xe9")
