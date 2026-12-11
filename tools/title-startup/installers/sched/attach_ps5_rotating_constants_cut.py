"""Entry cut: BindRegularFrameRotatingConstants 01140C00 -> native owner (r420).

Boot r419b: after r418 published the FXDB cbuffer registry, the rotating constant rows
``qword_BF049B0[32/33]`` exist, so the stock body passes its null-row exit and faults at 01140C6E
``mov byte [rax+0x1218C],0`` with the renderer context ``[fs:0]-0x28`` = 0. Callers:
``RenderRetailRegularCallback`` 0113C99C and ``FinishRetailAlternateOutputRenderCallback`` 05308C6C
(both after ``RunInitialFrameSetup``). The entry instruction ``cmp byte [rip+X],1`` (7 stock ELF
bytes, no converter ``mov reg, fs:[0]`` shim) becomes ``jmp thunk``. The thunk:

    push rbp; mov rbp,rsp; push r15; push r14; push r12; push rbx   ; stock prologue 01140C0D..01140C17
    lea rdi, [PE base]
    call [skylinevice_bind_regular_frame_rotating_constants]
    cmp eax, 1
    jb  01140E28    ; 0: pops + ret (byte_BF04DAC != 1)
    je  01140E21    ; 1: byte_BF04DC0 = 1; pops; ret
    jmp 01140E1C    ; 2: call sub_120A6B0 (CPU dirty-phase clears); byte_BF04DC0 = 1; pops; ret

so the stock tail bytes perform the last title stores in stock order, with the stock stack shape
(rsp 16-aligned at ``call sub_120A6B0`` as in stock). The two in-body upload thunks
(CallRetailRotatingConstantUploadBranchOne/Two, 01140DDA / 01140E17) become unreachable; the tail
window 01140E1C..01140E31 is byte-checked against the ELF bytes. Native owner:
``crates/skylinevice-arena-host/src/sched/native_rotating_constants.rs``.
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


EXPORT = b"skylinevice_bind_regular_frame_rotating_constants"
EXPORTS = (EXPORT,)
_PE = 0x10000
ENTRY = 0x01140C00
# cmp byte [rip -> byte_BF04DAC], 1
ENTRY_BYTES = "803da541dc0a01"
# 01140C07 jne 01140E30; 01140C0D push rbp; mov rbp,rsp; push r15; push r14; push r12; push rbx
PROLOGUE_AFTER_ENTRY = "0f8523020000554889e541574156415453"
PROLOGUE = "554889e541574156415453"
FULL_TAIL = 0x01140E1C   # call sub_120A6B0
FLAG_TAIL = 0x01140E21   # mov byte [rip -> byte_BF04DC0], 1
POP_TAIL = 0x01140E28    # pop rbx; pop r12; pop r14; pop r15; pop rbp; ret
TAIL_BYTES = "e88f980c00c605983fdc0a015b415c415e415f5dc3"


def install_rotating_constants_cut(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Byte-checked entry jump to the thunk; the export's code selects the stock tail."""
    if read_instructions(ENTRY + _PE + 7, len(PROLOGUE_AFTER_ENTRY) // 2) != bytes.fromhex(PROLOGUE_AFTER_ENTRY):
        raise ValueError("Unexpected BindRegularFrameRotatingConstants prologue at 01140C07")
    if read_instructions(FULL_TAIL + _PE, len(TAIL_BYTES) // 2) != bytes.fromhex(TAIL_BYTES):
        raise ValueError("Unexpected BindRegularFrameRotatingConstants tail at 01140E1C")
    thunk = _Thunk(scene_code_rva + len(scene_code))
    thunk.raw(PROLOGUE)
    thunk.rel("488d3d", 0)                       # lea rdi, [PE base]
    thunk.rel("ff15", export_iat_rva(EXPORT))    # call [iat]
    thunk.raw("83f801")                          # cmp eax, 1
    thunk.rel("0f82", POP_TAIL + _PE)            # jb  pops + ret
    thunk.rel("0f84", FLAG_TAIL + _PE)           # je  byte_BF04DC0 = 1
    thunk.rel("e9", FULL_TAIL + _PE)             # jmp call sub_120A6B0
    app_retarget(ENTRY + _PE, ENTRY_BYTES, thunk.base, b"\xe9")
    scene_code.extend(thunk.code)
    return thunk.base
