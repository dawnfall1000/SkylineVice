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

EXPORTS = (b"skylinevice_sf_publish",)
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
)
OP_IDS = (0, 1, 2, 3, 4, 9, 10, 11, 12)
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


def install_sf_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw in WINDOWS + ANCHORS:
        if read_instructions(_pe(va), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected Scaleform publication window at ELF {va:#010x}")
    iats = {"bridge": export_iat_rva(EXPORTS[0])}
    fragment = bytearray()
    patches = []
    for op, (va, raw, callee) in zip(OP_IDS, SITES, strict=True):
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_tap(entry, op, va, raw, callee, iats).finish())
        patches.append((_pe(va), raw, entry, b"\xe9"))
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
