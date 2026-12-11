"""Entry cuts: the rotating-frame-constant-row binding family -> native owner (r422).

Boots r416b/r419b/r421b: every render pass binds its per-frame constant rows
``qword_BF049B0[2*row + [0BF04DA8]]`` through three wrappers and three leaf primitives, all
acting on the renderer context ``[fs:0]-0x28`` (null natively; r421b faulted at 01208115 writing
``[ctx+0x1218C]``). Each function's entry ``push rbp; mov rbp,rsp; push r15`` (6 stock ELF bytes,
no converter ``mov reg, fs:[0]`` shim) becomes ``jmp thunk; nop``. One thunk per function:

    sub  rsp, 0x18          ; [rsp] = out slot; rsp 16-aligned at both calls
    mov  rcx, rdx           ; a3 (shell)
    mov  rdx, rsi           ; a2 (row / row index)
    mov  rsi, rdi           ; a1 (ctx)
    lea  rdi, [PE base]
    mov  r8, rsp            ; out
    call [export]
    cmp  eax, 1
    jb   done               ; 0: return [out]
    jne  trap               ; 2: named refusal (already logged)
    call sub_120A6B0        ; 1: CPU phase clears (0120ACB0 tail, 0120ACB0/0249F9E0 full path)
  done:
    mov  rax, [rsp]
    add  rsp, 0x18
    ret
  trap:
    ud2

Owner: ``crates/skylinevice-arena-host/src/sched/native_rotating_rows.rs``.

Also cut: ``sub_1209E40`` 01209E40. The native owner resolves graphics/compute from
the interface vtable via wrapper_route (0A3DC5E8 graphics / 0A3DC2C8 compute),
never its context pointer at +8.
Both callback sites and ctx writes disappear behind the entry cut; phase clears are
replayed in Rust in stock order, so its thunk never calls sub_120A6B0.

Also removes the two pre-r420 in-body trap thunks at ``CallRetailRotatingConstantUploadBranchOne/
Two`` (01140DDA / 01140E17, ``ud2`` when rdx is the native shell, else stock 01207AB0): 01207AB0
is now itself the native owner and serves the native shell, and both sites are unreachable behind
the r420 entry cut of 01140C00 (that installer no longer emits them; see attach_ps5_arena.py).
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


_PE = 0x10000
# push rbp; mov rbp, rsp; push r15
ENTRY_BYTES = "554889e54157"
SUB_120A6B0 = 0x0120A6B0

# ELF entry VA -> (export, longer stock prefix byte-checked before the cut, emits the sub_120A6B0 call)
CUTS = {
    0x01207AB0: (b"skylinevice_rotating_rows_upload", "554889e54157415641554154534883ec", False),
    0x012094F0: (b"skylinevice_rotating_rows_small", "554889e54157415641554154534883ec", False),
    0x01209740: (b"skylinevice_rotating_rows_select", "554889e54157415641545348833d8505", False),
    0x01208090: (b"skylinevice_rotating_rows_bind_1208090", "554889e54157415641554154534883ec", False),
    0x01209E40: (b"skylinevice_rotating_rows_bind_1209e40", "554889e541574156415541545350488b", False),
    0x0120ACB0: (b"skylinevice_rotating_rows_bind_120acb0", "554889e5415741564155415453504189", True),
    0x0249F9E0: (b"skylinevice_rotating_rows_bind_249f9e0", "554889e5415741564155415453504189", True),
}
EXPORTS = tuple(export for entry, (export, _, _) in CUTS.items() if entry != 0x01209E40)
# Added export is appended at the end of attach_ps5_arena exports, preserving old IAT slots.


def emit_thunk(base, export_iat, phase_clear):
    """Thunk bytes at RVA ``base`` (see module docs)."""
    thunk = _Thunk(base)
    thunk.raw("4883ec18")                 # sub rsp, 0x18
    thunk.raw("4889d1")                   # mov rcx, rdx
    thunk.raw("4889f2")                   # mov rdx, rsi
    thunk.raw("4889fe")                   # mov rsi, rdi
    thunk.rel("488d3d", 0)                # lea rdi, [PE base]
    thunk.raw("4989e0")                   # mov r8, rsp
    thunk.rel("ff15", export_iat)         # call [iat]
    thunk.raw("83f801")                   # cmp eax, 1
    done = thunk.branch("0f82")           # jb done
    trap = thunk.branch("0f85")           # jne trap
    if phase_clear:
        thunk.rel("e8", SUB_120A6B0 + _PE)  # call sub_120A6B0
    thunk.bind([done])
    thunk.raw("488b0424")                 # mov rax, [rsp]
    thunk.raw("4883c418")                 # add rsp, 0x18
    thunk.raw("c3")                       # ret
    thunk.bind([trap])
    thunk.raw("0f0b")                     # ud2
    return thunk


def install_rotating_rows_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Byte-checked entry jumps for every function of the family; returns {ELF entry: thunk RVA}."""
    thunks = {}
    for entry, (export, prefix, phase_clear) in CUTS.items():
        if read_instructions(entry + _PE, len(prefix) // 2) != bytes.fromhex(prefix):
            raise ValueError(f"Unexpected rotating-row entry bytes at {entry:08X}")
        thunk = emit_thunk(scene_code_rva + len(scene_code), export_iat_rva(export), phase_clear)
        app_retarget(entry + _PE, ENTRY_BYTES, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
        thunks[entry] = thunk.base
    return thunks
