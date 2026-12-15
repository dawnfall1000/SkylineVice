"""Third copy of the regular frame-finish tail (scheduler record callback 06F705E0).

Package r21-p15. ELF VAs; PE RVA = VA + 0x10000. Static evidence only (original ELF bytes).

`06F705E0` is a scheduler record callback (registered at `064FE708`, record flags
`0x4000000000`). Its tail `06F70AC8..06F70B65` is instruction-for-instruction the same shape as the
two tails that already have owners:

| role                     | wrapper `01A1E520` | third copy `06F705E0` | third-copy owner                              |
|--------------------------|--------------------|-----------------------|-----------------------------------------------|
| weak context hook cmp    | `01A1E52E`         | `06F70AD2`            | `skylinevice_guard_agcdirect_wrapper` (shared) |
| finish mode (`11F5120`)  | `01A1E551`         | `06F70AF5`            | `skylinevice_set_world_frame_end_range` (U2)  |
| cleanup root load 1      | `01A1E57A`         | `06F70B22`            | `skylinevice_guard_agcdirect_cleanup(.., 0)` (shared) |
| cleanup root load 2      | `01A1E586`         | `06F70B2E`            | `skylinevice_guard_agcdirect_cleanup(.., 1)` (shared) |
| frame-end owner `01A1D7F0` | `01A1E599`       | `06F70B41`            | `skylinevice_finish_and_present_world_frame` (U2) |

Both tails read the same globals (weak symbol `0A3E9CC0`, cleanup cells `AF8D9F0/AF8D9F8`, timing
owner `0E6B70A8`) and the stock tail jumps to `002EDA50` in both. Each thunk is a byte-for-byte clone
of its sibling in attach_ps5_arena.py (regular finish loop) and attach_ps5_prim_agcdirect.py,
retargeted at the third copy.

U2 (contract `docs/engine/boundary-coverage/batch-live1/S-ingame-frame-end.md` sections 2-3): job 64
ends a *world* frame (begun by job 62 at `06F684EA`), which has no regular attachment pass, regular UI
prepass or `0xBB` step. The regular owners (`skylinevice_set_regular_finish_mode`,
`skylinevice_finish_and_present_regular_frame`) stay with `01A1E520` only; the mode and finish
windows here call the two world-frame owners (`abi/startup_world_frame_end.rs`, new exports
`EXPORTS`). The thunks are unchanged: native only when the stock TLS renderer context is null,
else the original call is replayed; a false result stops at the UD2 after the named refusal.

Install order: after `install_prim_agcdirect`; windows are disjoint from every other installer.
"""

from pathlib import Path as _SV_Path
import struct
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
from installers.symbols import ANYPS5_TLS_INDEX_RVA, pe_sym, sym


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

# Shared guards (existing exports) and the two U2 world-frame owners (new exports).
EXPORT_WRAPPER = b"skylinevice_guard_agcdirect_wrapper"
EXPORT_CLEANUP = b"skylinevice_guard_agcdirect_cleanup"
EXPORT_MODE = b"skylinevice_set_world_frame_end_range"
EXPORT_FINISH = b"skylinevice_finish_and_present_world_frame"
# Regular owners of the 01A1E520 wrapper; the third copy no longer calls them.
REGULAR_EXPORT_MODE = b"skylinevice_set_regular_finish_mode"
REGULAR_EXPORT_FINISH = b"skylinevice_finish_and_present_regular_frame"
EXPORTS = (EXPORT_MODE, EXPORT_FINISH)  # appended to the arena import list (attach_ps5_arena.py)

# ELF VA, stock bytes.
WEAK = (sym("cmp_weak_context_hook_third_copy"), "48833de6914703000f85e9010000")  # cmp [0A3E9CC0],0 ; jne 06F70CC9
WEAK_FALL = sym("ThirdFinishWeakFall")
WEAK_TAKEN = sym("ThirdFinishWeakTaken")
WEAK_CELL = sym("ThirdFinishWeakCell")
CLEANUP = (sym("load_cleanup_root_first_third_copy"), "488b3dc7ce0104")             # mov rdi,[AF8D9F0]
CLEANUP2 = (sym("load_cleanup_root_second_third_copy"), "488b3dc3ce0104")            # mov rdi,[AF8D9F8]
MODE = (sym("call_SetRegularFinishMode_third_copy"), "e8264628fa")                    # call 011F5120
MODE_STOCK = sym("SwitchRetailLegacyCommandRange")
FINISH = (sym("call_FinishRetailFrameEnd_third_copy"), "e8aaccaafa")                  # call 01A1D7F0
FINISH_STOCK = sym("ThirdFinishFinishStock")
TLS_INDEX_RVA = ANYPS5_TLS_INDEX_RVA      # image TLS slot index (same word the sibling reads)
TICK_RVA = pe_sym("ThirdFinishTickRva")           # stock clock stub passed to the owner (sibling: rdx)
WINDOWS = (WEAK, MODE, CLEANUP, CLEANUP2, FINISH)
# Sibling sites this arm clones, for the byte-compare in tests.
SIBLING_FINISH = (sym("FinishRetailRegularFrameOnPublishedTimingOwner"), "e852f2ffff")
SIBLING_MODE = (sym("SelectRetailRegularFrameEndModeC0"), "e8ca6b7dff")


def _check_calls():
    for (site, raw), target in ((MODE, MODE_STOCK), (FINISH, FINISH_STOCK)):
        b = bytes.fromhex(raw)
        if b[0] != 0xE8 or site + 5 + struct.unpack_from("<i", b, 1)[0] != target:
            raise ValueError(f"bad third-finish call receipt at ELF {site:#010x}")


class _Raw:
    """Position-checked raw x64 emitter (no register save: callers match the arena finish loop)."""

    def __init__(self, base):
        self.base = base
        self.code = bytearray()

    def emit(self, h):
        self.code.extend(bytes.fromhex(h) if isinstance(h, str) else h)

    def rip(self, prefix, target_rva):
        """prefix + rel32 to an image RVA (instruction ends at the rel32)."""
        self.code.extend(prefix)
        end = self.base + len(self.code) + 4
        self.code.extend(struct.pack("<i", target_rva - end))

    def jump(self, target_rva, opcode=b"\xe9"):
        self.rip(opcode, target_rva)


def emit_mode(base, site_rva, iat_rva):
    """Clone of the `01A2E551` thunk: native when the stock TLS renderer context (RDI) is null."""
    t = _Raw(base)
    t.emit("4885ff")                    # test rdi,rdi
    t.emit("740a")                      # null context -> native arm (skips the 10-byte stock replay)
    t.jump(_pe(MODE_STOCK), b"\xe8")    # stock call
    t.jump(site_rva + 5)
    t.rip(b"\x48\x8d\x3d", 0)           # rdi = image base ; esi = mode (0xC0) untouched
    t.rip(b"\xff\x15", iat_rva)
    t.emit("84c075020f0b")              # false -> UD2
    t.jump(site_rva + 5)
    return t.code


def emit_finish(base, site_rva, iat_rva):
    """Clone of the `01A2E599` thunk: native when `tls[idx]+0x1318 == 0` (no stock renderer context)."""
    t = _Raw(base)
    t.emit("65488b042558000000")        # mov rax,gs:[58h]
    t.rip(b"\x8b\x0d", TLS_INDEX_RVA)   # mov ecx,[tls index]
    t.emit("488b04c84883b81813000000")  # mov rax,[rax+rcx*8] ; cmp qword [rax+1318h],0
    t.emit("740a")
    t.jump(_pe(FINISH_STOCK), b"\xe8")
    t.jump(site_rva + 5)
    t.emit("4889fe")                    # rsi = timing owner (stock RDI)
    t.rip(b"\x48\x8d\x15", TICK_RVA)    # rdx = clock stub
    t.rip(b"\x48\x8d\x3d", 0)           # rdi = image base
    t.rip(b"\xff\x15", iat_rva)
    t.emit("84c075020f0b")
    t.jump(site_rva + 5)
    return t.code


def emit_guard(base, window, iat):
    """Clone of attach_ps5_prim_agcdirect.emit_guard for the third copy."""
    elf, original = window
    t = _Thunk(base, _pe(elf), original, {"guard": iat})
    if window == WEAK:
        save = bytes(t.code)
        t.code.clear()
        t.rel("48833d", _pe(WEAK_CELL) - 1)   # same cmp, evaluated once
        t.emit("00")
        t.rel("0f84", _pe(WEAK_FALL))
        t.emit(save)
    t.image()
    if window in (CLEANUP, CLEANUP2):
        t.emit(b"\xbe" + struct.pack("<I", (CLEANUP, CLEANUP2).index(window)))
    t.call("guard")
    t.emit("84c0")
    t.rel("0f84", "reject")
    t.restore()
    if window == WEAK:
        t.resume(WEAK_TAKEN)
    else:
        t.replay(3, 7)
    return t.finish()


def install_third_finish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append checked thunks; every window is byte-checked against the stock image first."""
    _check_calls()
    for elf, original in WINDOWS:
        expected = bytes.fromhex(original)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected third-finish bytes at ELF {elf:#010x}")
    iats = {
        WEAK: export_iat_rva(EXPORT_WRAPPER),
        CLEANUP: export_iat_rva(EXPORT_CLEANUP),
        CLEANUP2: export_iat_rva(EXPORT_CLEANUP),
    }
    for window in (WEAK, CLEANUP, CLEANUP2):
        elf, original = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_guard(base, window, iats[window]))
        app_retarget(_pe(elf), original, base, b"\xe9")
    for window, emit, export in ((MODE, emit_mode, EXPORT_MODE), (FINISH, emit_finish, EXPORT_FINISH)):
        elf, original = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit(base, _pe(elf), export_iat_rva(export)))
        app_retarget(_pe(elf), original, base, b"\xe9")
    return 5
