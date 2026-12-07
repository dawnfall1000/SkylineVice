"""Attach the original two-selector deferred_tiled lookup prefix."""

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

_PREPARE = b"skylinevice_prepare_startup_deferred_tiled"
EXPORTS = (_PREPARE,)


def install_deferred_tiled(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    site = sym("DeferredTiledSite")
    rejoin = sym("DeferredTiledRejoin")
    original = "e863d0ffff"
    if read_bytes(_pe(rejoin), 5) != bytes.fromhex("e811ee04ff"):
        raise ValueError(f"Unexpected deferred_tiled continuation at ELF {rejoin:#x}")
    thunk = _Thunk(scene_code_rva + len(scene_code), _pe(site), original,
                   {"prepare": export_iat_rva(_PREPARE)})
    thunk.image()
    thunk.call("prepare")
    thunk.emit("83f801")
    thunk.rel("0f87", "reject")
    thunk.rel("0f82", "stock")
    thunk.restore()
    thunk.emit("bfacbdb59e31f631db")  # First stock semantic key, class 0, and EBX = 0.
    thunk.resume(rejoin)
    thunk.at("stock")
    thunk.restore()
    thunk.emit("50")
    thunk.rel("488d05", _pe(site + 5))
    thunk.emit("48870424")
    thunk.rel("e9", _pe(sym("RequireRetailRegisteredShaderEffect")))
    app_retarget(_pe(site), original, thunk.base, b"\xe9")
    scene_code.extend(thunk.finish())
