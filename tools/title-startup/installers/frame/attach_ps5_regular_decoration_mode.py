"""Install the two regular decoration renderer-mode bridges."""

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
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE, _move


EXPORT = b"skylinevice_select_regular_decoration_mode"
EXPORTS = (EXPORT,)
_PE = 0x10000
_REGULAR_RETURN = sym("UnlockRetailDecorationBlendManager")
_CALLS = ((sym("EnterRetailDecorationSceneUpdateMode"), "e8471464fe"), (sym("LeaveRetailDecorationSceneUpdateMode"), "e800d863fe"))


def install_regular_decoration_mode(
    scene_code, scene_code_rva, export_iat_rva, app_retarget
):
    """Append byte-checked thunks alongside the independent dispatcher guards."""
    iat = export_iat_rva(EXPORT)
    for site, opcode in _CALLS:
        thunk = _Thunk(scene_code_rva + len(scene_code))
        thunk.code.extend(_SAVE)
        thunk.rel("488d05", _REGULAR_RETURN + _PE)
        thunk.raw("48394508")  # cmp [rbp+8],rax
        stock = [thunk.branch("0f85")]

        thunk.code.extend(_move("rdx", "rsi"))
        thunk.code.extend(_move("rsi", "rdi"))
        thunk.code.extend(_move("rcx", "r12"))
        thunk.rel("488d3d", 0)  # Mapped PE base.
        thunk.rel("ff15", iat)
        thunk.raw("85c0")
        stock.append(thunk.branch("0f84"))
        thunk.raw("83f801")
        success = thunk.branch("0f84")
        thunk.raw("0f0b")

        thunk.bind([success])
        thunk.code.extend(_RESTORE)
        thunk.rel("e9", site + _PE + 5)
        thunk.bind(stock)
        thunk.code.extend(_RESTORE)
        thunk.stock_call(site, bytes.fromhex(opcode))

        app_retarget(site + _PE, opcode, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
