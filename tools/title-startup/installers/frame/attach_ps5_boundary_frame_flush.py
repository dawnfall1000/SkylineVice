"""CN-D entry cut: ``FlushRenderPhaseFrameConstants`` 01202760 (bc-constants).

One argument ``rdi`` = renderer context (null on PC). Entry bytes ``push rbp; mov rbp,rsp;
push r15`` (6, no converter TLS shim) become ``jmp thunk; nop``; the wrapper ``08162420`` reaches
the function by ``jmp 01202760`` and so is served by the same cut (the thunk returns to the
wrapper's caller). Thunk, after the shared full register save::

    test rdi, rdi ; jnz stock
    lea  rdi, [image]
    call [skylinevice_boundary_flush_frame_constants]    ; result t + s
    <saved rax = result> ; restore ; ret
  stock:
    restore ; push rbp ; mov rbp, rsp ; push r15 ; jmp 01202766

Owner: ``crates/skylinevice-arena-host/src/sched/startup_boundary_frame_flush.rs``. The four
weak-callback cells (``0A3E9CC0/CD0/CD8/D68``) are zero in the shipped image and never written,
so the stock ``sub_0`` calls are dead; the installer asserts that when the cells are readable.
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

ENTRY = 0x01202760
ENTRY_BYTES = "554889e54157"
EXPORT = b"skylinevice_boundary_flush_frame_constants"
EXPORTS = (EXPORT,)
# RetailThirdFinishWeakCell, RetailPostCameraFirstWeakCell, ...SecondWeakCell, RetailFrameConstantsWeakCell
WEAK_CELLS = (0x0A3E9CC0, 0x0A3E9CD0, 0x0A3E9CD8, 0x0A3E9D68)


def emit_thunk(base, export_iat):
    """The thunk (a ``_Thunk``, not yet ``finish``-ed) at RVA ``base``."""
    t = _Thunk(base, _pe(ENTRY), ENTRY_BYTES, {"flush": export_iat})
    t.emit("4885ff")          # test rdi, rdi
    t.rel("0f85", "stock")    # jnz stock
    t.image()                 # lea rdi, [image base]
    t.call("flush")
    t.keep_result()           # RAX = t + s, as stock
    t.restore()
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    return t


def check_weak_cells(read_instructions):
    """The stock weak callbacks are dead only while every cell is zero (no RELA/JMPREL targets it)."""
    for cell in WEAK_CELLS:
        try:
            value = read_instructions(_pe(cell), 8)
        except Exception:  # not file-backed in the PE: zero-initialized
            continue
        if any(value):
            raise ValueError(f"01202760 weak callback cell {cell:08X} is nonzero in the image: stock would call it")


def install_boundary_frame_flush(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Byte-checked entry cut; returns the thunk RVA."""
    if read_instructions(_pe(ENTRY), len(ENTRY_BYTES) // 2) != bytes.fromhex(ENTRY_BYTES):
        raise ValueError(f"Unexpected 01202760 entry bytes at ELF {ENTRY:08X}")
    check_weak_cells(read_instructions)
    base = scene_code_rva + len(scene_code)
    code = emit_thunk(base, export_iat_rva(EXPORT)).finish()
    app_retarget(_pe(ENTRY), ENTRY_BYTES, base, b"\xe9")
    scene_code.extend(code)
    return base
