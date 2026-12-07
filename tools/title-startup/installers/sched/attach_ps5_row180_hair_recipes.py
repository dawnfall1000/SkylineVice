"""Byte-checked row 180 hair-only declaration and CPU recipe cuts."""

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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "first_declaration": b"skylinevice_prepare_row180_hair_first_declaration",
    "first_recipes": b"skylinevice_prepare_row180_hair_first_recipes",
    "second": b"skylinevice_prepare_row180_hair_second",

}
EXPORTS = tuple(_SYMBOLS.values())


def _original_call(t, target):
    # The patch entered with JMP. Reconstruct the original return word while
    # preserving incoming RAX, flags, and stack arguments exactly.
    t.emit("50")
    t.rel("488d05", t.site + 5)
    t.emit("48870424")
    t.rel("e9", _pe(target))


def _bridge(t, key, continuation, original_call=None, success=None):
    t.image()
    t.call(key)
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()
    if success is not None:
        success(t)
    t.resume(continuation)
    t.at("stock")
    t.restore()
    if original_call is None:
        t.replay()
    else:
        _original_call(t, original_call)


def _first_live_ins(t):
    # D1AF clears R12D; AX carries the last binding into its original D273
    # store. Preserve the state-descriptor intern call at D2B8 and D2EC store.
    t.emit("4531e4")
    t.rel("668b05", _pe(sym("Row180HairRecipesFirstLiveInsGlobal1")))


def _second_live_ins(t):
    # Both original technique-count arms load the cookie pointer into R12.
    # The discarded prewarm result in RAX has no continuation consumer.
    t.rel("4c8b25", _pe(sym("PrimTextureviewGuardSlot")))


def install_row180_hair_recipes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append both banks; the SMH installer owns the registry frontier."""
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    specs = (
        (sym("Row180HairRecipesSpecsAnchor3"), "e8c5bf4cfd", lambda t: _bridge(
            t, "first_declaration", sym("Row180HairRecipesRow180HairRecipesAnchor6"), sym("RequireRetailRegisteredShaderEffect"), _first_live_ins)),
        (sym("Row180HairRecipesSpecsAnchor4"), "488bb1680c0000", lambda t: _bridge(
            t, "first_recipes", sym("Row180HairRecipesRow180HairRecipesAnchor7"))),
        (sym("Row180HairRecipesSpecsAnchor5"), "e80ab14cfd", lambda t: _bridge(
            t, "second", sym("Row180HairRecipesRow180HairRecipesAnchor8"), sym("RequireRetailRegisteredShaderEffect"), _second_live_ins)),

    )
    # Check all cuts and native continuations before changing the image.
    for elf, stock in (*((site, stock) for site, stock, _ in specs),
                       (sym("Row180HairRecipesRow180HairRecipesAnchor6"), "c5fb1205806a8103"),
                       (sym("Row180HairRecipesRow180HairRecipesAnchor7"), "488d3d26587e0331f6"),
                       (sym("Row180HairRecipesRow180HairRecipesAnchor8"), "bff98b2283")):
        expected = bytes.fromhex(stock)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 hair instructions at PE {_pe(elf):#x}")

    base = scene_code_rva + len(scene_code)
    fragment = bytearray()
    pending = []
    for elf, stock, build in specs:
        address = base + len(fragment)
        thunk = _Thunk(address, _pe(elf), stock, iats)
        build(thunk)
        fragment.extend(thunk.finish())
        pending.append((_pe(elf), stock, address, b"\xe9"))
    for args in pending:
        app_retarget(*args)
    scene_code.extend(fragment)
