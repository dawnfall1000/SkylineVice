"""Attach the mounted G-buffer declaration, CPU recipes, and runtime guards."""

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
_PREPARE = b"skylinevice_prepare_deferred_gbuffer_fill"
_BINDINGS = b"skylinevice_publish_deferred_gbuffer_fill_bindings"
_RECIPES = b"skylinevice_prepare_deferred_gbuffer_fill_recipes"
_NATIVE = b"skylinevice_deferred_gbuffer_fill_native"
EXPORTS = (_PREPARE, _BINDINGS, _RECIPES, _NATIVE)


def install_deferred_gbuffer_fill(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    # The intervening title name lookups and their byte stores still run.
    sites = (
        (sym("lookup_required_deferred_gbuffer_fill"), "e84eb2fa00", _PREPARE, "8a0d", sym("DeferredGbufferFillSitesGlobal3"), sym("DeferredGbufferFillSitesSite4")),
        (sym("lookup_deferred_gbuffer_fill_semantics"), "e802d0ffff", _BINDINGS, "668b05", sym("DeferredGbufferFillSitesGlobal6"), sym("DeferredGbufferFillSitesSite7")),
    )
    def install(elf, stock, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        emit(thunk)
        app_retarget(elf + _PE, stock, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def bridge(thunk, export, native, stock):
        thunk.code.extend(_SAVE)
        thunk.rel("488d3d", 0)
        thunk.raw("c5f877")
        thunk.rel("ff15", export_iat_rva(export))
        thunk.raw("85c0")
        fallback = thunk.branch("0f84")
        thunk.raw("83f801")
        refused = thunk.branch("0f85")
        thunk.code.extend(_RESTORE)
        native(thunk)
        thunk.bind([fallback])
        thunk.code.extend(_RESTORE)
        stock(thunk)
        thunk.bind([refused])
        thunk.code.extend(_RESTORE)
        thunk.raw("0f0b")

    for elf, stock, export, reload, cell, continuation in sites:
        def resume(thunk):
            thunk.rel(reload, cell + _PE)
            thunk.rel("e9", continuation + _PE)

        install(elf, stock, lambda thunk: bridge(
            thunk, export, resume, lambda t: t.stock_call(elf, bytes.fromhex(stock))))

    # This is the original tail edge after fixed-state interning and canary
    # validation; the title caller's return address is already on the stack.
    install(sym("tail_build_deferred_gbuffer_fill_cpu_recipes"), "e9642adc03", lambda t: bridge(
        t, _RECIPES, lambda p: p.raw("c3"), lambda p: p.rel("e9", sym("build_deferred_gbuffer_fill_cpu_recipes") + _PE)))

    def guard(thunk, elf, stock):
        thunk.raw("488d6424809c4153")  # Keep the guest red zone intact.
        thunk.rel("4c8b1d", export_iat_rva(_NATIVE))
        thunk.raw("41803b00415b74020f0b9d488da42480000000")
        original = bytes.fromhex(stock)
        end = elf + _PE + len(original)
        thunk.rel(original[:-4].hex(), end + struct.unpack("<i", original[-4:])[0])
        thunk.rel("e9", end)

    # The runtime compute paths are not part of CPU recipe publication.
    for elf, stock in ((sym("DeferredGbufferFillDeferredGbufferFillAnchor8"), "488b052e7f1e0a"), (sym("DeferredGbufferFillDeferredGbufferFillAnchor9"), "488b0dc8661e0a")):
        install(elf, stock, lambda t: guard(t, elf, stock))
