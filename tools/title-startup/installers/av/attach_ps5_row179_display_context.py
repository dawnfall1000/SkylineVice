"""Checked hooks for the six C62 context roots and three stock aliases."""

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
    "publish": b"skylinevice_publish_display_context",
    "guard": b"skylinevice_guard_display_context_use",
    "retire": b"skylinevice_retire_display_context_root",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row179_display_context(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(elf, stock, symbol, arguments, relocation=None):
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(elf), stock, iats)
        t.emit(arguments)
        t.image()
        t.call(symbol)
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(*(relocation or ()))
        code = t.finish()
        app_retarget(_pe(elf), stock, base, b"\xe9")
        scene_code.extend(code)

    # The unchanged call at 03FD0D08 has returned. R13D held ESI (height)
    # at that call and the original width was loaded from [RBP-98h].
    install(0x03FD0D0D, "488d45a066b90100", "publish", "8bb568ffffff4489ea")

    for site, stock, slot in (
        (0x03846DA5, "488b152454de08", 0x0C62C1D0),
        (0x03846AD4, "4c8b35fd56de08", 0x0C62C1D8),
        (0x038467B3, "488b1d265ade08", 0x0C62C1E0),
        (0x038476C3, "488b151e4bde08", 0x0C62C1E8),
        (0x03846855, "488b1d9459de08", 0x0C62C1F0),
        (0x03847662, "488b058f4bde08", 0x0C62C1F8),
        (0x03846B79, "488b1d8056de08", 0x0C62C200),
        (0x03846BF6, "488b1d0b56de08", 0x0C62C208),
        (0x03840E63, "488b1da6b3de08", 0x0C62C210),
    ):
        install(site, stock, "guard", b"\xbe" + struct.pack("<I", slot), (3, 7))

    # Original alias release at 064B36D7..37E6 precedes root release.
    for index, (site, stock) in enumerate((
        (0x064B37F1, "488b1dd8891706"),
        (0x064B3889, "488b1d48891706"),
        (0x064B38FA, "488b1ddf881706"),
        (0x064B396B, "488b1d76881706"),
        (0x064B39DC, "488b1d0d881706"),
        (0x064B3A4D, "488b1da4871706"),
    )):
        slot = 0x0C62C1D0 + index * 8
        install(site, stock, "retire", b"\xbe" + struct.pack("<I", slot), (3, 7))
