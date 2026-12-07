"""Checked cold-create, CPU format, and retirement edges of the ripple target bank."""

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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as StockCall

_SYMBOLS = {
    "create": b"skylinevice_prepare_deferred_lighting_targets",
    "formats": b"skylinevice_deferred_lighting_target_formats",
    "retire": b"skylinevice_retire_deferred_lighting_targets",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_deferred_lighting_targets(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(elf, original, key, child, resume, native, *, call=False):
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(elf), original, iats)
        t.emit(child)
        t.image()
        t.call(key)
        t.emit("3c01")  # The format bridge packs its three outputs above AL.
        t.rel("0f87", "reject")
        t.rel("0f82", "stock")
        native(t)
        t.resume(resume)
        t.at("stock")
        t.restore()
        if call:
            stock = StockCall(base + len(t.code))
            stock.stock_call(elf, bytes.fromhex(original))
            t.emit(stock.code)
        else:
            t.replay()
        code = t.finish()
        app_retarget(_pe(elf), original, base, b"\xe9")
        scene_code.extend(code)

    install(sym("DeferredLightingTargetsDeferredLightingTargetsAnchor1"), "e8b7000000", "create", "4889de", sym("DeferredLightingTargetsDeferredLightingTargetsSite2"),
            lambda t: t.restore(), call=True)

    def unpack_formats(t):
        # Unpack 1C/31/3D into R12B/R13B/AL; preserve the saved upper RAX,
        # original flags, and all YMMs. RCX from the old wrapper read is dead.
        t.emit("c1e8084188c4c1e8084188c5c1e8084c8b9c240002000041884340")
        t.restore()
        t.emit("4c89ff")  # Replay mov rdi,r15 from the original window.

    install(sym("DeferredLightingTargetsDeferredLightingTargetsAnchor3"), "488b87e87f0000488b8f28800000448a6013488b8730800000448a69134c89ff8a4013",
            "formats", "4889fe", sym("DeferredLightingTargetsDeferredLightingTargetsSite4"), unpack_formats)
    install(sym("DeferredLightingTargetsDeferredLightingTargetsAnchor5"), "4d8ba7e87f0000", "retire", "4c89fe", sym("DeferredLightingTargetsDeferredLightingTargetsSite6"),
            lambda t: t.restore())
