"""Stock-checked late DepthOfField recipe callback."""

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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PE = 0x10000
_PREPARE = b"skylinevice_prepare_depth_of_field_recipes"
EXPORTS = (_PREPARE,)


def install_row179_lens_recipes(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Keep the original callback dispatch and +0x128 readiness skip."""
    thunk = _Thunk(scene_code_rva + len(scene_code))
    thunk.code.extend(_SAVE)
    thunk.raw("4889fe")  # Original receiver in RDI becomes the second argument.
    thunk.rel("488d3d", 0)
    thunk.rel("ff15", export_iat_rva(_PREPARE))
    thunk.raw("85c0")
    stock = thunk.branch("0f84")
    thunk.raw("83f80174020f0b")
    thunk.code.extend(_RESTORE)
    # RCX still holds the stack-cookie owner loaded in the original prologue.
    thunk.rel("e9", sym("Row179LensRecipesRow179LensRecipesSite1") + _PE)
    thunk.bind([stock])
    thunk.code.extend(_RESTORE)
    thunk.rel("0fb705", sym("StartupColorMaskAllStateId") + _PE)
    thunk.rel("e9", sym("Row179LensRecipesRow179LensRecipesSite3") + _PE)
    app_retarget(sym("Row179LensRecipesRow179LensRecipesSite4") + _PE, "0fb705dd4c240c", thunk.base, b"\xe9")
    scene_code.extend(thunk.code)
