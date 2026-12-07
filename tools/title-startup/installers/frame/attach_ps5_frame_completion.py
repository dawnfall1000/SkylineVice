"""Native frame-completion ledger and display-reset decision (handoff-frame-completion.md).

Readers: entry hooks of the two label primitives sub_70 (is-complete) and
sub_255CC0 (wait). Producers: the empty-submission arm of the three ACB
completion producers, placed after the stock stamp advance and list linking
and before the console EOP label patch. Display reset: the guest output-array
decision at 044A2E83, before the destructive 044A2EB9 path.

Status protocol of every export: 0 replays stock, 1 takes the native arm,
anything else stops at the focused UD2.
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

_NAMES = {
    "query": b"skylinevice_frame_completion_query",
    "wait": b"skylinevice_frame_completion_wait",
    "empty": b"skylinevice_frame_completion_empty",
    "reset": b"skylinevice_frame_display_reset",
}
EXPORTS = tuple(_NAMES.values())

# Reader entries: push rbp; mov rbp,rsp; push r15 (no RIP-relative bytes).
READERS = (
    (sym("FrameCompletionQueryEntry"), "554889e54157", "query"),
    (sym("WaitForRendererStamp"), "554889e54157", "wait"),
)
# Producer windows end with `add rsi, [rip+E3BF118]` (one RIP-relative
# displacement). setup loads lane (rsi), counter (rdx) and dword count (ecx).
PRODUCERS = (
    # sub_8524CC0: lane [rbp-50], counter r13, dwords r14d + [rbp-60].
    (sym("FrameCompletionProducersAnchor4"), "488b75b0c1e6054c8b7b58480335efa2e905", (14, 18),
     "488b75b0" "4c89ea" "4489f1" "034da0", sym("FrameCompletionProducersSite5")),
    # RunRetailModeZeroWorkerChild: lane [rbp-70], counter [rbp-98],
    # dwords r13d + [rbp-B8].
    (sym("FrameCompletionProducersAnchor6"), "488b45a8488b7590c1e60548033581e17f05", (14, 18),
     "488b7590" "488b9568ffffff" "4489e9" "038d48ffffff", sym("FrameCompletionProducersSite7")),
    # sub_9B250: lane [rbp-198], counter [rbp-208], dwords r14d + [rbp-1F8].
    (sym("FrameCompletionProducersAnchor8"), "488b8560feffff488bb568feffffc1e6054803359569310e", (20, 24),
     "488bb568feffff" "488b95f8fdffff" "4489f1" "038d08feffff", sym("FrameCompletionProducersSite9")),
)
# mov rax, [rip+RendererAlternateOutputTargetArray]
RESET = (sym("FrameCompletionResetAnchor1"), "488b05de8c310a", (3, 7), sym("FrameCompletionResetSite2"))
WINDOWS = tuple((r[0], r[1]) for r in READERS) + tuple((p[0], p[1]) for p in PRODUCERS) \
    + ((RESET[0], RESET[1]),)

_SPILL = "4c8b9c2400020000"  # mov r11, [rsp+0x200]: pre-alignment save pointer


def _status(t):
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")


def emit_reader(base, window, iats):
    elf, original, key = window
    t = _Thunk(base, _pe(elf), original, iats)
    # rsi = saved RDI (stamp); rdx = saved RAX slot, which _RESTORE reloads.
    t.emit(_SPILL + "498b7320" + "498d5340")
    t.image()
    t.call(key)
    _status(t)
    t.restore()
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def emit_producer(base, window, iats):
    elf, original, relocate, setup, empty = window
    t = _Thunk(base, _pe(elf), original, iats)
    t.emit(setup)
    t.image()
    t.call("empty")
    _status(t)
    t.restore()
    t.resume(empty)
    t.at("stock")
    t.restore()
    t.replay(*relocate)
    return t.finish()


def emit_reset(base, iats):
    elf, original, relocate, rejoin = RESET
    t = _Thunk(base, _pe(elf), original, iats)
    t.image()
    t.call("reset")
    _status(t)
    t.restore()
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    t.replay(*relocate)
    return t.finish()


def install_frame_completion(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, original in WINDOWS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected frame-completion bytes at ELF {elf:#x}")
    iats = {key: export_iat_rva(name) for key, name in _NAMES.items()}
    builds = [(r, lambda b, w: emit_reader(b, w, iats)) for r in READERS]
    builds += [(p, lambda b, w: emit_producer(b, w, iats)) for p in PRODUCERS]
    builds.append((RESET, lambda b, w: emit_reset(b, iats)))
    for window, build in builds:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(build(base, window))
        app_retarget(_pe(window[0]), window[1], base, b"\xe9")
