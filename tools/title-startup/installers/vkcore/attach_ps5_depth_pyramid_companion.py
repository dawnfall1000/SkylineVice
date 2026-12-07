"""Checked depth-pyramid creation, retirement, and legacy binding guards."""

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

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_depth_pyramid_companion",
    "retire": b"skylinevice_retire_depth_pyramid_companion",
    "native": b"skylinevice_depth_pyramid_companion_native",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_depth_pyramid_companion(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}

    def install(site, original, emit):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), original, iats)
        emit(thunk)
        code = thunk.finish()
        app_retarget(_pe(site), original, base, b"\xe9")
        scene_code.extend(code)

    def prepare(thunk):
        # Original RSI (name), RDX (old root) and RCX (description) stay live.
        # R8D = first original stack argument from the pre-hook RSP.
        thunk.emit("4c8b9c2400020000458b83d0000000")
        thunk.image()
        thunk.call("prepare")
        thunk.emit("83f801")
        thunk.rel("0f82", "stock")
        thunk.rel("0f87", "failed")
        thunk.restore()
        thunk.emit("4883c410")
        thunk.resume(sym("DepthPyramidCompanionPrepareSite6"))
        thunk.at("failed")
        thunk.restore()
        thunk.emit("cd410f0b")
        thunk.at("stock")
        thunk.restore()
        thunk.emit("50")
        thunk.rel("488d05", _pe(sym("DepthPyramidCompanionPrepareSite18")))
        thunk.emit("48870424")
        thunk.rel("e9", _pe(sym("CreateRetailColorTargetBacking")))

    def retire(thunk):
        thunk.image()
        thunk.call("retire")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    def guard(thunk):
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    def selected_whole_view(thunk):
        # RCX can still point to the other resource selected at 0131AAA5.
        thunk.rel("488d05", _pe(sym("DepthPyramidCompanionSelectedWholeViewGlobal20")))
        thunk.emit("4839c1")
        thunk.rel("0f85", "stock")
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.at("stock")
        thunk.restore()
        thunk.replay()

    def fast_view(thunk):
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.emit("488b08")
        thunk.rel("488b05", _pe(sym("DepthPyramidCompanionFastViewGlobal21")))
        thunk.resume()

    def secondary_view(thunk):
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay()

    # Startup 029979DA and the matched settings callback 062FE5AC enter
    # the same producer. Both retain their original target extent getters.
    install(sym("DepthPyramidCompanionDepthPyramidCompanionAnchor1"), "e808eaffff", prepare)
    install(sym("DepthPyramidCompanionDepthPyramidCompanionAnchor2"), "488b3dee19f104", retire)
    install(sym("DepthPyramidCompanionDepthPyramidCompanionAnchor3"), "488b094189c7", selected_whole_view)
    install(sym("DepthPyramidCompanionDepthPyramidCompanionAnchor4"), "488b08488b056e55e705", fast_view)
    install(sym("DepthPyramidCompanionDepthPyramidCompanionAnchor5"), "488b134981c5a8000000", secondary_view)

    for site, original in (
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor7"), "488b05cf361d0b"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor8"), "488b058f301d0b"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor9"), "488b0500d6090a"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor10"), "488d0d69cd090a"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor11"), "488b05b8ca090a"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor12"), "488b0d0fe73609"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor13"), "488d05f9f0f408"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor14"), "488d05bccbf408"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor15"), "488b05bfa05b08"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor16"), "488b05c64ad307"),
        (sym("DepthPyramidCompanionDepthPyramidCompanionAnchor17"), "488b0d6e72fa04"),
    ):
        install(site, original, guard)
