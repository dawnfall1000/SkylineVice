"""Checked rope and cable startup recipe cuts for mode-two row 180."""

import struct

from attach_ps5_row188_189 import _Thunk, _pe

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
    install(0x0642EA26, "e895a551fd", 0x0642EAD1, rope=True)
    install(0x0642ED03, "e8b8a251fd", 0x0642EDAB, rope=False)
