"""Entry cuts: BeginRenderPhaseJob 011F6070 and EndRenderPhaseJob 011F61E0 -> shared native pair.

r409: the stock functions act on the renderer context ``[fs:0]-0x28`` (default texture slot table,
command segment refcounts, rollover), which is null on PC in every mode: the first stock-run render
job (colour picker 01317B80) faulted at 011F60D0. Both functions are replaced at their entry by
``skylinevice_begin_render_phase_job(phase, type, wait, image)`` and
``skylinevice_end_render_phase_job(image)``
(``crates/skylinevice-arena-host/src/sched/native_render_phase.rs``), which perform every
game-visible effect of the stock functions and skip the context. All 33 + 58 rel32 callers/tail
jumps (ELF scan) are covered; none reads ``rax``/``xmm0`` after the call. The first instructions
(``push rbp; mov rbp,rsp; push r15``) are stock ELF bytes (no ``mov reg, fs:[0]`` is in the window).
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


from installers.vkcore.attach_ps5_row181_mirror import _Thunk


BEGIN_EXPORT = b"skylinevice_begin_render_phase_job"
END_EXPORT = b"skylinevice_end_render_phase_job"
EXPORTS = (BEGIN_EXPORT, END_EXPORT)
_PE = 0x10000
BEGIN_SITE = 0x011F6070
END_SITE = 0x011F61E0
# push rbp; mov rbp,rsp; push r15 (both entries; the next instruction of End is a RIP-relative load).
ENTRY_BYTES = "554889e54157"


def install_render_phase_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Byte-checked entry jumps to tail-call thunks (rdi/rsi/rdx stay the caller's arguments)."""
    thunks = []
    for site, export, build in (
        (BEGIN_SITE, BEGIN_EXPORT, lambda t: t.rel("488d0d", 0)),   # lea rcx, [PE base]
        (END_SITE, END_EXPORT, lambda t: t.rel("488d3d", 0)),       # lea rdi, [PE base]
    ):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        build(thunk)
        thunk.rel("ff25", export_iat_rva(export))  # jmp [iat]: the owner returns to the caller
        app_retarget(site + _PE, ENTRY_BYTES, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
        thunks.append(thunk.base)
    return tuple(thunks)
