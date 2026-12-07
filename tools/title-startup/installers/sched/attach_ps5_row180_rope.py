"""Checked rope and cable startup recipe cuts for mode-two row 180."""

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

_PREPARE = b"skylinevice_prepare_row180_rope"
EXPORTS = (_PREPARE,)


def install_row180_rope(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {"prepare": export_iat_rva(_PREPARE)}

    def install(site, stock, rejoin, *, rope):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), stock, iats)
        thunk.image()
        thunk.emit(b"\xbe" + struct.pack("<I", site))  # ELF lookup site
        thunk.emit("4489f2" if rope else "31d2")  # EDX = latched group for rope
        thunk.emit("4c89e14c8b4588")  # RCX = R12 state, R8 = original attachment
        thunk.call("prepare")
        thunk.emit("83f801")
        thunk.rel("0f82", "stock")
        thunk.rel("0f85", "reject")
        thunk.restore()
        if rope:
            thunk.emit("4c897580")  # 0642EA48 latched group, read by 0642EB49.
        thunk.resume(rejoin)
        thunk.at("stock")
        thunk.restore()
        thunk.replay(1, 5)
        code = thunk.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    # Rejoin at the stock free of R12. The replaced recipe array never
    # exists on the native arm. All earlier allocation failures stay live.
    install(sym("Row180RopeRow180RopeAnchor1"), "e895a551fd", sym("Row180RopeRow180RopeSite2"), rope=True)
    install(sym("Row180RopeRow180RopeAnchor3"), "e8b8a251fd", sym("Row180RopeRow180RopeSite4"), rope=False)
