"""Entry cut of ``ApplyEffectTechniqueBindingsToContext`` (ELF ``002EBB00``, E7 1.1) for the native
thread render state block: export ``skylinevice_apply_effect_technique_bindings``
(``crates/skylinevice-arena-host/src/prim/native_geometry/material_bind.rs``).

Stock inputs (ELF ``002EBB00..002EBB65``): ``rdi`` binding set, ``rsi`` ctx, ``edx`` pass index. ``rcx``,
``r8``, ``r9`` are not read before written on the body path (``002EBB4A mov ecx,0x90F``); the weak
profile hooks at ``002EC339`` / ``002EC353`` (``call 0`` behind ``qword_A3E9DF0``) see them unchanged.
No xmm/ymm register is read before written (``002EBC92 vmovd xmm0,r12d`` is the first use), so only
the six integer argument registers are preserved for the stock replay.

The entry ``push rbp; mov rbp,rsp; push r15`` (``554889e54157``, six bytes, instruction boundary)
becomes ``jmp thunk`` + nop padding::

    push rdi, rsi, rdx, rcx, r8, r9      ; 48 bytes (entry rsp = 8 mod 16 -> 0 mod 16 after sub 8)
    sub rsp, 8
    lea rcx, [PE base]                   ; image, after the three stock arguments
    mov rax, gs:[58h]                    ; title TLS block (as attach_ps5_ui_composite._tls_context)
    mov r8d, [TLS index]
    mov r8, [rax + r8*8]
    add r8, 1340h                        ; fs:0 of the title thread (tls)
    call [export IAT]                    ; -> {rax = value, rdx = handled}
    add rsp, 8
    test rdx, rdx ; jz stock
    add rsp, 48 ; ret                    ; handled: the native binder answered (served or refused)
  stock:
    pop r9, r8, rcx, rdx, rsi, rdi ; push rbp ; mov rbp,rsp ; push r15 ; jmp entry+6

The export answers ``handled = 0`` for every ctx that is not a native state block, so outside the
block the stock body runs byte for byte. On the block it never replays stock.

No other installer byte-checks or retargets ``002EBB00..002EBB06`` (grep of ``installers/**`` and
``retail-1.0-symbols.tsv``); call-site arms on the callers keep their precedence because they patch
the call sites, not this entry.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

from installers.symbols import ANYPS5_TLS_INDEX_RVA
from installers.vkcore.attach_ps5_row181_mirror import _Thunk

APPLY_BINDINGS = b"skylinevice_apply_effect_technique_bindings"
MODEL_STEP = b"skylinevice_model_material_step"
EXPORTS = (APPLY_BINDINGS, MODEL_STEP)
# 0009B250 and 00301320 each inline material publication, item preparation
# and emission around the stock callback, TLS maintenance and state restore.
MODEL_STEPS = (
    (0x0009B44A, "498b8e680c0000", 0x0009BB00),
    (0x0009BB48, "488b9088f5ffff", 0x000A4C84),
    (0x000A4CDF, "4584e40f8427140000", 0x000A615D),
    (0x00301545, "498b8e680c0000", 0x00301AD0),
    (0x00301C5F, "488b9088f5ffff", 0x003059F1),
    (0x00305A50, "4584c00f84ca090000", 0x0030646F),
)

_PE = 0x10000
ENTRY_VA = 0x002EBB00
# push rbp; mov rbp,rsp; push r15 (ELF 002EBB00, verified against _decomp/ps5-retail/eboot.elf).
ENTRY_BYTES = "554889e54157"
TLS_INDEX = ANYPS5_TLS_INDEX_RVA
TLS_BLOCK_TO_FS0 = 0x1340

SAVE = "57" "56" "52" "51" "4150" "4151"
RESTORE = "4159" "4158" "59" "5a" "5e" "5f"


def build_thunk(base, site, iat_rva, tls_index_rva=TLS_INDEX):
    """Machine code of the entry thunk placed at RVA ``base`` for the entry ``site`` (PE address)."""
    t = _Thunk(base)
    t.raw(SAVE)
    t.raw("4883ec08")                    # sub rsp,8
    t.rel("488d0d", 0)                   # lea rcx,[PE base]
    t.raw("65488b042558000000")          # mov rax,gs:[58h]
    t.rel("448b05", tls_index_rva)       # mov r8d,[tls index]
    t.raw("4e8b04c0")                    # mov r8,[rax+r8*8]
    t.raw("4981c0" + TLS_BLOCK_TO_FS0.to_bytes(4, "little").hex())  # add r8,1340h
    t.rel("ff15", iat_rva)               # call [iat]
    t.raw("4883c408")                    # add rsp,8
    t.raw("4885d2")                      # test rdx,rdx
    stock = t.branch("0f84")             # jz stock
    t.raw("4883c430")                    # add rsp,48
    t.raw("c3")                          # ret
    t.bind([stock])
    t.raw(RESTORE)
    t.raw(ENTRY_BYTES)                   # the displaced stock prologue
    t.rel("e9", site + 6)                # continue the stock body
    return bytes(t.code)


def model_step_thunk(base, phase, iat):
    """Preserve the live inline frame, including RAX, R11, flags and YMMs."""
    from installers.frame.attach_ps5_frame_graph_jobs import _guest_tls
    from installers.sched.attach_ps5_row188_189 import _Thunk as SavedThunk

    entry, original, handled = MODEL_STEPS[phase]
    t = SavedThunk(base, _PE + entry, original, {"step": iat})
    _guest_tls(t)
    t.emit("4889c2")  # rdx = title fs:0
    if phase < 3:
        t.emit("4889e9")  # rcx = frame (rbp)
    else:
        # _SAVE stores pre-alignment RSP after the 80h red zone and ten pushes.
        t.emit("488b8c2400020000")  # mov rcx,[rsp+200h]
        t.emit("488d89d0000000")    # lea rcx,[rcx+D0h] = guest RSP
    t.emit("4d89e8")  # r8 = binding set (r13)
    t.emit("4589f9")  # r9d = variation (r15d)
    t.emit(b"\xbe" + phase.to_bytes(4, "little"))
    t.image()
    t.call("step")
    t.emit("85c0")
    t.rel("0f84", "stock")
    if phase in (1, 4):
        t.emit("83f802")
        t.rel("0f84", "no_draw")
    t.emit("83f801")
    t.rel("0f85", "reject")

    def native(target):
        t.restore()
        if phase < 3:
            t.emit("c4412057db")  # vxorps xmm11,xmm11,xmm11
        if phase == 0:
            t.emit("4489bd98fdffff")  # 9B4FD: [rbp-268h] = r15d
        elif phase == 1:
            t.emit("4c899d28feffff")  # 9BB4F: [rbp-1D8h] = r11
        elif phase == 3:
            t.emit("4489bc2424010000")  # 3015F8: [rsp+124h] = r15d
        elif phase == 4:
            t.emit("4c895c2430")  # 301C66: [rsp+30h] = r11
        t.resume(target)

    native(handled)
    if phase in (1, 4):
        t.at("no_draw")
        native(0x000A1B60 if phase == 1 else 0x003057F0)
    t.at("stock")
    t.restore()
    if phase in (2, 5):
        t.emit(t.original[:3])  # test r12b,r12b (0009B250) or r8b,r8b (00301320)
        t.rel("0f84", _PE + (0x000A610F if phase == 2 else 0x00306423))
        t.resume()              # nonzero: 000A4CE8 or 00305A59
    else:
        t.replay()
    return t.finish()


def install_world_material(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Byte-checked entry jump to the thunk above (``app_retarget`` verifies ``ENTRY_BYTES``)."""
    site = ENTRY_VA + _PE
    base = scene_code_rva + len(scene_code)
    code = build_thunk(base, site, export_iat_rva(APPLY_BINDINGS))
    app_retarget(site, ENTRY_BYTES, base, b"\xe9")
    scene_code.extend(code)
    iat = export_iat_rva(MODEL_STEP)
    for phase, (entry, original, _) in enumerate(MODEL_STEPS):
        step = scene_code_rva + len(scene_code)
        scene_code.extend(model_step_thunk(step, phase, iat))
        app_retarget(_PE + entry, original, step, b"\xe9")
    return base
