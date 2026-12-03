"""Checked device-storage hooks for the 02522950 deferred lighting warmup."""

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
    "prepare": b"skylinevice_prepare_deferred_lighting_buffers",
    "guard": b"skylinevice_guard_deferred_lighting_buffer",
    "retire": b"skylinevice_retire_deferred_lighting_buffers",
}
EXPORTS = tuple(_SYMBOLS.values())

# Root and alias consumers reached by the original render/resource selection.
# Mask 0 supplies the dynamic two-entry bank selector from EAX.
_USES = (
    (0x0021F937, "488b3592953c0b", 1),
    (0x0021FE20, "488b35b1903c0b", 2),
    (0x00228A9F, "488b1532043c0b", 2),
    (0x009293F0, "488d0dd9facb0a", 0),
    (0x011FA071, "488b1558ee3e0a", 1),
    (0x01201FF9, "488b15d06e3e0a", 1),
    (0x036A080D, "488b05c486f407", 2),
    (0x036A2313, "488b15be6bf407", 2),
    (0x036ACDCE, "488b1503c1f307", 2),
    (0x036AE496, "488b153baaf307", 2),
    (0x036B0377, "488b05528bf307", 1),
    (0x036B03DB, "488b05f68af307", 2),
    (0x036B04FE, "488b15d389f307", 2),
    (0x036BB7E2, "488b15efd6f207", 2),
    (0x036BBF0C, "488b15c5cff207", 2),
    (0x062CA593, "488b3536e93105", 1),
    (0x062F6DDF, "488b0dea202f05", 1),
    (0x062F838F, "488b053a0b2f05", 1),
    (0x06318A30, "488b15a1042d05", 2),
    (0x0631F8FD, "488b15d4952c05", 2),
    (0x06336343, "488b158e2b2b05", 2),
    (0x063C491E, "488b05bb452205", 1),
    (0x063C4999, "488b0548452205", 2),
    (0x063D2CEE, "488b15e3612105", 2),
    (0x06477592, "488b153f191705", 2),
)


def install_deferred_lighting_buffers(scene_code, scene_code_rva, export_iat_rva, app_retarget):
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
            thunk.emit("bffabc40a331f6")  # First original semantic hash, class 0.
            thunk.resume(rejoin)
            thunk.at("stock")
        thunk.restore()
        thunk.replay(*replay)
        code = thunk.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    # Preserve the title declaration publication at 02522972, then replace
    # only the two backing and view pairs. The original source is null.
    install(0x02522979, "4883ec0831c9", "prepare", "488b7508",
            replay=(), rejoin=0x02522A47)

    for site, stock, mask in _USES:
        args = b"\xbe" + struct.pack("<I", site) + b"\xba" + struct.pack("<I", mask)
        if mask == 0:
            args += bytes.fromhex("89c1")
        install(site, stock, "guard", args)

    # Shared shutdown begins with the explicit view at B5E8EE0. Keep the
    # stock releases and clears for any original owner.
    install(0x064DCE14, "4c8b35c5c01005", "retire")
