"""Shared graphics rollover/submit entries and aggregate ACB guards.

Intercept before closed-span traversal or any console allocation. An owned
native graphics prefix is recorded/submitted by the Rust frame owner.
"""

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

EXPORTS = (b"skylinevice_cmd_recorder_guard", b"skylinevice_command_span")
SPAN_ENTRIES = (
    (sym("RolloverRendererCommandContext"), "554889e54157"),
    (sym("SubmitRendererCommandSpan"), "554889e54157"),
)
# Unchanged ACB ring entries: RSI = kind, RDX = edx.
WINDOWS = (
    (sym("CmdRecordersWindowsAnchor3"), "554889e54157", 1, "89d2"),
    (sym("CmdRecordersWindowsAnchor4"), "554889e54157", 2, "0fb6d2"),
)


def emit_guard(base, window, iat):
    elf, original, kind, value = window
    t = _Thunk(base, _pe(elf), original, {"guard": iat})
    t.emit(f"be{kind:02x}000000" + value)
    t.image()
    t.call("guard")
    t.emit("85c0")  # Zero alone admits the original instructions.
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    return t.finish()


def emit_span(base, elf, original, iat):
    t = _Thunk(base, _pe(elf), original, {"span": iat})
    # Read the untouched original call stack via the saved pointer; _SAVE
    # pushes 9 words below the 0x80-byte guest red zone.
    t.emit("89f24889fe4c8b9c24000200004d8b83c8000000")
    t.emit(b"\xb9" + elf.to_bytes(4, "little"))
    t.image()
    t.call("span")
    t.emit("4883f8ff")  # u64::MAX: positive stock-device ownership
    t.rel("0f84", "stock")
    t.emit("4883f8fe")  # u64::MAX-1: typed native refusal
    t.rel("0f84", "reject")
    t.keep_result()
    t.restore()
    t.emit("c3")  # exact original return word, RAX = native lane-0 receipt
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def install_cmd_recorders(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, original in SPAN_ENTRIES:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected command-span entry bytes at ELF {elf:#x}")
    for elf, original, _, _ in WINDOWS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected command-recorder guard bytes at ELF {elf:#x}")
    iat = export_iat_rva(EXPORTS[0])
    for window in WINDOWS:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_guard(base, window, iat))
        app_retarget(_pe(window[0]), window[1], base, b"\xe9")
    span = export_iat_rva(EXPORTS[1])
    for elf, original in SPAN_ENTRIES:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_span(base, elf, original, span))
        app_retarget(_pe(elf), original, base, b"\xe9")
