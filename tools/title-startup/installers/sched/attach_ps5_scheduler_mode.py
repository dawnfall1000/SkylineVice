"""Validate the actual pending scheduler request without replacing its stock dispatch."""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.symbols import sym

EXPORT = b"skylinevice_validate_dispatched_scheduler_request"
SITE = sym("ValidateRetailPendingModeDispatch")
FRAME_RETURN = sym("ResumeRetailFrameAfterStockScheduler")
ORIGINAL = "418a8659a2080084c0"  # mov al,[r14+8a259h]; test al,al
# This address is the frame-constants continuation after the arena installs
# its GS-based guest TLS read. The return address itself remains unchanged.
FRAME_RETURN_BYTES = "65488b042558000000"


def build_thunk(base, iat):
    t = _Thunk(base, _pe(SITE), ORIGINAL, {"validate": iat})
    # The scheduler wrapper tail-jumps; only 0318CAC0 supplies this return.
    # Other vtable invocations use the original mov/test without native policy.
    t.rel("4c8d1d", _pe(FRAME_RETURN))   # lea r11,[return]
    t.emit("4c395d08")                  # cmp [rbp+8],r11
    t.rel("0f85", "stock")
    t.emit(ORIGINAL[:-4])                # load exactly once after the stock exchange
    t.keep_result(low_byte=True)         # keep original upper RAX and latched AL
    t.emit("0fb6f0")                    # movzx esi,al (second SysV argument)
    t.image()
    t.call("validate")
    t.emit("84c0")
    t.rel("0f84", "reject")
    t.restore()
    t.emit("84c0")                      # recreate the stock flags from the latched byte
    t.resume()
    t.at("stock")
    t.restore()
    t.replay()
    return t


def install(scene_code, scene_code_rva, iat, read_bytes, retarget):
    expected = bytes.fromhex(FRAME_RETURN_BYTES)
    if read_bytes(_pe(FRAME_RETURN), len(expected)) != expected:
        raise ValueError(f"Unexpected stock scheduler return at ELF {FRAME_RETURN:08X}")
    thunk = build_thunk(scene_code_rva + len(scene_code), iat)
    code = thunk.finish()
    retarget(_pe(SITE), ORIGINAL, thunk.base, b"\xe9")
    scene_code.extend(code)
