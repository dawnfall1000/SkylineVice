"""Attach the original two-selector deferred_tiled lookup prefix."""

from attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_startup_deferred_tiled"
EXPORTS = (_PREPARE,)


def install_deferred_tiled(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    site = 0x0394BF58
    rejoin = 0x0394BFCA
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
    thunk.rel("e9", _pe(0x03948FC0))
    app_retarget(_pe(site), original, thunk.base, b"\xe9")
    scene_code.extend(thunk.finish())
