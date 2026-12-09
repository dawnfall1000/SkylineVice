"""Typed Scaleform taps in the ordinary prepared-batch route (ELF VAs)."""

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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _SAVE

EXPORTS = (b"skylinevice_sf_publish",)
# r124: guard B / C null-context path reports the plane stock would publish.
PLANE_EXPORT = b"skylinevice_sf_texture_plane"
# op IDs 7/8 belong to the cache owner. None = replay an instruction window.
SITES = (
    (sym("BindRetailUiMaterialFromOrdinarySelector"), "e870340000", sym("ApplyRetailUiMaterialSelection")),  # material selector (ESI)
    (sym("SfPublishSitesAnchor3"), "e877d4ffff", sym("SfPublishSitesSite16")),  # normalized solid colour (RCX)
    (sym("StageRetailScaleformClipRows2D"), "488b0f488b5118", None),    # 2D clip rows in the parent scratch
    (sym("SfPublishSitesAnchor6"), "488b0f488b5118", None),    # generated UV rows in the same scratch
    (sym("PrepareRetailUiTextureBinding"), "e829280000", sym("SfPublishSitesSite8")),  # texture wrapper (RDI)
    # r78: ops 5 (01A21276, publish just for this draw) and 6 (01A2127B, clear the
    # unconsumed receipt) moved to the single submit owner attach_ps5_sf_hal_draw
    # (PUBLISH_TAPS), which also owns the null-context native draw at 01A21269.
    (sym("CaptureScaleformCompletedTextureBind_inline"), "410fb6cf498b4628", None),  # completed B slot (op 9)
    (sym("SfPublishSitesAnchor13"), "c5f96ec3498d948ea8e60100", None),  # both scalar-copy tails (op 10)
    (sym("SfPublishSitesAnchor14"), "c4e3310ca0e001000008", None), # selected CPU clip and four live XMM inputs
    (sym("SfPublishSitesAnchor15"), "e8ffd4ffff", sym("SfPublishSitesSite16")), # projective constant id 0x16, 16 floats
    # r249: the second 01A22D20 call of 01A1FFA0 (block 01A21896..01A21961, run for
    # technique 6 after the fill bind 01A204F2): RDI = [HAL+9B98] (the secondary
    # texture), ESI = first slot movsx [[[HAL+2570]+10]+0E6]. Op 13 records the bind,
    # op 14 (01A2191E) its completion; both only for the null-context route.
    (sym("BindRetailScaleformSecondaryTexturePlanes"), "e802140000", sym("SfPublishSitesSite8")),  # secondary wrapper (RDI)
    (sym("CaptureScaleformCompletedSecondaryTextureBind_inline"), "410fb6cd498b4628", None),  # completed secondary (op 14)
)
OP_IDS = (0, 1, 2, 3, 4, 9, 10, 11, 12, 13, 14)
WINDOWS = tuple((va, raw) for va, raw, _ in SITES)
ANCHORS = (
    (sym("DrawPreparedViewportRingBatchCall"), "e8bed65001"),           # viewport parent / return 005128E2
    (sym("DispatchRetailUiPreparedPrimitiveDraw"), "e8d8bf5001"),           # ordered parent / return 00513FC8
    (sym("PublishRetailUiSampledPlaneToContext"), "4f8964fd40"),           # B slot publication
    (sym("ClearScaleformAuthoredTextureSlotWords_inline"), "49c7809800000000000000"), # consume the four authored words
    (sym("SfPublishAnchorsAnchor21"), "8b8488e801000041898424509b000041c78424609b000002000000"),
    (sym("SfPublishAnchorsAnchor22"), "8b8488e801000041898424509b000041c78424609b000002000000"),
    (sym("SfPublishAnchorsAnchor23"), "418994b6a8e601004939c375df"),
    (sym("SfPublishAnchorsAnchor24"), "4d85db0f844eefffff"),   # zero count skips the stores: tap must reject
    (sym("SfPublishAnchorsAnchor25"), "418994b6a8e601004939c375dfe926efffff"),
    (sym("SfPublishAnchorsAnchor26"), "488995c8feffff"),         # saved CPU matrix-context identity
    (sym("SfPublishAnchorsAnchor27"), "f6c1100f85f4180000"),     # original HMatrix branch
    (sym("SfPublishAnchorsAnchor28"), "c5f81083b0000000c5f8108bc0000000"),  # XMM0/1 instance rows
    (sym("SfPublishAnchorsAnchor29"), "c5f810540810c5f8105c0820"),          # XMM2/3 HMatrix rows
    (sym("SfPublishAnchorsAnchor30"), "c5f81145a0"),             # both affine rows now in scratch
    (sym("SfPublishAnchorsAnchor31"), "e87d224d07"),             # leave dirty/projection callback stock
    (sym("SfPublishAnchorsAnchor32"), "e87c194d07"),             # three-row projective scratch producer
    (sym("MenuWitnessSfAlternateTransform"), "e8da194d07"),             # four-row result before projective publish
    (sym("SfPublishAnchorsAnchor34"), "ba160000004c89e141b810000000"),       # id 0x16, RCX, length 16
    (sym("SfPublishAnchorsAnchor35"), "c5781398e0010000"),       # viewport clip write, not the root bounds
    (sym("SfPublishAnchorsAnchor36"), "c4c17a1187e0010000"),     # restore can replace the clip before draw
)

# r122: the three legacy-context blocks of PrepareRetailUiTextureBinding 01A22D20.
# Each opens with the 9-byte `mov rax, fs:[0]` (ELF 64 48 8B 04 25 00 00 00 00).
# In the baseline PE that read is the converter's `jmp shim; nop*4` (the shim
# leaves RAX = TLS + 0x1340 = guest fs:[0]), and the stage audit requires every
# retarget window to hold ELF stock bytes, so the guard is cut on the stock
# instruction(s) right after the read, where RAX already is fs:[0]:
#   null legacy context [fs:0 - 0x28] -> the block's stock exit;
#   otherwise replay the cut bytes and continue stock. Only the flags change.
#   A 01A22E67..01A22E90: [ctx+12124]=1, 0023F890 access bookkeeping. Cut 01A22E70
#     (movabs rcx, 10 bytes) -> exit 01A22E95 (r8 reloaded at 01A22EA4; rbx, r12,
#     r14 untouched by the block).
#   B 01A22EAD..01A22EF2: publish r12 into [ctx+40+slot*8], 0092E0D0. Cut 01A22EB6
#     (mov r15d,ebx / shr r15d,2) -> exit 01A22EFD (r8 reloaded at 01A22EA4 before the
#     block; r13/r15 set by the block are dead after it: reset before any use, popped
#     by the epilogue).
#   C 01A22F2F..01A22F57: clear [ctx+40+slot*8], joins B's tail 01A22ED0. Cut 01A22F38
#     (same 7 bytes) -> exit 01A22EFD (r8 is the wrapper from 01A22E2D, or reloaded
#     at 01A22F26 / 01A22F9E / 01A22FC1).
# r124: on the null-context path guards B and C first report the plane to
# skylinevice_sf_texture_plane(image, kind, wrapper [rbp-0x30], R12 record,
# RBX slot word, R14 plane index): kind 1 = B (publish), 2 = C (clear).
GUARD_PLANE_KIND = {1: 1, 2: 2}   # CONTEXT_GUARDS index -> event kind (A reports nothing)
# (block-opening read, cut, cut bytes, exit)
CONTEXT_GUARDS = (
    (sym("ScaleformTextureBindRecordAccess_ctx"), sym("ScaleformTextureBindRecordAccessCut"),
     "48b9ffffffffffff0000", sym("ScaleformTextureBindRecordAccessExit")),
    (sym("ScaleformTextureBindPublishPlane_ctx"), sym("ScaleformTextureBindPublishPlaneCut"),
     "4189df41c1ef02", sym("ScaleformTextureBindPlaneExit")),
    (sym("ScaleformTextureBindClearPlane_ctx"), sym("ScaleformTextureBindClearPlaneCut"),
     "4189df41c1ef02", sym("ScaleformTextureBindPlaneExit")),
)
TLS_READ = "64488b042500000000"


def guard_windows(read_instructions, read_va, cut, raw):
    """The opening TLS read (ELF bytes or the baseline `jmp shim; nop*4`) and the stock cut."""
    window = read_instructions(_pe(read_va), 9)
    if window != bytes.fromhex(TLS_READ) and not (window[0] == 0xE9 and window[5:] == b"\x90" * 4):
        raise ValueError(f"Unexpected Scaleform texture-bind TLS read at ELF {read_va:#010x}: {window.hex()}")
    if cut != read_va + 9 or read_instructions(_pe(cut), len(raw) // 2) != bytes.fromhex(raw):
        raise ValueError(f"Unexpected Scaleform texture-bind guard cut at ELF {cut:#010x}")


def build_context_guard(entry, cut, raw, exit_va, plane_kind=None, iats=None):
    t = _Thunk(entry, _pe(cut), raw, iats or {})
    t.code = bytearray()                       # no _SAVE on the live path: only the flags change
    t.emit("488378d800")                       # cmp qword [rax-0x28],0 (fs:[0]-0x28)
    if plane_kind is None:
        t.rel("0f84", _pe(exit_va))            # null context: skip the block
    else:
        t.rel("0f84", "null")
    t.emit(raw)                                # replay the cut instruction(s)
    t.rel("e9", _pe(cut) + len(raw) // 2)      # continue stock
    if plane_kind is not None:
        t.at("null")
        t.code.extend(_SAVE)
        t.emit("488b55d0")                     # rdx = [rbp-0x30] (the wrapper)
        t.emit("4c89e1")                       # rcx = r12 (sampled view record)
        t.emit("4989d8")                       # r8 = rbx (slot word)
        t.emit("4d89f1")                       # r9 = r14 (plane index)
        t.emit(b"\xbe" + plane_kind.to_bytes(4, "little"))  # esi = kind
        t.image()
        t.call("plane")
        t.restore()
        t.rel("e9", _pe(exit_va))              # the block's stock exit
    return t


def install_sf_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw in WINDOWS + ANCHORS:
        if read_instructions(_pe(va), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected Scaleform publication window at ELF {va:#010x}")
    iats = {"bridge": export_iat_rva(EXPORTS[0]), "plane": export_iat_rva(PLANE_EXPORT)}
    fragment = bytearray()
    patches = []
    for op, (va, raw, callee) in zip(OP_IDS, SITES, strict=True):
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_tap(entry, op, va, raw, callee, iats).finish())
        patches.append((_pe(va), raw, entry, b"\xe9"))
    # r122: the three context guards inside 01A22D20 (no overlap with the anchors
    # at 01A22ECB / 01A22FCD, which are byte-checked above, before any patch).
    for index, (read_va, cut, raw, exit_va) in enumerate(CONTEXT_GUARDS):
        guard_windows(read_instructions, read_va, cut, raw)
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_context_guard(entry, cut, raw, exit_va, GUARD_PLANE_KIND.get(index), iats).finish())
        patches.append((_pe(cut), raw, entry, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)


def build_tap(entry, op, va, raw, callee, iats):
    """One typed tap: bridge(op) then replay the window or tail-transfer the CALL."""
    t = _Thunk(entry, _pe(va), raw, iats)
    t.image()
    t.emit(b"\xbe" + op.to_bytes(4, "little"))   # ESI = operation
    # RDX = full _SAVE block for affine, GPR spill for all other ops.
    t.emit("4889e24889e9" if op == 11 else "488b9424000200004889e9")
    t.call("bridge")
    t.restore()
    if callee is None:
        t.replay()
    else:
        # Replay the CALL as a tail transfer with the exact original guest
        # return word; callees still see the original stack args and RAX.
        t.emit("50")
        t.rel("488d05", _pe(va) + 5)
        t.emit("48870424")
        t.rel("e9", _pe(callee))
    return t
