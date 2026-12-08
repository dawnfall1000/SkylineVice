"""Reader fences of the 02522950 deferred lighting structured buffers (phase 2)."""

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

# Cut rework phase 2: the 02522979 window is gone. 02522950's two 025D58D0 roots (row-189
# post-shell owner) and 0135DB40 views run stock, and so does the 064DCE14 teardown. Only the
# reader fences below stay (recipe class 4: their stock continuation reaches the thread render
# context or an AGC import); each refuses only while a root holds a native buffer.
_SYMBOLS = {
    "guard": b"skylinevice_guard_deferred_lighting_buffer",
}
EXPORTS = tuple(_SYMBOLS.values())

# Root and alias consumers reached by the original render/resource selection.
# Mask 0 supplies the dynamic two-entry bank selector from EAX.
# Not fenced (no render-context or AGC reach found): 0021F937, 0021FE20, 00228A9F,
# 062CA593, 062F6DDF.
_USES = (
    (sym("DeferredLightingBuffersUsesAnchor4"), "488d0dd9facb0a", 0),
    (sym("DeferredLightingBuffersUsesAnchor5"), "488b1558ee3e0a", 1),
    (sym("DeferredLightingBuffersUsesAnchor6"), "488b15d06e3e0a", 1),
    (sym("DeferredLightingBuffersUsesAnchor7"), "488b05c486f407", 2),
    (sym("DeferredLightingBuffersUsesAnchor8"), "488b15be6bf407", 2),
    (sym("DeferredLightingBuffersUsesAnchor9"), "488b1503c1f307", 2),
    (sym("DeferredLightingBuffersUsesAnchor10"), "488b153baaf307", 2),
    (sym("DeferredLightingBuffersUsesAnchor11"), "488b05528bf307", 1),
    (sym("DeferredLightingBuffersUsesAnchor12"), "488b05f68af307", 2),
    (sym("DeferredLightingBuffersUsesAnchor13"), "488b15d389f307", 2),
    (sym("DeferredLightingBuffersUsesAnchor14"), "488b15efd6f207", 2),
    (sym("DeferredLightingBuffersUsesAnchor15"), "488b15c5cff207", 2),
    (sym("DeferredLightingBuffersUsesAnchor18"), "488b053a0b2f05", 1),
    (sym("DeferredLightingBuffersUsesAnchor19"), "488b15a1042d05", 2),
    (sym("DeferredLightingBuffersUsesAnchor20"), "488b15d4952c05", 2),
    (sym("DeferredLightingBuffersUsesAnchor21"), "488b158e2b2b05", 2),
    (sym("DeferredLightingBuffersUsesAnchor22"), "488b05bb452205", 1),
    (sym("DeferredLightingBuffersUsesAnchor23"), "488b0548452205", 2),
    (sym("DeferredLightingBuffersUsesAnchor24"), "488b15e3612105", 2),
    (sym("DeferredLightingBuffersUsesAnchor25"), "488b153f191705", 2),
)



def install_deferred_lighting_buffers(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(site, stock, symbol, arguments=b"", *, replay=(3, 7)):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), stock, iats)
        thunk.emit(arguments)
        thunk.image()
        thunk.call(symbol)
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.restore()
        thunk.replay(*replay)
        code = thunk.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    for site, stock, mask in _USES:
        args = b"\xbe" + struct.pack("<I", site) + b"\xba" + struct.pack("<I", mask)
        if mask == 0:
            args += bytes.fromhex("89c1")
        install(site, stock, "guard", args)
