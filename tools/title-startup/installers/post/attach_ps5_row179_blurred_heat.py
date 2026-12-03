"""Byte-checked row-179 BlurredEdges and HeatHaze attachment."""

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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PE = 0x10000
_BLURRED = b"skylinevice_prepare_startup_blurred_edges"
_BLURRED_RETIRE = b"skylinevice_retire_startup_blurred_edges"
_BLURRED_ACTIVE = b"skylinevice_startup_blurred_edges_native"
_HEAT = b"skylinevice_prepare_startup_heat_haze"
_HEAT_ACTIVE = b"skylinevice_startup_heat_haze_native"
_HEAT_RETIRE = b"skylinevice_retire_startup_heat_haze"
EXPORTS = (_BLURRED, _BLURRED_RETIRE, _BLURRED_ACTIVE, _HEAT, _HEAT_ACTIVE, _HEAT_RETIRE)


def install_row179_blurred_heat(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Append the stock-safe hooks and resolve their named arena imports."""
    iat = {name: export_iat_rva(name) for name in EXPORTS}

    def install(elf, stock, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        emit(thunk, bytes.fromhex(stock))
        app_retarget(elf + _PE, stock, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def replay(elf, thunk, original):
        if original[0] == 0xE8:
            thunk.stock_call(elf, original)
        else:
            rejoin = elf + _PE + len(original)
            target = rejoin + struct.unpack("<i", original[-4:])[0]
            thunk.rel(original[:-4].hex(), target)
            thunk.rel("e9", rejoin)

    def declaration(elf, stock, symbol, parent_return, cookie):
        def emit(thunk, original):
            thunk.code.extend(_SAVE)
            thunk.rel("488d05", parent_return + _PE)
            thunk.raw("48394508")
            fallback = [thunk.branch("0f85")]
            thunk.raw("4c8b5500")  # Parent frame saved by the stock prologue.
            thunk.rel("488d05", 0x064B1524 + _PE)
            thunk.raw("49394208")
            fallback.append(thunk.branch("0f85"))
            thunk.rel("488d3d", 0)
            thunk.rel("ff15", iat[symbol])
            thunk.raw("83f801")
            native = thunk.branch("0f84")
            thunk.raw("85c074020f0b")
            thunk.bind(fallback)
            thunk.code.extend(_RESTORE)
            replay(elf, thunk, original)
            thunk.bind([native])
            thunk.code.extend(_RESTORE)
            # Balance exactly the one stock scope that is already pushed.
            thunk.rel("e8", 0x01C9CC60 + _PE)
            thunk.raw("ff88000c0000")
            thunk.rel("e9", cookie + _PE)

        install(elf, stock, emit)

    def retire(elf, stock, symbol):
        def emit(thunk, original):
            thunk.code.extend(_SAVE)
            thunk.rel("488d3d", 0)
            thunk.rel("ff15", iat[symbol])
            thunk.raw("83f80176020f0b")  # 0 cold or 1 detached.
            thunk.code.extend(_RESTORE)
            replay(elf, thunk, original)

        install(elf, stock, emit)

    def guard(elf, stock, flag):
        def emit(thunk, original):
            thunk.raw("488d6424809c50")  # Preserve red zone, flags and RAX.
            thunk.rel("488b05", iat[flag])
            thunk.raw("80380074020f0b589d488da42480000000")
            replay(elf, thunk, original)

        install(elf, stock, emit)

    declaration(0x0394A7EF, "e8cce7ffff", _BLURRED, 0x0299341A, 0x0394A8E9)
    retire(0x064B31E0, "488905d1bda505", _BLURRED_RETIRE)
    retire(0x0629563E, "4c893d6b99c705", _BLURRED_RETIRE)
    for elf, stock in (
        (0x0384DB3B, "0fb7057a146c08"),
        (0x0384E063, "0fb705520f6c08"),
        (0x0384E52C, "0fb705890a6c08"),
        (0x0384EBE6, "0fb705cf036c08"),
        (0x0384F6C0, "0fb705f5f86b08"),
    ):
        guard(elf, stock, _BLURRED_ACTIVE)

    # Keep the original file/parser and TXD dictionary producer before this.
    declaration(0x02992F99, "e82260fb00", _HEAT, 0x02993436, 0x02993076)
    retire(0x064B3352, "488b3d17aaa505", _HEAT_RETIRE)
    for elf, stock in (
        (0x0383ADF2, "0fb735b12e6d08"),
        (0x0383B33C, "0fb70569296d08"),
        (0x0383B68B, "0fb7051c266d08"),
        (0x0383B699, "0fb7050e266d08"),
        (0x0383AFE8, "488b05b12c6d08"),
        (0x0383B38E, "488b050b296d08"),
        (0x0383B75A, "488b053f256d08"),
        (0x0383BE4D, "e80eeabe02"),
        (0x0383BE9B, "e8c0e9be02"),
    ):
        guard(elf, stock, _HEAT_ACTIVE)
