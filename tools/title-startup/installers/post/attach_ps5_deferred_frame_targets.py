"""Original-byte hooks for the deferred lighting frame targets."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "publish": b"skylinevice_publish_deferred_frame_targets",
    "guard": b"skylinevice_guard_deferred_frame_target",
    "retire": b"skylinevice_retire_deferred_frame_target",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_deferred_frame_targets(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(site, stock, symbol, arguments, relocation=()):
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(site), stock, iats)
        t.emit(arguments)
        t.image()
        t.call(symbol)
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(*relocation)
        code = t.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    # The source helpers have resolved the actual selected context dimensions at
    # RBP-6Eh. All stock conditional outputs have been published at this cut.
    install(sym("DeferredFrameTargetsDeferredFrameTargetsAnchor1"), "498b0424483b45d8", "publish", "488d7592")

    for site, stock, slot in (
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor2"), "488b3d57d72107", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal29")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor4"), "488b3de5d62107", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal5")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor6"), "488b3d73d62107", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal7")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor8"), "488b3d01d62107", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal9")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor10"), "488b3d8fd52107", sym("TemporalReconstructionInputReference28")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor12"), "488b3d1dd52107", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal13")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor14"), "488b3d16262207", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal15")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor16"), "488b3da4252207", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal17")),
    ):
        install(site, stock, "retire", b"\xbe" + struct.pack("<I", slot), (3, 7))

    # Actual packet preparation and backing tracking. The stock CPU format
    # recipe at 0253192B is unaffected.
    for site, stock, slot in (
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor18"), "488b054e8c510c", sym("TemporalReconstructionInputReference28")),  # Eighth color attachment.
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor20"), "488b1d65ea4e0c", sym("TemporalReconstructionInputReference28")),  # Single-color motion draw.
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor22"), "488b052c0fec09", sym("TemporalReconstructionInputReference28")),  # TAA utilities source.
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor24"), "488b15a58aeb09", sym("TemporalReconstructionInputReference28")),  # Temporal reconstruction input.
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor26"), "488b05f996d10a", 0),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor27"), "4c8b05a17ebc05", 0),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor28"), "488b353507dd0c", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal29")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor30"), "488b351407dd0c", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal13")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor32"), "488b05d058dd0c", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal15")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor34"), "488b0da648510c", 0),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor35"), "488b05e9ea8408", sym("DeferredFrameTargetsDeferredFrameTargetsGlobal36")),
        (sym("DeferredFrameTargetsDeferredFrameTargetsAnchor37"), "488b05ee7fad05", sym("MotionFieldCompanionView")),
    ):
        install(site, stock, "guard", b"\xbe" + struct.pack("<I", slot), (3, 7))
