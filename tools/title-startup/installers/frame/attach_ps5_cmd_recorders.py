"""Fail-closed boundaries for as-yet unlowered DCB and aggregate ACB work.

These are not command decoders. Existing ACB nonempty gates and the mode-zero
request guard remain in their current owners. See target/handoff-cmd-recorders.md.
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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_cmd_recorder_guard",)
# (ELF VA, full instructions, discriminator, setup of SysV args after image).
# DCB: RSI = 0, RDX = r10d (raw nonempty span gate).
# ACB ring entries: RSI = kind, RDX = edx (logical lane at the entry).
WINDOWS = (
    (0x000B46E5, "4c898578ffffff", 0, "4489d2"),
    (0x0158DA20, "554889e54157", 1, "89d2"),
    (0x012DADD0, "554889e54157", 2, "0fb6d2"),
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


def install_cmd_recorders(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, original, _, _ in WINDOWS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected command-recorder guard bytes at ELF {elf:#x}")
    iat = export_iat_rva(EXPORTS[0])
    for window in WINDOWS:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_guard(base, window, iat))
        app_retarget(_pe(window[0]), window[1], base, b"\xe9")
