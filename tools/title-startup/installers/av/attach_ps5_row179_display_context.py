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


from installers.symbols import sym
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
    install(sym("PublishRetailC62DisplayContextBank"), "488d45a066b90100", "publish", "8bb568ffffff4489ea")

    for site, stock, slot in (
        (sym("Row179DisplayContextRow179DisplayContextAnchor2"), "488b152454de08", sym("RetailRow179C62DisplayRootBank")),
        (sym("Row179DisplayContextRow179DisplayContextAnchor4"), "4c8b35fd56de08", sym("Row179DisplayContextRow179DisplayContextGlobal5")),
        (sym("Row179DisplayContextRow179DisplayContextAnchor6"), "488b1d265ade08", sym("Row179DisplayContextRow179DisplayContextGlobal7")),
        (sym("Row179DisplayContextRow179DisplayContextAnchor8"), "488b151e4bde08", sym("Row179DisplayContextRow179DisplayContextGlobal9")),
        (sym("Row179DisplayContextRow179DisplayContextAnchor10"), "488b1d9459de08", sym("Row179DisplayContextRow179DisplayContextGlobal11")),
        (sym("Row179DisplayContextRow179DisplayContextAnchor12"), "488b058f4bde08", sym("Row179DisplayContextRow179DisplayContextGlobal13")),
        (sym("ReadRetailC62DisplayFirstSampledAlias"), "488b1d8056de08", sym("Row179DisplayContextRow179DisplayContextGlobal15")),
        (sym("Row179DisplayContextRow179DisplayContextAnchor16"), "488b1d0b56de08", sym("Row179DisplayContextRow179DisplayContextGlobal17")),
        (sym("Row179DisplayContextRow179DisplayContextAnchor18"), "488b1da6b3de08", sym("Row179DisplayContextRow179DisplayContextGlobal19")),
    ):
        install(site, stock, "guard", b"\xbe" + struct.pack("<I", slot), (3, 7))

    # Original alias release at 064B36D7..37E6 precedes root release.
    for index, (site, stock) in enumerate((
        (sym("RetireRetailC62FirstDisplayRoot"), "488b1dd8891706"),
        (sym("Row179DisplayContextRow179DisplayContextAnchor22"), "488b1d48891706"),
        (sym("Row179DisplayContextRow179DisplayContextAnchor23"), "488b1ddf881706"),
        (sym("Row179DisplayContextRow179DisplayContextAnchor24"), "488b1d76881706"),
        (sym("Row179DisplayContextRow179DisplayContextAnchor25"), "488b1d0d881706"),
        (sym("Row179DisplayContextRow179DisplayContextAnchor26"), "488b1da4871706"),
    )):
        slot = sym("RetailRow179C62DisplayRootBank") + index * 8
        install(site, stock, "retire", b"\xbe" + struct.pack("<I", slot), (3, 7))
