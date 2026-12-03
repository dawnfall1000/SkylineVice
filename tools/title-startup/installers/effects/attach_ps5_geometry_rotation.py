"""Protect the mapped geometry arena at the two original rotation paths."""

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


_EXPORTS = {
    "rotation": b"skylinevice_check_geometry_rotation",
    "row": b"skylinevice_check_geometry_row_producer",
    "visibility": b"skylinevice_check_geometry_visibility",
}
EXPORTS = tuple(_EXPORTS.values())


def install_geometry_rotation(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_bytes):
    iats = {key: export_iat_rva(symbol) for key, symbol in _EXPORTS.items()}
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected geometry rotation bytes at ELF {site:#x}")

    # Keep the original callback/TLS checks and the occupied-row branch.
    check(0x064FE442, "4883b888fdffff007402cd41")
    check(0x001255D4, "48833c08000f840e010000")

    for site, original, relocate in (
        (0x08B25B3B, "0fb605e242b105", (3, 7)),
        (0x08B25C71, "e8dab34df7", (1, 5)),
        (0x064FE44E, "0fb605cfb91308", (3, 7)),
        (0x064FE57C, "b001860538b91308", (4, 8)),
        (0x001255DF, "41c6872421010001", ()),
        (0x0637AE57, "2b05333f0408", (2, 6)),
    ):
        check(site, original)
        entry = base + len(fragment)
        thunk = _Thunk(entry, _pe(site), original, iats)
        if site == 0x001255DF:
            # RSI = context, RDX = occupied row, RCX = row index.
            thunk.emit("4c89fe488b14084c89e1")
            key = "visibility"
        elif site == 0x0637AE57:
            # RSI = class-one CPU reservation before aggregate rebasing.
            thunk.emit("4889c6")
            key = "row"
        else:
            thunk.emit(b"\xbe" + struct.pack("<I", site))
            key = "rotation"
        thunk.image()
        thunk.call(key)
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        thunk.replay(*relocate)
        fragment.extend(thunk.finish())
        patches.append((_pe(site), original, entry, b"\xe9"))

    for args in patches:
        app_retarget(*args)
    scene_code.extend(fragment)
