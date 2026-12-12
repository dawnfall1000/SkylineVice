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
from installers.sched.attach_ps5_row188_189 import _Thunk as _SavedThunk


BEGIN_EXPORT = b"skylinevice_begin_render_phase_job"
END_EXPORT = b"skylinevice_end_render_phase_job"
BIND_EXPORT = b"skylinevice_phase_bind_texture"
STRUCTURED_EXPORT = b"skylinevice_phase_bind_structured"
EXPORTS = (BEGIN_EXPORT, END_EXPORT, BIND_EXPORT, STRUCTURED_EXPORT)
# Each native continuation starts at the original dirty-mask update.
STRUCTURED_SITES = (
    (0x001A9774, "488d940b40e80100", 0x001A97A8, 64),
    (0x001A9832, "488d940b40e80100", 0x001A9866, 64),
    (0x001A9ED9, "498d8c0e40e80100", 0x001A9F08, 16),
    (0x001A9F91, "498d8c0e40e80100", 0x001A9FC0, 16),
    (0x001ADA25, "498d8c0c40e80100", 0x001ADA55, 4),
)
SHARED_STRUCTURED_SITE = 0x009365CA
SHARED_STRUCTURED_BYTES = "4189470841c7470c04520000"
SHARED_STRUCTURED_REJOIN = 0x009365F4
BIND_SITE = 0x00937EBE
BIND_BYTES = "4a3944eb40"
BIND_REJOIN = 0x00937F2E
_PE = 0x10000
BEGIN_SITE = 0x011F6070
END_SITE = 0x011F61E0
# push rbp; mov rbp,rsp; push r15 (both entries; the next instruction of End is a RIP-relative load).
ENTRY_BYTES = "554889e54157"


def phase_bind_thunk(base, iat):
    # BillboardDepthRenderPhase_Slot9. Keep the optional secondary and TLS path stock.
    t = _SavedThunk(base, BIND_SITE + _PE, BIND_BYTES, {"bind": iat})
    t.emit("4885db")                 # test rbx,rbx
    t.rel("0f85", "live")
    t.emit("410fb7ff4889c6")         # edi = zero_extend(r15w), rsi = rax
    t.rel("488d15", 0)               # rdx = image
    t.call("bind")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(BIND_REJOIN)
    t.at("live")
    t.restore()
    t.replay()                       # stock compare feeds JE at 00937EC3
    return t.finish()


def structured_bind_thunk(base, iat, site, original, rejoin, stride):
    t = _SavedThunk(base, site + _PE, original, {"structured": iat})
    if stride == 64:
        t.emit("4889df4c89f64489d1")  # rdi = rbx, rsi = r14, ecx = r10d
    elif stride == 4:
        t.emit("4c89e789de4489f9")    # rdi = r12, esi = ebx, ecx = r15d
    else:
        t.emit("4c89f74c89fe89d1")    # rdi = r14, rsi = r15, ecx = edx
    t.emit("4c89ea")                  # rdx = r13 after copying count
    t.emit(b"\x41\xb8" + stride.to_bytes(4, "little"))
    t.call("structured")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()                       # AL still carries the stock dirty bits
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def shared_structured_thunk(base, iat):
    # The structured branch already divided the byte count by the runtime stride.
    t = _SavedThunk(base, SHARED_STRUCTURED_SITE + _PE, SHARED_STRUCTURED_BYTES, {"structured": iat})
    t.emit("89dec1ee02")             # esi = ebx >> 2, keep the low dirty bits in bl
    t.emit("4c89f289c1")             # rdx = r14, ecx = eax, rdi and r8d unchanged
    t.call("structured")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(SHARED_STRUCTURED_REJOIN)
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def install_render_phase_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Byte-checked phase entries, Slot9 texture binding and structured buffer binds."""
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
    base = scene_code_rva + len(scene_code)
    code = phase_bind_thunk(base, export_iat_rva(BIND_EXPORT))
    app_retarget(BIND_SITE + _PE, BIND_BYTES, base, b"\xe9")
    scene_code.extend(code)
    thunks.append(base)
    structured_iat = export_iat_rva(STRUCTURED_EXPORT)
    for site, original, rejoin, stride in STRUCTURED_SITES:
        base = scene_code_rva + len(scene_code)
        code = structured_bind_thunk(base, structured_iat, site, original, rejoin, stride)
        app_retarget(site + _PE, original, base, b"\xe9")
        scene_code.extend(code)
        thunks.append(base)
    base = scene_code_rva + len(scene_code)
    code = shared_structured_thunk(base, structured_iat)
    app_retarget(SHARED_STRUCTURED_SITE + _PE, SHARED_STRUCTURED_BYTES, base, b"\xe9")
    scene_code.extend(code)
    thunks.append(base)
    return tuple(thunks)
