"""Checked declaration, CPU recipes and first-use guards for average luminance."""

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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_startup_avg_luminance",
    "publish": b"skylinevice_publish_startup_avg_luminance",
    "retire": b"skylinevice_retire_startup_avg_luminance",
    "native": b"skylinevice_startup_avg_luminance_native",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row179_avg_luminance(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(site, stock, emit):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), stock, iats)
        emit(thunk)
        patch = thunk.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(patch)

    def publish(thunk, symbol):
        thunk.emit("4889de")  # RSI = original RBX receiver
        thunk.image()
        thunk.call(symbol)
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.rel("0f82", "stock")
        thunk.restore()

    def declaration(thunk):
        publish(thunk, "prepare")
        thunk.rel("e8", _pe(0x01C9CC60))
        thunk.emit("ff88000c0000")  # 02993C57 scope decrement
        thunk.resume(0x02993EA4)
        thunk.at("stock")
        thunk.restore()
        # Preserve the title return address observed by the required lookup.
        thunk.emit("50")
        thunk.rel("488d05", _pe(0x02993C4B))
        thunk.emit("48870424")
        thunk.rel("e9", _pe(0x03948FC0))

    def configurations(thunk):
        publish(thunk, "publish")
        thunk.rel("488b0d", _pe(0x0A3E9FA8))  # 062B0424 stack-cookie pointer
        thunk.resume(0x062B0432)
        thunk.at("stock")
        thunk.restore()
        thunk.replay(3, 7)

    def retire(thunk):
        thunk.image()
        thunk.call("retire")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.restore()
        thunk.replay(3, 11)

    install(0x02993C46, "e87553fb00", declaration)
    install(0x062B0278, "488b0569efc505", configurations)
    install(0x03866006, "48c705a7d7690800000000", retire)

    def guard(thunk):
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    # Each selected load of the legacy receiver+90 pointer is followed by
    # pass binding or a direct technique table dereference.
    for site, stock in (
        (0x000F248F, "488b3d2213e10b"),
        (0x000F2913, "488b3d9e0ee10b"),
        (0x000F3623, "4c8b2d8e01e10b"),
        (0x000F4227, "488b1d8af5e00b"),
        (0x000F7133, "4c8b357ec6e00b"),
        (0x000F76C3, "4c8b35eec0e00b"),
        (0x000F7CA5, "4c8b3d0cbbe00b"),
        (0x000F8273, "4c8b353eb5e00b"),
        (0x000F8828, "4c8b2d89afe00b"),
        (0x000F8D88, "488b1d29aae00b"),
        (0x000FAEC2, "4c8b35ef88e00b"),
        (0x031805F0, "488b1dc131d808"),
        (0x03840B3A, "488b3d772c6c08"),
        (0x03856E71, "4c8b3540c96a08"),
        (0x03858910, "4c8b35a1ae6a08"),
        (0x062B0858, "488b1d592fc505"),
        (0x062B0A6D, "488b1d442dc505"),
    ):
        install(site, stock, guard)
