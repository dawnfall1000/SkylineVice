"""Install the row 180 BVH declarations at the original mandatory lookups."""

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
    "skinning": b"skylinevice_prepare_startup_bvh_skinning",
    "skinning_check": b"skylinevice_check_startup_bvh_skinning",
    "callbacks": b"skylinevice_prepare_row180_bvh_callbacks",
    "callbacks_native": b"skylinevice_row180_bvh_callbacks_native",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row180_bvh(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}

    def install(elf, original, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code), _pe(elf), original, iats)
        emit(thunk)
        app_retarget(_pe(elf), original, thunk.base, b"\xe9")
        scene_code.extend(thunk.finish())

    def lane(thunk, index):
        thunk.emit(b"\xbe" + struct.pack("<I", index))

    def stock_lookup(thunk):
        thunk.emit("50")
        thunk.rel("488d05", thunk.site + 5)
        thunk.emit("48870424")
        thunk.rel("e9", _pe(sym("RequireRetailRegisteredShaderEffect")))

    def skinning(elf, original, index, next_elf, next_name_rva):
        def emit(thunk):
            lane(thunk, index)
            thunk.image()
            thunk.call("skinning")
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.rel("0f82", "stock")
            thunk.restore()
            if index == 0:
                thunk.emit("b3ff")
            else:
                thunk.rel("0fb605", sym("Row180BvhEmitGlobal16"))
                thunk.emit("3cff")
                thunk.rel("0f84", "selector_miss")
                thunk.emit("89c3")
                thunk.rel("e9", "next_lookup")
                thunk.at("selector_miss")
                thunk.emit("88c3")
                thunk.at("next_lookup")
            thunk.rel("488d3d", next_name_rva)
            thunk.emit("31f6")
            thunk.resume(next_elf)
            thunk.at("stock")
            thunk.restore()
            stock_lookup(thunk)

        install(elf, original, emit)

    skinning(sym("RequireRetailRow180BvhSkinningEffect"), "e8955147fd", 0, sym("RequireRetailRow180AlphaResolveEffect"), sym("Row180BvhRow180BvhTable3"))
    skinning(sym("RequireRetailRow180AlphaResolveEffect"), "e8fc5047fd", 1, sym("RequireRetailRow180BinningSupportEffect"), sym("Row180BvhRow180BvhTable6"))

    def callbacks(thunk):
        thunk.image()
        thunk.call("callbacks")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.rel("0f82", "stock")
        thunk.restore()
        thunk.emit("b101")
        thunk.rel("488d3d", sym("Row180BvhCallbacksGlobal10"))
        thunk.emit("be4d8382cfba01000000")
        thunk.resume(sym("Row180BvhCallbacksSite11"))
        thunk.at("stock")
        thunk.restore()
        stock_lookup(thunk)

    install(sym("RegisterRetailRow180BvhDeferredCallbacks"), "e8be4d47fd", callbacks)

    def compute_guard(thunk, index):
        lane(thunk, index)
        thunk.image()
        thunk.call("skinning_check")
        thunk.emit("85c0")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    for elf, original, index in (
        (sym("Row180BvhRow180BvhAnchor12"), "488b0d692c9c05", 0),
        (sym("Row180BvhRow180BvhAnchor13"), "0fb735c8b39b05", 1),
        (sym("Row180BvhRow180BvhAnchor14"), "0fb73514b39b05", 1),
    ):
        install(elf, original, lambda thunk: compute_guard(thunk, index))

    def callback_guard(thunk):
        thunk.test_mask("callbacks_native")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    install(sym("Row180BvhRow180BvhAnchor8"), "488b152509a50a", callback_guard)
    install(sym("Row180BvhRow180BvhAnchor9"), "488b158603a50a", callback_guard)
