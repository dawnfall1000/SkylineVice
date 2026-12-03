"""Selectable byte-checked row 180 effect declarations and recipe callbacks."""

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

from installers.sched.attach_ps5_row180_binning import EXPORTS as BINNING_EXPORTS, install_row180_binning
from installers.rt.attach_ps5_row180_bvh import EXPORTS as BVH_EXPORTS, install_row180_bvh
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe


_GROUP_SYMBOLS = {
    "sss_depth": {
        "sss": b"skylinevice_prepare_startup_subsurface_scatter",
        "depth": b"skylinevice_prepare_startup_depth_pyramid",
        "resolve": b"skylinevice_prepare_startup_subsurface_resolve",
        "binding": b"skylinevice_startup_subsurface_binding",
        "retire": b"skylinevice_retire_startup_row180_effects",
        "native": b"skylinevice_row180_effects_native",
    },
    "alpha_resolve": {
        "declare": b"skylinevice_prepare_startup_alpha_resolve",
        "recipes": b"skylinevice_prepare_startup_alpha_resolve_recipes",
        "retire": b"skylinevice_retire_startup_alpha_resolve",
        "native": b"skylinevice_startup_alpha_resolve_native",
    },
    "deferred_lighting": {
        "declare": b"skylinevice_prepare_deferred_declarations",
        "native": b"skylinevice_deferred_declarations_native",
    },
}
GROUP_EXPORTS = {group: tuple(symbols.values()) for group, symbols in _GROUP_SYMBOLS.items()}
GROUP_EXPORTS.update(bvh=BVH_EXPORTS, binning=BINNING_EXPORTS)


def install_row180_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget, *, groups):
    """Attach selected effects, leaving separate resource calls untouched.

    The completed BVH (skinning and callbacks) and binning groups are delegated.
    Select them here only when the main attacher does not already install them.
    Deferred lighting requires separate ownership of the fixed and tiled recipes
    at 02529420 and 0252BD49.
    """
    groups = tuple(dict.fromkeys(groups))
    for group in groups:
        if group not in GROUP_EXPORTS:
            raise ValueError(f"Unknown row 180 effect group: {group}")

    def install(elf, stock, iats, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code), _pe(elf), stock, iats)
        emit(thunk)
        code = thunk.finish()
        app_retarget(_pe(elf), stock, thunk.base, b"\xe9")
        scene_code.extend(code)

    def stock_call(thunk):
        # Keep the original return PC, registers and stack at the stock callee.
        end = thunk.site + 5
        callee = end + struct.unpack_from("<i", thunk.original, 1)[0]
        thunk.emit("50")
        thunk.rel("488d05", end)
        thunk.emit("48870424")
        thunk.rel("e9", callee)

    def publish(iats, elf, stock, key, rejoin, *, live_out=None, rip=False):
        def emit(thunk):
            thunk.image()
            thunk.call(key)
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.rel("0f82", "stock")
            thunk.restore()
            if live_out is not None:
                live_out(thunk)
            thunk.resume(rejoin)
            thunk.at("stock")
            thunk.restore()
            if thunk.original[0] == 0xe8:
                stock_call(thunk)
            elif rip:
                thunk.replay(3, 7)
            else:
                thunk.replay()

        install(elf, stock, iats, emit)

    def guard(iats, elf, stock, mask):
        def emit(thunk):
            thunk.test_mask("native", mask)
            thunk.rel("0f85", "reject")
            thunk.restore()
            thunk.replay(3, 7)

        install(elf, stock, iats, emit)

    def retire(iats, elf, stock, *, rip=False):
        def emit(thunk):
            thunk.image()
            thunk.call("retire")
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.restore()
            if rip:
                thunk.replay(3, 7)
            else:
                stock_call(thunk)

        install(elf, stock, iats, emit)

    if "sss_depth" in groups:
        iats = {key: export_iat_rva(symbol)
                for key, symbol in _GROUP_SYMBOLS["sss_depth"].items()}
        publish(iats, 0x0299742E, "e88d1bfb00", "sss", 0x029976A2,
                live_out=lambda thunk: thunk.emit("41bc00000000"))
        publish(iats, 0x0299789D, "e81e17fb00", "depth", 0x029979A6,
                live_out=lambda thunk: thunk.rel("0fb705", _pe(0x0B3EFDC8)))
        publish(iats, 0x0299784A, "e8f1aa6301", "resolve", 0x0299784F)

        def binding(thunk):
            thunk.emit("89f289fe")  # EDX = stock class, ESI = stock hash.
            thunk.image()
            thunk.call("binding")
            thunk.emit("3d00000100")
            thunk.rel("0f87", "reject")
            thunk.rel("0f84", "stock")
            thunk.keep_result()
            thunk.restore()
            thunk.resume()
            thunk.at("stock")
            thunk.restore()
            stock_call(thunk)

        for elf, stock in (
            (0x029976DD, "e8fe360000"),
            (0x029976F0, "e8eb360000"),
            (0x029977F5, "e8e6350000"),
        ):
            install(elf, stock, iats, binding)

        retire(iats, 0x064DE2CD, "e87e45efff")
        for elf, stock in (
            (0x064AB4C0, "4c8b0db948a705"),
            (0x064AB962, "488b051744a705"),
            (0x064AC12C, "488b054d3ca705"),
            (0x064AC991, "488b0de833a705"),
            (0x064ACDC5, "488b05b42fa705"),
            (0x064AD1F7, "488b0d822ba705"),
            (0x064AD829, "488b055025a705"),
        ):
            guard(iats, elf, stock, 1)
        guard(iats, 0x013526AD, "4c8b1dfcd6090a", 2)
        guard(iats, 0x01352D43, "4c8b0d66d0090a", 2)

    if "alpha_resolve" in groups:
        iats = {key: export_iat_rva(symbol)
                for key, symbol in _GROUP_SYMBOLS["alpha_resolve"].items()}

        def alpha_publication(thunk):
            thunk.emit("31db")
            thunk.rel("0fb705", 0x0BF135D8)

        publish(iats, 0x064D5BE1, "e8da3347fd", "declare", 0x064D5FF3,
                live_out=alpha_publication)
        publish(iats, 0x02525292, "488b35c7e29d09", "recipes", 0x025253B1, rip=True)
        retire(iats, 0x064DFFAF, "488b3d0a35a205", rip=True)
        # These selected branches dereference the legacy alphaResolve pass tables.
        for elf, stock in (
            (0x0120BBD9, "488b058079cf0a"),
            (0x0120C292, "488b05c772cf0a"),
            (0x02E54BA8, "488b0db1e90a09"),
            (0x03073DC2, "488b0597f7e808"),
            (0x030744E5, "4c8b0d74f0e808"),
            (0x03074766, "488b05f3ede808"),
            (0x03075179, "488b05e0e3e808"),
            (0x0307536C, "488b05ede1e808"),
            (0x0307570B, "488b054edee808"),
            (0x03075AFD, "488b055cdae808"),
            (0x0307628F, "488b05cad2e808"),
        ):
            guard(iats, elf, stock, 1)

    if "deferred_lighting" in groups:
        iats = {key: export_iat_rva(symbol)
                for key, symbol in _GROUP_SYMBOLS["deferred_lighting"].items()}
        # Rejoin the original TLS scope close. The next initialization owns
        # generation refresh, and the mounted catalog retains the declarations.
        publish(iats, 0x03949AF9, "e8c2f4ffff", "declare", 0x03949BBF)
        for elf, stock in (
            (0x019850E6, "488b05e3a8a609"),
            (0x06F6A4A5, "4c8b2524554804"),
            (0x06F6AEA5, "4c8b3d244b4804"),
            (0x06F6B2EA, "488b05df464804"),
            (0x06F6B648, "4c8b3d81434804"),
        ):
            guard(iats, elf, stock, 1)

    for group, install_group in (("bvh", install_row180_bvh), ("binning", install_row180_binning)):
        if group in groups:
            install_group(scene_code, scene_code_rva, export_iat_rva, app_retarget)
