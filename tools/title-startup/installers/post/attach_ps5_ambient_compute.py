"""Arm detour for the ambient_map typed-grid compute arm in sub_2D73FC0.

The detour replaces the first instruction after the stock mode test
(`cmp byte [D0B5605], 1; jnz 02D75E24`). Status 0 replays the original
RIP-relative load and runs the stock arm. Status 1 skips the arm after a native
recording and resumes at the common join 02D75ECB with RBX set exactly as the
stock arm leaves it (`lea rbx, E3CF390` at 02D75D13; 02D75F97 reads RBX).
Any other status stops at a focused UD2.

Four windows (all RIP-relative loads replayed byte-exact on the stock path):

* `02D75B5E` the arm itself; the native callback also receives guest TLS
  (RDX = title TLS block + 0x1340) for the renderer context and frame-phase bytes.
* `02D75983` and `02D759CC` the early list/args descriptor access bookkeeping.
* `03184B3A` the live ambient uniform upload in `03180380`: status 1 captures
  the 0x120-byte payload at `[rbp-0x760]` (the exact bytes the stock
  `0026A900` copy at `03184BFE` uploads into `D0B54A8`), skips the console
  access bookkeeping and the upload call, sets the context dirty byte the
  stock path sets (`byte [ctx+0x12124] = 1`, ctx = `[fs:-0x28]`) from the
  native side, and resumes at `03184C03`.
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


from installers.symbols import ANYPS5_TLS_INDEX_RVA, sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (
    b"skylinevice_ambient_grid_arm",
    b"skylinevice_ambient_args_access",
    b"skylinevice_ambient_live_upload",
    b"skylinevice_ambient_list_root_access",
)
ARM = sym("AmbientGridArm")
JOIN = sym("AmbientComputeJoin")
RBX_AT_JOIN = sym("AmbientComputeRbxAtJoin")
WINDOW = (ARM, "0fb73571fa330a")  # movzx esi, word [D0B55D6]
ARGS_ACCESS = (sym("AmbientComputeArgsAccessAnchor7"), "488b056dfb330a488b5008")  # load D0B5540 and deref view+8
ARGS_ACCESS_JOIN = sym("AmbientComputeArgsAccessJoin")
LIST_ACCESS = (sym("AmbientComputeListAccessAnchor8"), "488b05aefb330a488b5008")
LIVE_WINDOW = (sym("AmbientComputeLiveWindowAnchor9"), "0fb7057909f309")  # movzx eax, word [D0B54BA]
LIVE_JOIN = sym("AmbientComputeLiveJoin")  # cmp byte [C38C658], 1 after the stock upload call
# The staged PE rewrote every guest `mov rax, fs:0` into a jmp to a TLS shim; the
# guest FS base is the Windows TLS block of the title's TLS index plus 0x1340.
TLS_INDEX = ANYPS5_TLS_INDEX_RVA  # PE RVA of the translated title TLS index cell


def _guest_tls(t):
    """RAX = guest FS base, computed exactly as the stage's fs:0 shim does."""
    t.emit("65488b042558000000")  # mov rax, gs:[58h] (TEB TLS vector)
    t.rel("8b0d", TLS_INDEX)  # mov ecx, [TLS index]
    t.emit("488b04c8")  # mov rax, [rax + rcx*8]
    t.emit("488d8040130000")  # lea rax, [rax + 0x1340]


def arm_thunk(base, iat):
    elf, original = WINDOW
    th = _Thunk(base, _pe(elf), original, {"arm": iat})
    th.emit("4c89fe")  # RSI = live pass context wrapper (R15)
    _guest_tls(th)
    th.emit("4889c2")  # RDX = guest FS base
    th.image()  # RDI = image base
    th.call("arm")
    th.emit("83f801")
    th.rel("0f87", "reject")
    th.rel("0f82", "stock")
    th.restore()
    th.rel("488d1d", _pe(RBX_AT_JOIN))  # lea rbx, [E3CF390]
    th.resume(JOIN)
    th.at("stock")
    th.restore()
    th.replay(3, 7)
    return th.finish()


def access_thunk(base, iat, window, join):
    elf, original = window
    th = _Thunk(base, _pe(elf), original, {"access": iat})
    th.image()
    th.call("access")
    th.emit("83f801")
    th.rel("0f87", "reject")
    th.rel("0f82", "stock")
    th.restore()
    # Native access is represented by the record_arm pre-write dependency.
    th.resume(join)
    th.at("stock")
    th.restore()
    th.replay(3, 7)
    return th.finish()


def args_access_thunk(base, iat):
    return access_thunk(base, iat, ARGS_ACCESS, ARGS_ACCESS_JOIN)


def list_access_thunk(base, iat):
    return access_thunk(base, iat, LIST_ACCESS, ARGS_ACCESS[0])


def live_upload_thunk(base, iat):
    elf, original = LIVE_WINDOW
    th = _Thunk(base, _pe(elf), original, {"live": iat})
    th.emit("4889ee")  # RSI = guest RBP of 03180380 (payload at RBP-0x760)
    _guest_tls(th)
    th.emit("4889c2")  # RDX = guest FS base (native sets the context dirty byte)
    th.image()
    th.call("live")
    th.emit("83f801")
    th.rel("0f87", "reject")
    th.rel("0f82", "stock")
    th.restore()
    th.resume(LIVE_JOIN)
    th.at("stock")
    th.restore()
    th.replay(3, 7)
    return th.finish()


def install_ambient_compute(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    plans = ((WINDOW, arm_thunk), (ARGS_ACCESS, args_access_thunk),
             (LIVE_WINDOW, live_upload_thunk), (LIST_ACCESS, list_access_thunk))
    for (elf, original), _ in plans:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected ambient grid window at ELF {elf:#010x}")
    for ((elf, original), build), name in zip(plans, EXPORTS, strict=True):
        base = scene_code_rva + len(scene_code)
        code = build(base, export_iat_rva(name))
        app_retarget(_pe(elf), original, base, b"\xe9")
        scene_code.extend(code)
    return len(plans)
