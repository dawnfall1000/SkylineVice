"""Render-job consumer cut (spec S5 D1/D4, wave 1 part C, r362).

ELF VAs; PE RVA = VA + 0x10000. Static evidence: original ELF bytes.

`FrameMarkerWorkerThreadEntry` 08BD10E0 pops the title ring (`RenderJobQueue`
0E6B70A0, pop at 08BD1B58), resets its worker context, and calls the job body
at 08BD23B0:

    08BD23B0  mov rdi,[r12+10h]   ; record arg
    08BD23B5  mov esi,[r12+18h]   ; record flags
    08BD23BA  call [r12+8]        ; record fn
    08BD23BF  ...                 ; stock completion tail (ctx+0xC span close,
                                  ; ctx+0x49065/66, freelist return 08BD24F3..)

Per-type cells != INT_MIN go to the Subrender fan-out instead
(08BD1BD3 `cmp edx(=0),[rcx+rax*4]; jno 08BD1CCD`).

Two thunks, both gated on the exported byte `skylinevice_native_jobs_enabled`
(set from SKYLINEVICE_NATIVE_JOBS=1 at DLL load; default 0 = everything stock):

* DISPATCH (08BD23B0, 15 bytes): armed -> `skylinevice_dispatch_render_job(image, r12)`;
  status 0 replays the stock three instructions, 1 resumes at 08BD23BF (the
  stock tail completes the record, the ring/freelist/serial/semaphore protocol,
  the buffer-index flip at 08BD1751 and the hand-off are unchanged), else UD2
  after the named log line.
* FANOUT (08BD1BD3, 9 bytes): armed -> resume at 08BD1BDC (inline path, D4:
  single recording thread); disarmed -> replay `cmp` + `jno 08BD1CCD`.

No other byte of the consumer changes. Windows are disjoint from every other
installer (no existing symbol in 08BD1BD3..08BD1BDC or 08BD23B0..08BD23BF).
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

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_NAMES = {
    "enabled": b"skylinevice_native_jobs_enabled",
    "dispatch": b"skylinevice_dispatch_render_job",
}
EXPORTS = tuple(_NAMES.values())

# mov rdi,[r12+10h] ; mov esi,[r12+18h] ; call [r12+8]   (no RIP-relative bytes)
DISPATCH = (sym("RenderJobWorkerCallJobBody"), "498b7c2410418b74241841ff542408")
DISPATCH_RESUME = sym("RenderJobWorkerJobBodyReturn")
# cmp edx,[rcx+rax*4] ; jno rel32 -> 08BD1CCD
FANOUT = (sym("RenderJobWorkerSubrenderTypeTest"), "3b14810f81f1000000")
FANOUT_INLINE = sym("RenderJobWorkerInlineJobPath")
FANOUT_TARGET = sym("RenderJobWorkerSubrenderFanoutPath")
WINDOWS = (FANOUT, DISPATCH)


def check_static():
    """Receipts that tie the windows to each other (no image needed)."""
    elf, raw = DISPATCH
    if elf + len(raw) // 2 != DISPATCH_RESUME:
        raise ValueError("dispatch window does not end at the job-call return")
    elf, raw = FANOUT
    b = bytes.fromhex(raw)
    if b[3:5] != b"\x0f\x81" or elf + 9 + struct.unpack_from("<i", b, 5)[0] != FANOUT_TARGET:
        raise ValueError("Subrender type test does not branch to the fan-out path")
    if elf + 9 != FANOUT_INLINE:
        raise ValueError("Subrender type test does not fall through to the inline path")


def emit_dispatch(base, iats):
    elf, original = DISPATCH
    t = _Thunk(base, _pe(elf), original, iats)
    t.test_mask("enabled", 0x03)
    t.rel("0f84", "stock")
    t.emit("4c89e6")            # rsi = r12 (popped record)
    t.image()                   # rdi = image base
    t.call("dispatch")
    t.emit("83f801")
    t.rel("0f87", "reject")     # 2: named stop
    t.rel("0f82", "stock")      # 0: stock body
    t.restore()                 # 1: handled; stock completion tail
    t.resume()
    t.at("stock")
    t.restore()
    t.replay()                  # original three instructions, then 08BD23BF
    return t.finish()


def emit_fanout(base, iats):
    elf, original = FANOUT
    t = _Thunk(base, _pe(elf), original, iats)
    t.test_mask("enabled", 0x01)
    t.rel("0f85", "inline")
    t.restore()
    t.emit("3b1481")                    # cmp edx,[rcx+rax*4]
    t.rel("0f81", _pe(FANOUT_TARGET))   # jno fan-out
    t.resume()                          # inline path 08BD1BDC
    t.at("inline")
    t.restore()
    t.resume()
    return t.finish()


def install_frame_graph_jobs(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append both thunks; every window is byte-checked against the stock image first."""
    check_static()
    for elf, original in WINDOWS:
        expected = bytes.fromhex(original)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected render-job consumer bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(name) for key, name in _NAMES.items()}
    for window, emit in ((FANOUT, emit_fanout), (DISPATCH, emit_dispatch)):
        elf, original = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit(base, iats))
        app_retarget(_pe(elf), original, base, b"\xe9")
    return len(WINDOWS)
