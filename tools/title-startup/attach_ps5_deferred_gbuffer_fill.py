"""Attach the mounted G-buffer declaration, CPU recipes, and runtime guards."""

import struct

from attach_ps5_row181_mirror import _Thunk
from attach_ps5_txd_views import _RESTORE, _SAVE

_PE = 0x10000
_PREPARE = b"skylinevice_prepare_deferred_gbuffer_fill"
_BINDINGS = b"skylinevice_publish_deferred_gbuffer_fill_bindings"
_RECIPES = b"skylinevice_prepare_deferred_gbuffer_fill_recipes"
_NATIVE = b"skylinevice_deferred_gbuffer_fill_native"
EXPORTS = (_PREPARE, _BINDINGS, _RECIPES, _NATIVE)


def install_deferred_gbuffer_fill(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    # The intervening title name lookups and their byte stores still run.
    sites = (
        (0x0299DD6D, "e84eb2fa00", _PREPARE, "8a0d", 0x0A90E14C, 0x0299DDA5),
        (0x0299DDD9, "e802d0ffff", _BINDINGS, "668b05", 0x0B3EF9BC, 0x0299DE63),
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
    install(0x02534007, "e9642adc03", lambda t: bridge(
        t, _RECIPES, lambda p: p.raw("c3"), lambda p: p.rel("e9", 0x062F6A70 + _PE)))

    def guard(thunk, elf, stock):
        thunk.raw("488d6424809c4153")  # Keep the guest red zone intact.
        thunk.rel("4c8b1d", export_iat_rva(_NATIVE))
        thunk.raw("41803b00415b74020f0b9d488da42480000000")
        original = bytes.fromhex(stock)
        end = elf + _PE + len(original)
        thunk.rel(original[:-4].hex(), end + struct.unpack("<i", original[-4:])[0])
        thunk.rel("e9", end)

    # The runtime compute paths are not part of CPU recipe publication.
    for elf, stock in ((0x01205DA3, "488b052e7f1e0a"), (0x01207609, "488b0dc8661e0a")):
        install(elf, stock, lambda t: guard(t, elf, stock))
