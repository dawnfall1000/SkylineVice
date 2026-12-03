"""Checked publication, cleanup and first native-use guards for the direct suffix."""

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
    "publish": b"skylinevice_publish_display_direct_suffix",
    "retire": b"skylinevice_retire_display_direct_suffix",
    "guard": b"skylinevice_guard_display_direct_suffix",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row179_display_direct_suffix(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(elf, stock, symbol, arguments=b"", relocation=(1, 5)):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(elf), stock, iats)
        thunk.emit(arguments)
        thunk.image()
        thunk.call(symbol)
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.restore()
        thunk.replay(*relocation)
        code = thunk.finish()
        app_retarget(_pe(elf), stock, base, b"\xe9")
        scene_code.extend(code)

    # RSI=original caller, RDX=live RBP-0xC0 dimensions. The five 0386A690
    # factories and all view stores/conditional release already ran.
    install(0x03FD1707, "8a05a7a47e0a", "publish", "488b7508488d9540ffffff", (2, 6))
    # Before the first owned view release. Replay all original cleanup.
    install(0x062B4A32, "488b1dffa6c505", "retire", relocation=(3, 7))

    def guard(site, stock, slot, relocation=(1, 5)):
        args = b"\xbe" + struct.pack("<I", slot) + b"\xba" + struct.pack("<I", site)
        install(site, stock, "guard", args, relocation)

    # Actual stock render binds after the original size, residency and selection
    # checks. The recipe/dimension-only reads keep their original headers.
    for site, stock, slot in (
        (0x0384AF6C, "e81f499ffc", 0x0BF0F130),
        (0x0384B191, "e8fa469ffc", 0x0BF0F138),
        (0x0384B5FD, "e88e429ffc", 0x0BF0F130),
        (0x0384B6C0, "e80b039afd", 0x0BF0F140),
        (0x0385396C, "e85f8099fd", 0x0BF0F130),
        (0x0384C4F4, "e847f899fd", 0x0CD26080),
        (0x0816804D, "e8ee3c08f9", 0x0CD4E240),
        (0x0816A805, "e8361508f9", 0x0CD4E240),
        (0x0816A883, "e8b81408f9", 0x0CD4E240),
        (0x0816A1E2, "e8591b08f9", 0x0CD26088),
        (0x0816A247, "e8f41a08f9", 0x0CD26088),
        (0x0816AAE8, "e8136813fe", 0x0CD4E248),
    ):
        guard(site, stock, slot)

    # This alternative renderer branch copies the selected color-view record
    # into the next stock effect call. Keep the optional-null branch stock.
    guard(0x0384CA1C, "c5f8108c24a0020000", 0x0BF0F210, ())
