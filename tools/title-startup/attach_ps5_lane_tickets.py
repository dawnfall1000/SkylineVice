"""One owner of 0158DA20. The native arm requires a one-shot engine admission."""

from attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_lane_ticket_enter",)
WINDOW = (0x0158DA20, "554889e54157")


def emit_entry(base, iat):
    elf, original = WINDOW
    t = _Thunk(base, _pe(elf), original, {"enter": iat})
    # RSI = saved GPR frame. It includes the untouched call return and arg 7.
    t.emit("488bb42400020000")
    t.image()
    t.call("enter")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()  # bridge wrote logical RAX to the spill, not to the receipt cell
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def install_lane_tickets(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    elf, original = WINDOW
    expected = bytes.fromhex(original)
    if read_bytes(_pe(elf), len(expected)) != expected:
        raise ValueError(f"Unexpected lane-ticket entry bytes at ELF {elf:#x}; transfer the old guard first")
    base = scene_code_rva + len(scene_code)
    scene_code.extend(emit_entry(base, export_iat_rva(EXPORTS[0])))
    app_retarget(_pe(elf), original, base, b"\xe9")
