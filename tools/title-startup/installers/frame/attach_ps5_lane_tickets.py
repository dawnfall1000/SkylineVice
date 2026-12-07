"""One owner of 0158DA20. The native arm requires a one-shot engine admission."""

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

EXPORTS = (b"skylinevice_lane_ticket_enter",)
WINDOW = (sym("CmdRecordersWindowsAnchor3"), "554889e54157")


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
