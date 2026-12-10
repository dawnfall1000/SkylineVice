"""Checked mounted vehicle declarations and selected compute guards."""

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
    "prepare": b"skylinevice_prepare_row180_vehicle_effect",
    "native": b"skylinevice_row180_vehicle_effect_native",
    "reset": b"skylinevice_reset_row180_vehicle_tint",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row180_vehicle_effects(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_bytes):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    code = bytearray()
    patches = []

    def install(site, stock, emit):
        if read_bytes(_pe(site), len(bytes.fromhex(stock))) != bytes.fromhex(stock):
            raise ValueError(f"Unexpected row 180 vehicle instructions at ELF {site:#x}")
        base = scene_code_rva + len(scene_code) + len(code)
        thunk = _Thunk(base, _pe(site), stock, iats)
        emit(thunk)
        code.extend(thunk.finish())
        patches.append((_pe(site), stock, base, b"\xe9"))

    def declare(site, stock, index, continuation):
        def emit(thunk):
            thunk.emit(b"\xbe" + struct.pack("<I", index))
            thunk.image()
            thunk.call("prepare")
            thunk.emit("83f801")
            thunk.rel("0f82", "stock")
            thunk.rel("0f85", "reject")
            thunk.restore()
            thunk.resume(continuation)
            thunk.at("stock")
            thunk.restore()
            # Keep the original assertion/optional pointer behavior and return.
            thunk.emit("50")
            thunk.rel("488d05", _pe(site + 5))
            thunk.emit("48870424")
            thunk.rel("e9", _pe(sym("RequireRetailRegisteredShaderEffect")))

        install(site, stock, emit)

    def guard(site, stock, mask):
        def emit(thunk):
            thunk.test_mask("native", mask)
            thunk.rel("0f85", "reject")
            thunk.restore()
            thunk.replay(3, 8)

        install(site, stock, emit)

    def reset(thunk):
        thunk.image()
        thunk.call("reset")
        thunk.emit("83f802")
        thunk.rel("0f83", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    declare(sym("Row180VehicleEffectsRow180VehicleEffectsAnchor1"), "e8b70f47fd", 0, sym("Row180VehicleEffectsRow180VehicleEffectsSite2"))
    declare(sym("Row180VehicleEffectsRow180VehicleEffectsAnchor3"), "e8140d47fd", 1, sym("Row180VehicleEffectsRow180VehicleEffectsSite4"))
    # Original selected count branches precede all three guards.
    guard(sym("Row180VehicleEffectsRow180VehicleEffectsAnchor5"), "48833d6ea4470300", 1)
    guard(sym("Row180VehicleEffectsRow180VehicleEffectsAnchor6"), "48833dd39e470300", 1)
    # r371: the tint guard at 000B563F died with the 000B55E0 entry cut (attach_ps5_c25_frame.py).
    install(sym("Row180VehicleEffectsRow180VehicleEffectsAnchor8"), "488905c3571106", reset)

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
