"""Stock-checked callbacks invoked by the original row-179 recipe sweep."""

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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PE = 0x10000
_CANARY = sym("Row179SweepCanary")
_BLUR = b"skylinevice_prepare_blurred_edges_configurations"
_TELESCOPE = b"skylinevice_prepare_startup_telescopic_sweep"
_HEAT = b"skylinevice_publish_startup_heat_haze"
_FOOTAGE = b"skylinevice_prepare_job_footage_sweep"
_FOOTAGE_RECEIVER = b"skylinevice_job_footage_native_receiver"
_POSTFX = b"skylinevice_prepare_startup_main_postfx_warmup"
_POSTFX_RESET = b"skylinevice_reset_startup_main_postfx_warmup"
_POSTFX_ACTIVE = b"skylinevice_startup_main_postfx_native"
_LUMINANCE = b"skylinevice_prepare_row179_luminance_recipes"
_BLOOM = b"skylinevice_prepare_row179_bloom_recipes"
_TEMPORAL = b"skylinevice_prepare_row179_temporal_recipes"
_DISPLAY_RETIRE = b"skylinevice_retire_row179_image_recipes"
_DISPLAY_MASK = b"skylinevice_row179_image_recipe_mask"

GROUP_EXPORTS = {
    "blurred_edges": (_BLUR,),
    "telescopic_sight": (_TELESCOPE,),
    "heat_haze": (_HEAT,),
    "job_footage": (_FOOTAGE, _FOOTAGE_RECEIVER),
    "main_postfx": (_POSTFX, _POSTFX_RESET, _POSTFX_ACTIVE),
    "display": (_LUMINANCE, _BLOOM, _TEMPORAL, _DISPLAY_RETIRE, _DISPLAY_MASK),
}
EXPORTS = tuple(dict.fromkeys(symbol for group in GROUP_EXPORTS.values() for symbol in group))


def install_row179_sweep(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                         *, groups=tuple(GROUP_EXPORTS), avg_luminance_entry=True):
    """Attach selected ready groups while leaving their title dispatcher intact."""
    iat = {symbol: export_iat_rva(symbol)
           for symbol in dict.fromkeys(symbol for group in groups for symbol in GROUP_EXPORTS[group])}

    def install(elf, stock, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        emit(thunk, bytes.fromhex(stock))
        app_retarget(elf + _PE, stock, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def replay(thunk, elf, original, *, rip=False):
        if original[0] == 0xE8:
            thunk.stock_call(elf, original)
            return
        end = elf + _PE + len(original)
        if rip:
            target = end + struct.unpack("<i", original[-4:])[0]
            thunk.rel(original[:-4].hex(), target)
        else:
            thunk.code.extend(original)
        thunk.rel("e9", end)

    def invoke(thunk, symbol, arguments, receiver=None):
        thunk.code.extend(_SAVE)
        stock = []
        if receiver is not None:
            thunk.rel("488d05", receiver + _PE)
            thunk.raw("4839c7")  # rdi is still the original receiver.
            stock.append(thunk.branch("0f85"))
        thunk.raw(arguments)
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[symbol])
        return stock

    def prepare(elf, stock, symbol, *, arguments="", rejoin=None, canary=False, receiver=None):
        def emit(thunk, original):
            fallback = invoke(thunk, symbol, arguments, receiver)
            thunk.raw("85c0")
            fallback.append(thunk.branch("0f84"))
            thunk.raw("83f80174020f0b")
            thunk.code.extend(_RESTORE)
            if canary:
                thunk.rel("488b0d", _CANARY)
            if rejoin is None:
                thunk.raw("c3")  # Callback entry still has the original return address.
            else:
                thunk.rel("e9", rejoin + _PE)
            thunk.bind(fallback)
            thunk.code.extend(_RESTORE)
            replay(thunk, elf, original)

        install(elf, stock, emit)

    def lifecycle(elf, stock, symbol, accepted):
        def emit(thunk, original):
            invoke(thunk, symbol, "")
            thunk.raw(accepted + "0f0b")
            thunk.code.extend(_RESTORE)
            replay(thunk, elf, original, rip=True)

        install(elf, stock, emit)

    def native_guard(elf, stock, active, *, mask=None, rip=True):
        def emit(thunk, original):
            thunk.raw("488d6424809c50")  # Keep the original flags and red zone.
            thunk.rel("488b05", iat[active])
            thunk.raw("803800" if mask is None else f"f600{mask:02x}")
            thunk.raw("74020f0b589d488da42480000000")
            replay(thunk, elf, original, rip=rip)

        install(elf, stock, emit)

    if "blurred_edges" in groups:
        # Record +0x1b8 invokes the callback at 02522914.
        prepare(sym("Row179SweepRow179SweepAnchor2"), "488b43080fb64b10", _BLUR, arguments="4889de",
                rejoin=sym("Row179SweepRow179SweepSite14"))

    if "telescopic_sight" in groups:
        # Record +0x230 is the final tail dispatch at 02522947.
        prepare(sym("Row179SweepRow179SweepAnchor3"), "554889e541574156", _TELESCOPE, arguments="4889fe")

    if "heat_haze" in groups:
        # Record +0xa0 dispatches the PMT receiver at 025228B2.
        prepare(sym("ReadRetailHeatHazeFirstPmtFormatSource"), "488b8748030000", _HEAT, arguments="4889de",
                rejoin=sym("ResumeRetailAfterHeatHazeFormatWarmup"), canary=True)

    if "job_footage" in groups:
        prepare(sym("PrepareRetailJobFootageConfigurationMatrices"), "488b8b88000000", _FOOTAGE, arguments="4889de",
                rejoin=sym("ResumeRetailAfterJobFootageConfigurationMatrices"), canary=True)

        def footage_draw(elf, stock):
            def emit(thunk, original):
                thunk.raw("488d6424809c50")
                thunk.rel("488b05", iat[_FOOTAGE_RECEIVER])
                thunk.raw("4c3938")  # CMP [RAX], R15 (the original draw receiver).
                stock_path = thunk.branch("0f85")
                thunk.raw("4d85ff74020f0b")
                thunk.bind([stock_path])
                thunk.raw("589d488da42480000000")
                end = elf + _PE + len(original)
                displacement = struct.unpack_from("<i", original, 3)[0]
                thunk.rel("48833d", end + displacement - 1)
                thunk.raw("00")
                thunk.rel("e9", end)

            install(elf, stock, emit)

        footage_draw(sym("GuardRetailFirstJobFootageDrawReceiver"), "48833dca4cf50300")
        footage_draw(sym("GuardRetailSecondJobFootageDrawReceiver"), "48833dea3bf40300")

    if "main_postfx" in groups:
        prepare(sym("WarmRetailRow179PostFxOwnerConfigurations"), "e842610000", _POSTFX, rejoin=sym("Row179SweepRow179SweepSite17"))
        lifecycle(sym("Row179SweepRow179SweepAnchor9"), "48891decb11305", _POSTFX_RESET, "85c07402")
        for elf, stock in (
            (sym("Row179SweepRow179SweepAnchor18"), "488d0de344b807"),
            (sym("Row179SweepRow179SweepAnchor19"), "488d0dae0db907"),
            (sym("Row179SweepRow179SweepAnchor20"), "488d154c68b807"),
            (sym("Row179SweepRow179SweepAnchor21"), "488d15ecb4b707"),
        ):
            native_guard(elf, stock, _POSTFX_ACTIVE)

    if "display" in groups:
        for elf, symbol, receiver in (
            (sym("Row179SweepRow179SweepSite22"), _LUMINANCE, sym("Row179SweepRow179SweepGlobal23")),
            (sym("Row179SweepRow179SweepSite24"), _BLOOM, sym("Row179SweepRow179SweepGlobal25")),
            (sym("Row179SweepRow179SweepSite26"), _TEMPORAL, sym("Row179SweepRow179SweepGlobal27")),
        ):
            if symbol == _LUMINANCE and not avg_luminance_entry:
                continue
            prepare(elf, "554889e541574156", symbol, arguments="4889fe", receiver=receiver)

        # Same serialized teardown as the following TrailIntersect comparison.
        lifecycle(sym("Row179SweepRow179SweepAnchor10"), "48891dd4a9a505", _DISPLAY_RETIRE, "84c07502")
        if avg_luminance_entry:
            for elf, stock in (
                (sym("Row179SweepRow179SweepAnchor28"), "488b354416e10b"),
                (sym("Row179SweepRow179SweepAnchor29"), "488b35c811e10b"),
                (sym("Row179SweepRow179SweepAnchor30"), "488b35aa2f6c08"),
            ):
                native_guard(elf, stock, _DISPLAY_MASK, mask=1)
        native_guard(sym("Row179SweepRow179SweepAnchor11"), "488b0dd9dcc605", _DISPLAY_MASK, mask=2)
        native_guard(sym("Row179SweepRow179SweepAnchor12"), "488d0d8352b807", _DISPLAY_MASK, mask=4)
        native_guard(sym("Row179SweepRow179SweepAnchor13"), "4b8b8cf4c8020000", _DISPLAY_MASK, mask=4, rip=False)
