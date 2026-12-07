"""Fence two unported operations at the retail regular-frame CPU wrapper."""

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

EXPORTS = (b"skylinevice_guard_agcdirect_wrapper", b"skylinevice_guard_agcdirect_cleanup")
WEAK = (sym("PrimAgcdirectWeakAnchor1"), "48833d8ab79c08000f858d000000")
CLEANUP = (sym("PrimAgcdirectCleanupAnchor2"), "488b3d6ff45609")
# Sibling load for the second call (01A1E58D). It sits at the 01A1E581 call's return PC.
CLEANUP2 = (sym("PrimAgcdirectCleanup2Anchor3"), "488b3d6bf45609")
CLEANUP_WINDOWS = (CLEANUP, CLEANUP2)
WINDOWS = (WEAK, CLEANUP, CLEANUP2)
# Installed set. The frame-completion package retired the unconditional
# 01A1E57A fence (target/handoff-frame-completion.md): 01A1E5E0 is CPU engine
# scheduler deactivation with no AGC/VideoOut/Ampr import. The cleanup windows
# are now installed as *root classifiers* (target/handoff-frame-cleanup.md):
# stock replays for a live root, and a null AF8D9F0 behind a live AF8D9F8 (stock
# would fault at [0+5Ch]) or an implausible pointer stops at a focused UD2.
INSTALLED = (WEAK, CLEANUP, CLEANUP2)


def emit_guard(base, window, iat):
    elf, original = window
    t = _Thunk(base, _pe(elf), original, {"guard": iat})
    if window == WEAK:
        # Evaluate stock CMP exactly once; save its result on the taken arm.
        save = bytes(t.code)
        t.code.clear()
        t.rel("48833d", _pe(sym("ThirdFinishWeakCell")) - 1)
        t.emit("00")
        t.rel("0f84", _pe(sym("PrimAgcdirectEmitGuardSite5")))
        t.emit(save)
    t.image()
    if window in CLEANUP_WINDOWS:
        # which = 0 for AF8D9F0 -> call 01A1E581, 1 for AF8D9F8 -> call 01A1E58D.
        t.emit(b"\xbe" + struct.pack("<I", CLEANUP_WINDOWS.index(window)))
    t.call("guard")
    t.emit("84c0")
    t.rel("0f84", "reject")
    t.restore()
    if window == WEAK:
        t.resume(sym("PrimAgcdirectEmitGuardSite4"))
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
    iats = {WEAK: export_iat_rva(EXPORTS[0]), CLEANUP: export_iat_rva(EXPORTS[1]), CLEANUP2: export_iat_rva(EXPORTS[1])}
    for window in INSTALLED:
        elf, original = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_guard(base, window, iats[window]))
        app_retarget(_pe(elf), original, base, b"\xe9")
