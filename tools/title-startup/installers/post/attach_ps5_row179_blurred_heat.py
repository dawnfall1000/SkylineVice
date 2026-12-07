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


from installers.symbols import sym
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
            thunk.rel("488d05", sym("ResumeRetailRow179AfterBlurredEdgesFamily") + _PE)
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
            thunk.rel("e8", sym("ArenaAttachSite1238") + _PE)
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

    declaration(sym("RequireRetailBlurredEdgesEffect"), "e8cce7ffff", _BLURRED, sym("Row179BlurredHeatRow179BlurredHeatSite2"), sym("Row179BlurredHeatRow179BlurredHeatSite3"))
    retire(sym("Row179BlurredHeatRow179BlurredHeatAnchor4"), "488905d1bda505", _BLURRED_RETIRE)
    retire(sym("Row179BlurredHeatRow179BlurredHeatAnchor5"), "4c893d6b99c705", _BLURRED_RETIRE)
    for elf, stock in (
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor10"), "0fb7057a146c08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor11"), "0fb705520f6c08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor12"), "0fb705890a6c08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor13"), "0fb705cf036c08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor14"), "0fb705f5f86b08"),
    ):
        guard(elf, stock, _BLURRED_ACTIVE)

    # Keep the original file/parser and TXD dictionary producer before this.
    declaration(sym("Row179BlurredHeatRow179BlurredHeatAnchor6"), "e82260fb00", _HEAT, sym("Row179BlurredHeatRow179BlurredHeatSite7"), sym("Row179BlurredHeatRow179BlurredHeatSite8"))
    retire(sym("Row179BlurredHeatRow179BlurredHeatAnchor9"), "488b3d17aaa505", _HEAT_RETIRE)
    for elf, stock in (
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor15"), "0fb735b12e6d08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor16"), "0fb70569296d08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor17"), "0fb7051c266d08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor18"), "0fb7050e266d08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor19"), "488b05b12c6d08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor20"), "488b050b296d08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor21"), "488b053f256d08"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor22"), "e80eeabe02"),
        (sym("Row179BlurredHeatRow179BlurredHeatAnchor23"), "e8c0e9be02"),
    ):
        guard(elf, stock, _HEAT_ACTIVE)
