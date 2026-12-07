"""Checked stock loop and alias cuts for row 179's nested luminance bank."""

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
    "level": b"skylinevice_create_luminance_pyramid_level",
    "aliases": b"skylinevice_prepare_luminance_pyramid_aliases",
    "retire": b"skylinevice_retire_luminance_pyramid",
    "native": b"skylinevice_startup_luminance_pyramid_native",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row179_luminance_pyramid(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(elf, before, emit):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(elf), before, iats)
        emit(thunk)
        app_retarget(_pe(elf), before, base, b"\xe9")
        scene_code.extend(thunk.finish())

    def status(elf, before, symbol, arguments, rejoin, *, cleanup=False):
        def emit(thunk):
            thunk.emit(arguments)
            thunk.image()
            thunk.call(symbol)
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.rel("0f82", "stock")
            thunk.restore()
            if cleanup:
                thunk.emit("488d642410")  # discard stock factory's two outgoing args
            thunk.resume(rejoin)
            thunk.at("stock")
            thunk.restore()
            thunk.replay(1, 5)
        install(elf, before, emit)

    # RSI=bank, RDX=exact root slot, RCX/R8=authored descriptor/clear,
    # R9=stock return into the owning sequencer.
    status(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor1"), "e8d1060000", "level", "488bb550ffffff4b8d14ec4c8b4d08",
           sym("Row179LuminancePyramidRow179LuminancePyramidSite2"), cleanup=True)
    # Reached only if the two original sequencer control bytes are both zero.
    status(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor3"), "e825feffff", "aliases", "4889d14889f24889fe", sym("Row179LuminancePyramidRow179LuminancePyramidSite4"))

    def retire(thunk):
        thunk.image()
        thunk.call("retire")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        thunk.replay()

    # Resize at 03864DF3 and global shutdown tail at 064B0932 share this entry.
    install(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor5"), "554889e55350", retire)

    def guard(elf, before, *, call=False, mask=1, rip=True):
        def emit(thunk):
            if call:
                thunk.emit("488b4508")
                thunk.rel("488d0d", _pe(sym("Row179LuminancePyramidEmitSite13")))
                thunk.emit("4839c8")
                thunk.rel("0f85", "stock")
            thunk.test_mask("native", mask)
            thunk.rel("0f85", "reject")
            thunk.at("stock")
            thunk.restore()
            if rip:
                thunk.replay(1 if call else 3, 5 if call else 7)
            else:
                thunk.replay()
        install(elf, before, emit)

    # Keep the original quality-five predicate. Stop at its additional stock
    # allocator if the first bank is native.
    guard(sym("CreateRetailQualityFiveLuminanceSecondaryLevel"), "e82d050000", call=True)
    guard(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor7"), "488b05fa0be10b")
    guard(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor8"), "488b3572b2e00b")
    guard(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor9"), "4a8b9cfec8000000", rip=False)
    guard(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor10"), "4a8b9cfec8000000", rip=False)
    # Exact first pair selections into the source/companion render path.
    guard(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor11"), "4a8d9c38c8000000", mask=2, rip=False)
    guard(sym("Row179LuminancePyramidRow179LuminancePyramidAnchor12"), "4e8db420c8000000", mask=2, rip=False)
