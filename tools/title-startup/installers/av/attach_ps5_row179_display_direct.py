"""Checked hooks for the selected direct display roots of ELF 03FCFED0."""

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
    "publish": b"skylinevice_publish_display_direct_bank",
    "projectors": b"skylinevice_publish_display_projectors",
    "retire": b"skylinevice_retire_display_direct_bank",
    "guard": b"skylinevice_guard_display_direct_use",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row179_display_direct(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(elf, stock, symbol, arguments=b"", relocation=None):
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

    # First stage uses the original display dimensions. The second uses
    # dimensions read from the real context before any of the factories.
    install(0x03FD0CFE, "4489ee488bbd68ffffff", "publish",
            "488b75088b9568ffffff8b8d60ffffff4531c0")
    install(0x03FD1271, "c4c17a7f06", "projectors", "488b7508488d9558ffffff")
    install(0x03FD17E0, "488b01483b45d0", "publish",
            "488b75088b9558ffffff8b8d5cffffff41b801000000")
    install(0x062B4570, "554889e54157", "retire")

    def guard(site, stock, slot, relocation):
        arguments = b"\xbe" + struct.pack("<I", slot) + b"\xba" + struct.pack("<I", site)
        install(site, stock, "guard", arguments, relocation)

    # These branches enter stock frame binding. Earlier recipe construction
    # merely consumes logical root dimensions and format.
    for site, stock, slot in (
        (0x018E5508, "4c8b05319e620a", 0x0BF0F340),
        (0x038389C5, "488b157c676d08", 0x0BF0F148),
        (0x03840918, "4c8b3df1dd6c08", 0x0BF0E710),
        (0x038462E5, "488b156c8e6c08", 0x0BF0F158),
        (0x03847733, "488b0d9e7a6c08", 0x0BF0F1D8),
        (0x0384DA20, "488b0501186c08", 0x0BF0F228),
        (0x0384FB07, "488b051af76b08", 0x0BF0F228),
        (0x03856358, "488b05918d6b08", 0x0BF0F0F0),
    ):
        guard(site, stock, slot, (3, 7))

    # 062B3420 copies the title arrays first, then filters its five recipe
    # elements by weight and mode. Guard only the selected binding calls.
    for callee, sites, slots in (
        (0x062A0E40, (0x062B3627, 0x062B3BB8, 0x062B3C51, 0x062B3CE6), (0x0B3D1240,) * 4),
        (0x062A0F50, (0x062B3542, 0x062B3992, 0x062B3A01, 0x062B3A70, 0x062B3ADF), (0x0B3D1240,) * 5),
        (0x062A1300, (0x062B3773, 0x062B37CD, 0x062B3823, 0x062B387D, 0x062B38CF,
                      0x062B3912, 0x062B3BFC, 0x062B3C95, 0x062B3D27),
         tuple(0x0BF0F220 + 8 * level for level in (0, 1, 2, 3, 4, 0, 2, 3, 4))),
    ):
        for site, slot in zip(sites, slots, strict=True):
            stock = b"\xe8" + struct.pack("<i", callee - site - 5)
            guard(site, stock.hex(), slot, (1, 5))

    for site, stock, slot in (
        (0x03848042, "e849789ffc", 0x0BF0F1F0),
        (0x038526CB, "e870e7a402", 0x0B3D1240),
        (0x038527A0, "e8abe7a402", 0x0B3D1240),
        (0x03853104, "e8f7e1a402", 0x0BF0F2E0),
    ):
        guard(site, stock, slot, (1, 5))

    # Leave the following call's separately owned TelescopicSight guard in place.
    guard(0x03852722, "31c94531c0", 0x0B3D1240, None)
