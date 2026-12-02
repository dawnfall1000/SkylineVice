"""Stock-checked late DepthOfField recipe callback."""

from attach_ps5_row181_mirror import _Thunk
from attach_ps5_txd_views import _RESTORE, _SAVE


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
    thunk.rel("e9", 0x02524DEE + _PE)
    thunk.bind([stock])
    thunk.code.extend(_RESTORE)
    thunk.rel("0fb705", 0x0E7693F0 + _PE)
    thunk.rel("e9", 0x02524713 + _PE)
    app_retarget(0x0252470C + _PE, "0fb705dd4c240c", thunk.base, b"\xe9")
    scene_code.extend(thunk.code)
