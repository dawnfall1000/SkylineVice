"""Original-byte hooks for the deferred lighting frame targets."""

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
    "publish": b"skylinevice_publish_deferred_frame_targets",
    "guard": b"skylinevice_guard_deferred_frame_target",
    "retire": b"skylinevice_retire_deferred_frame_target",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_deferred_frame_targets(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(site, stock, symbol, arguments, relocation=()):
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(site), stock, iats)
        t.emit(arguments)
        t.image()
        t.call(symbol)
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(*relocation)
        code = t.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    # The source helpers have resolved the actual selected context dimensions at
    # RBP-6Eh. All stock conditional outputs have been published at this cut.
    install(0x0386B19A, "498b0424483b45d8", "publish", "488d7592")

    for site, stock, slot in (
        (0x064DD462, "488b3d57d72107", 0x0D6FABC0),
        (0x064DD4DC, "488b3de5d62107", 0x0D6FABC8),
        (0x064DD556, "488b3d73d62107", 0x0D6FABD0),
        (0x064DD5D0, "488b3d01d62107", 0x0D6FABD8),
        (0x064DD64A, "488b3d8fd52107", 0x0D6FABE0),
        (0x064DD6C4, "488b3d1dd52107", 0x0D6FABE8),
        (0x064DD7C3, "488b3d16262207", 0x0D6FFDE0),
        (0x064DD83D, "488b3da4252207", 0x0D6FFDE8),
    ):
        install(site, stock, "retire", b"\xbe" + struct.pack("<I", slot), (3, 7))

    # Actual packet preparation and backing tracking. The stock CPU format
    # recipe at 0253192B is unaffected.
    for site, stock, slot in (
        (0x011E1F8B, "488b054e8c510c", 0x0D6FABE0),  # Eighth color attachment.
        (0x0120C174, "488b1d65ea4e0c", 0x0D6FABE0),  # Single-color motion draw.
        (0x03839CAD, "488b052c0fec09", 0x0D6FABE0),  # TAA utilities source.
        (0x03842134, "488b15a58aeb09", 0x0D6FABE0),  # Temporal reconstruction input.
        (0x011E9A88, "488b05f996d10a", 0),
        (0x0633B2E8, "4c8b05a17ebc05", 0),
        (0x0092A484, "488b353507dd0c", 0x0D6FABC0),
        (0x0092A4CD, "488b351407dd0c", 0x0D6FABE8),
        (0x0092A509, "488b05d058dd0c", 0x0D6FFDE0),
        (0x011EB513, "488b0da648510c", 0),
        (0x036B46B8, "488b05e9ea8408", 0x0BF031A8),
        (0x0642B1AB, "488b05ee7fad05", 0x0BF031A0),
    ):
        install(site, stock, "guard", b"\xbe" + struct.pack("<I", slot), (3, 7))
