"""Fence two unported operations at the retail regular-frame CPU wrapper."""

from attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_guard_agcdirect_wrapper",)
WEAK = (0x01A1E52E, "48833d8ab79c08000f858d000000")
CLEANUP = (0x01A1E57A, "488b3d6ff45609")
WINDOWS = (WEAK, CLEANUP)


def emit_guard(base, window, iat):
    elf, original = window
    t = _Thunk(base, _pe(elf), original, {"guard": iat})
    if window == WEAK:
        # Evaluate stock CMP exactly once; save its result on the taken arm.
        save = bytes(t.code)
        t.code.clear()
        t.rel("48833d", _pe(0x0A3E9CC0) - 1)
        t.emit("00")
        t.rel("0f84", _pe(0x01A1E53C))
        t.emit(save)
    t.image()
    t.call("guard")
    t.emit("84c0")
    t.rel("0f84", "reject")
    t.restore()
    if window == WEAK:
        t.resume(0x01A1E5C9)
    else:
        # Bit test and scheduler-enable store already ran. Replay the first
        # load only; leave both original CALLs and their original return PCs.
        t.replay(3, 7)
    return t.finish()


def install_prim_agcdirect(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, original in WINDOWS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected agcdirect wrapper bytes at ELF {elf:#x}")
    iat = export_iat_rva(EXPORTS[0])
    for window in WINDOWS:
        elf, original = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_guard(base, window, iat))
        app_retarget(_pe(elf), original, base, b"\xe9")
