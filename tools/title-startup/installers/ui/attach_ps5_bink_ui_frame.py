"""UI video layer frame-texture quad (``ui/startup_bink_ui_frame.rs``).

Two byte-checked cuts on the null legacy-context path (TLS-0x28 == 0); a live
context replays the original bytes:

* ``051D8DF5`` (``mov rax,[rax-28h]`` in ``DrawRetailUiVideoLayerFallbackRect``):
  op 0 records the ``051D8D30`` draw state natively and resumes at the HDR test
  ``051D8FD3``; the skipped range ``051D8DFC..051D8FD3`` only writes context
  state fields (and calls through the null hook ``0A3E9CC0``, which the export
  verifies).
* ``081A8A40`` entry (``DrawRetailBinkScriptTexturedQuad``): op 1 records the
  ``bink_script_im`` quad natively and returns to the caller. Result 0 replays
  the stock prologue (live context with a guest effect); 2 traps after the
  export logged a self-identifying refusal.

The export is ``skylinevice_bink_ui_frame(image, op, tls, gprs, ymm, frame)``,
``frame`` = ``[caller RBP, caller R14]``.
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
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.prim.attach_ps5_txd_views import _move

SHIFT = 0x10000
EXPORT = b"skylinevice_bink_ui_frame"
EXPORTS = (EXPORT,)
OP_STATE, OP_DRAW = 0, 1

STATE_SITE = (sym("ReadRetailUiVideoFallbackStateContext"), "488b80d8ffffff")
STATE_NATIVE = sym("ResumeRetailUiVideoFallbackHdrTest")
ENTRY_SITE = (sym("DrawRetailBinkScriptTexturedQuad"), "554889e54157")
SITES = (STATE_SITE, ENTRY_SITE)
OWNED = frozenset(va for va, _ in SITES)


def build_state(base, iat):
    va, original = STATE_SITE
    t = _Thunk(base, va + SHIFT, original, {"x": iat})
    # RAX is the guest TLS pointer (TLS + 0x1340) loaded at 051D8DE6.
    t.emit("488378d800")  # cmp qword [rax-0x28], 0
    t.rel("0f85", "stock")
    t.emit(_move("rdx", "rax"))  # p0 = TLS pointer
    t.emit(b"\xbe" + struct.pack("<I", OP_STATE))
    t.image()
    t.call("x")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.rel("e9", STATE_NATIVE + SHIFT)
    t.at("stock")
    t.restore()
    t.replay()
    return t


def _tls_block(t):
    """RAX = the title TLS block of this Windows thread (fixtures substitute it)."""
    t.emit("65488b042558000000")  # mov rax, gs:[58h]
    t.rel("8b0d", ANYPS5_TLS_INDEX_RVA)  # mov ecx, [_tls_index]
    t.emit("488b04c8")  # mov rax, [rax+rcx*8]


def build_entry(base, iat):
    va, original = ENTRY_SITE
    t = _Thunk(base, va + SHIFT, original, {"x": iat})
    _tls_block(t)
    t.emit("488d9040130000")  # rdx = TLS + 0x1340
    t.emit("488b8c2400020000")  # rcx = saved GPR spill pointer
    t.emit("4989e0")  # r8 = saved YMM area
    t.emit("4156" "55")  # push r14; push rbp (keeps 16-byte call alignment)
    t.emit("4989e1")  # r9 = [caller RBP, caller R14]
    t.emit(b"\xbe" + struct.pack("<I", OP_DRAW))
    t.image()
    t.call("x")
    t.emit("4883c410")  # drop the two frame words
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()
    t.emit("c3")  # served: return to the 081A8A40 caller
    t.at("stock")
    t.restore()
    t.replay()
    return t


def install_bink_ui_frame(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iat = export_iat_rva(EXPORT)
    for build, (va, original) in ((build_state, STATE_SITE), (build_entry, ENTRY_SITE)):
        t = build(scene_code_rva + len(scene_code), iat)
        scene_code.extend(t.finish())
        app_retarget(t.site, original, t.base, b"\xe9")
