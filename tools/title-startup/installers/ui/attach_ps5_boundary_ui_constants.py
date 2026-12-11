"""CN-E entry cut: ``PackAndPublishUiStageConstantsAndRegisterDrawState`` 009210C0 (bc-constants).

**Not installed by default** (``attach_ps5_arena`` does not call it and the export is not in the
export list): of the ten callers only ``08D054C8`` has a native draw owner and it already skips
this function. Publishing the entry alone would record a pending stage-constant set that no draw
consumes, which the shared record refuses (``ui/startup_boundary_ui_constants.rs``). The cut
lands, with ``ENABLED = True`` and the export appended, together with the per-route draw owners.

``rdi`` = ``a1`` = HAL interface (``HAL + 0x1248``). Entry bytes ``push rbp; mov rbp,rsp;
push r15`` (6, no converter TLS shim) become ``jmp thunk; nop``. Thunk, after the shared full
register save::

    mov rax, [rdi+0x1318] ; mov rax, [rax+0x9BA0]      ; the HAL's console context
    test rax, rax ; jnz stock
    call [skylinevice_boundary_ui_stage_constants]     ; rdi = a1 unchanged, result 0
    <saved rax = 0> ; restore ; ret
  stock:
    restore ; push rbp ; mov rbp, rsp ; push r15 ; jmp 009210C6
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

ENTRY = 0x009210C0
ENTRY_BYTES = "554889e54157"
EXPORT = b"skylinevice_boundary_ui_stage_constants"
# Left out of attach_ps5_arena's export list until the cut is enabled.
EXPORTS = ()
ENABLED = False


def emit_thunk(base, export_iat):
    """The thunk (a ``_Thunk``, not yet ``finish``-ed) at RVA ``base``."""
    t = _Thunk(base, _pe(ENTRY), ENTRY_BYTES, {"stage": export_iat})
    t.emit("488b8718130000")  # mov rax, [rdi+0x1318]
    t.emit("488b80a09b0000")  # mov rax, [rax+0x9BA0]
    t.emit("4885c0")          # test rax, rax
    t.rel("0f85", "stock")    # jnz stock
    t.call("stage")           # rdi = a1
    t.keep_result()
    t.restore()
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    return t


def install_boundary_ui_constants(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Byte-checked entry cut when ``ENABLED``; returns the thunk RVA (``None`` while gated)."""
    if read_instructions(_pe(ENTRY), len(ENTRY_BYTES) // 2) != bytes.fromhex(ENTRY_BYTES):
        raise ValueError(f"Unexpected 009210C0 entry bytes at ELF {ENTRY:08X}")
    if not ENABLED:
        return None
    base = scene_code_rva + len(scene_code)
    code = emit_thunk(base, export_iat_rva(EXPORT)).finish()
    app_retarget(_pe(ENTRY), ENTRY_BYTES, base, b"\xe9")
    scene_code.extend(code)
    return base
