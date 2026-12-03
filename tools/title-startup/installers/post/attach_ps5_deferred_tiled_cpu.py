"""Checked fixed-state and CPU-warmup hooks for the deferred_tiled prefix."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "fixed": b"skylinevice_capture_deferred_tiled_fixed",
    "publish": b"skylinevice_publish_deferred_tiled_cpu",
    "recipes": b"skylinevice_prepare_deferred_tiled_recipes",
    "guard": b"skylinevice_guard_deferred_tiled_consumer",
    "retire": b"skylinevice_retire_deferred_tiled_cpu",
}
EXPORTS = tuple(_SYMBOLS.values())

_FIXED_CALLS = (
    (0x0394C25B, "e810825eff"),
    (0x0394C2A1, "e8ba945eff"),
    (0x0394C2D1, "e88a945eff"),
    (0x0394C326, "e845815eff"),
    (0x0394C366, "e8f5935eff"),
    (0x0394C3A9, "e80211a1fd"),
)

# Direct shader table selections and PSO binds in the admitted render paths.
# 062FA06D only borrows the address of the original CPU field.
_BINDINGS = (
    (0x02E3A7B5, "4c8b0dcc525b08"),
    (0x0315E59A, "488b1de7142908"),
    (0x0315F0B7, "488b1dca092908"),
    (0x0315F0DF, "488b1da2092908"),
    (0x0315FC28, "488b0559fe2808"),
    (0x0315FEFD, "488b0584fb2808"),
    (0x036A1745, "488b053ce3d407"),
    (0x062F8BD6, "488b05ab6e0f05"),
    (0x062F8E55, "488b052c6c0f05"),
    (0x062F91B4, "488b35a56a0f05"),
    (0x062F9B83, "488b05fe5e0f05"),
    (0x062FA67D, "488b0504540f05"),
    (0x062FA9A4, "488b05dd500f05"),
    (0x062FB8A3, "488b05de410f05"),
    (0x062FCF77, "488d0de22c0f05"),
    (0x063355AA, "4c8b15d7a40b05"),
)


def install_deferred_tiled_cpu(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(site, stock, symbol, arguments=b"", *, replay=(3, 7), rejoin=None):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), stock, iats)
        thunk.emit(arguments)
        thunk.image()
        thunk.call(symbol)
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        if rejoin is not None:
            thunk.rel("0f82", "stock")
            thunk.restore()
            thunk.resume(rejoin)
            thunk.at("stock")
        thunk.restore()
        thunk.replay(*replay)
        code = thunk.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    for index, (site, stock) in enumerate(_FIXED_CALLS):
        # RSI=descriptor number, RDX=the original RDI descriptor address.
        args = bytes.fromhex("4889fabe") + struct.pack("<I", index)
        install(site, stock, "fixed", args, replay=(1, 5))

    # Capture the stock results, then replay JBE with its original flags.
    # The array and graph reserve calls remain separate and unmodified.
    install(0x0394C482, "0f86ca010000", "publish", replay=(2, 6))

    # Native mounted effect never publishes a fake stock pass table.
    # Keep the 0252A780 prologue, stack canary and teardown.
    install(0x0252A7AC, "488b15d552ec08", "recipes", rejoin=0x0252A9FB)

    for site, stock in _BINDINGS:
        install(site, stock, "guard", b"\xbe" + struct.pack("<I", site))

    # The original renderer shutdown precedes release of the older deferred
    # recipe owner and its resource tables.
    install(0x064DCEE0, "488b3df1bf1005", "retire")
