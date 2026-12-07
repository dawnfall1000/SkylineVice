"""Gates and native cuts on the draw-time readers of the served ``shadowSmartBlit`` effect (ELF VAs).

``029A0DF0`` publishes the CPU effect object at ``0BE49930``. Four frame-time readers load it with
one 7-byte ``mov reg, [rip+disp]``:

    02ADF11B  488b0d0ea83609   mov rcx, [0BE49930]   computeDepthCopy bind (+C60/+C68/+C70)
    02ADF9FA  488b152f9f3609   mov rdx, [0BE49930]   blit configuration bind -> 0197A7F0
    0642EE76  488b05b3aaa105   mov rax, [0BE49930]   configuration key (+C68/+C78) -> 025263C0
    06438931  488b05f80fa105   mov rax, [0BE49930]   computeDepthCopy bind+dispatch (ctx vtable)

Gate thunks (``02ADF9FA``, ``0642EE76``, ``06438931``) perform the original load themselves
(stores the effect into the saved destination register), ask
``skylinevice_shadow_blit_reader(image, effect, site)`` and return to the next instruction.
0 replays stock; non-zero is the focused UD2 (``_Thunk.finish`` "reject"). No guest memory is
written. ``0642EE76`` answers 0 for the native effect (CPU key + shared native interner).
``02ADF9FA`` also answers 0 on a verified native copyDepthBlit configuration: the
engine still performs its CPU bind before the separate draw cut.

Native cuts (r30-w1, ``startup_shadow_depth_copy.rs``):

* ``02ADF11B`` (inline arm of ``02ADE720``): the same load, then
  ``skylinevice_shadow_depth_copy_inline(image, r14 ctx, rbp, r13, r15, rbx)``. 1 records the
  native dispatch and rejoins at ``02ADF2A1`` (after the stock ``00920B80`` dispatch), skipping
  the stage selection, the ``[stage+0xD0..F3]`` stage diff and the console dispatch.
* ``0643888C`` (deferred job ``06438840``, after the stack-cookie store, ``rdi`` = job,
  ``rbx`` = context): ``skylinevice_shadow_depth_copy_job(image, job, ctx)``. 1 rejoins at the
  ``0643898D`` epilogue, skipping the vtable binds ``+0x98/+0xD8/+0xB8``, the stage bind
  ``+0x68`` and the dispatch ``+0x168``. 0 replays the two original instructions.
* ``02ADFAEA`` (graphics; ``r15`` TLS ctx, ``r14`` selection ctx, ``r13d`` slice,
  ``[rbp-270h]`` source): 1 owns the depth draw and rejoins ``02ADFB75`` before
  stock restore; 0 replays the overwritten instruction; 2 traps. The skipped
  interval includes the stock vertex allocation and rectangle command encoder.

The ``[pass+8]`` test at ``0642EEEE`` needs no thunk: native pass handles carry the marker
(``PassHandle`` in startup_row180_passtables).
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


from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_shadow_blit_reader", b"skylinevice_shadow_depth_copy_inline",
           b"skylinevice_shadow_depth_copy_job")
BLIT_EXPORT = b"skylinevice_shadow_blit_draw"

EFFECT_CELL = sym("g_shadowSmartBlitEffect")  # g_shadowSmartBlitEffect

# site -> (original 7 bytes, saved-register offset of the load's destination from _SAVE:
# rax 0x40, rcx 0x38, rdx 0x30)
SITES = {
    sym("BindShadowSmartBlitRenderConfiguration"): ("488b152f9f3609", 0x30),
    sym("BuildShadowSmartBlitConfigurationKey"): ("488b05b3aaa105", 0x40),
    sym("BindDispatchShadowSmartBlitComputeStage"): ("488b05f80fa105", 0x40),
}
# Native cuts. Inline: the effect load at 02ADF11B (saved RCX), rejoin after the stock dispatch.
INLINE_CUT = sym("BindShadowSmartBlitComputeStage")
INLINE_RAW = "488b0d0ea83609"
INLINE_REJOIN = sym("ShadowBlitReadersInlineRejoin")
# rsi = r14 (ctx), rdx = rbp, rcx = r13 ((w>>1)+15), r8 = r15 (layers), r9 = rbx (bl = variation)
INLINE_ARGS = "4c89f6" "4889ea" "4c89e9" "4d89f8" "4989d9"
# Job: movzx eax,[rdi+1C] ; mov r12d,r15d  (rdi = job, rbx = ctx, cookie already stored)
JOB_CUT = sym("ReadShadowDepthCopyVariationByte")
JOB_RAW = "0fb6471c4589fc"
JOB_REJOIN = sym("ShadowBlitReadersJobRejoin")
JOB_ARGS = "4889fe" "4889da"  # rsi = rdi (job), rdx = rbx (ctx); before rdi = image
BLIT_CUT = sym("ShadowBlitReadersBlitCut")
BLIT_RAW = "418987c0230100"  # mov [r15+123C0], eax
BLIT_REJOIN = sym("ShadowBlitReadersBlitRejoin")
# SysV: rsi = r15, rdx = r14, ecx = r13d, r8 = [rbp-270h].
BLIT_ARGS = "4c89fe" "4c89f2" "4489e9" "4c8b8590fdffff"
# Whole-instruction context: the selector load each reader makes right after the effect load
# (cells 0BE49B90 graphics, 0A918C28 compute: the Rust gate reads them), the stage-record
# dereference of the compute bind that must not run on a native stage, and the pair test.
ANCHORS = (
    (sym("ShadowBlitReadersAnchorsAnchor11"), "440fb615fe9ae307"),   # movzx r10d,[0A918C28]
    (sym("ShadowBlitReadersAnchorsAnchor12"), "488bb9d0000000"),     # mov rdi,[rcx+0D0]  (stage diff)
    (sym("ShadowBlitReadersAnchorsAnchor13"), "8a059ea13609"),       # mov al,[0BE49B90]
    (sym("ShadowBlitReadersAnchorsAnchor14"), "0fb60d07ada105"),     # movzx ecx,[0BE49B90]
    (sym("ShadowBlitReadersAnchorsAnchor15"), "0fb60de9024e04"),     # movzx ecx,[0A918C28]
    (sym("ShadowBlitReadersAnchorsAnchor16"), "41c1ed04"),           # shr r13d,4      (inline group x from r13)
    (sym("ShadowBlitReadersAnchorsAnchor17"), "8b9598fdffff"),       # mov edx,[rbp-268] (inline group y)
    (sym("ShadowBlitReadersAnchorsAnchor18"), "4489f9"),             # mov ecx,r15d    (inline layers)
    (sym("ShadowBlitReadersAnchorsAnchor19"), "e8df18e4fd"),         # call 00920B80   (stock dispatch skipped by the cut)
    (sym("ShadowBlitReadersInlineRejoin"), "4d8ba618210100"),     # inline rejoin
    (sym("ShadowBlitReadersAnchorsAnchor21"), "4c8b7f10"),           # mov r15,[rdi+10] (job extent)
    (sym("ShadowBlitReadersAnchorsAnchor22"), "4889f3"),             # mov rbx,rsi      (ctx)
    (sym("ShadowBlitReadersAnchorsAnchor23"), "488945d0"),           # cookie store precedes the job cut
    (sym("ShadowBlitReadersJobRejoin"), "488b051416fb03"),     # job rejoin: cookie check epilogue
    (sym("ShadowBlitReadersAnchorsAnchor25"), "4883780800740e"),     # cmp qword [rax+8],0 ; je 0642EF03 (PassHandle marker)
)
BLIT_ANCHORS = (
    (sym("ShadowBlitReadersBlitAnchorsAnchor26"), "803de2a53609000f85730a0000"), # mode != 0 -> 02ADFDD5
    (sym("ShadowBlitReadersBlitAnchorsAnchor27"), "440fa3e80f8301030000"),       # per-slice mask -> 02ADFC62 if not set
    (sym("ShadowBlitReadersBlitAnchorsAnchor28"), "4e8b3ce8"),                  # r15 = dst list[r13]
    (sym("ShadowBlitReadersBlitAnchorsAnchor29"), "e8fcbf70fe"),                # 011EB9D0 depths selection
    (sym("ShadowBlitReadersBlitAnchorsAnchor30"), "e8cbade9fe"),                # 0197A7F0 configuration bind
    (sym("ShadowBlitReadersBlitAnchorsAnchor31"), "e81ac861fd"),                # 000FC310 legacy scratch
    (sym("ShadowBlitReadersBlitAnchorsAnchor32"), "e82bd870fe"),                # 011ED3A0 legacy draw
    (sym("ShadowBlitReadersBlitRejoin"), "498b86d8250100488b9d80fdffff"), # native rejoin & stock restore
)


def install_shadow_blit_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                read_instructions):
    for elf, raw in ((INLINE_CUT, INLINE_RAW), (JOB_CUT, JOB_RAW)):
        if read_instructions(_pe(elf), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected computeDepthCopy cut bytes at ELF {elf:#010x}")

    for elf, (raw, _) in SITES.items():
        if read_instructions(_pe(elf), 7) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected shadowSmartBlit reader bytes at ELF {elf:#010x}")
    for elf, raw in ANCHORS:
        if read_instructions(_pe(elf), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected shadowSmartBlit anchor bytes at ELF {elf:#010x}")
    iats = {"gate": export_iat_rva(EXPORTS[0]), "inline": export_iat_rva(EXPORTS[1]),
            "job": export_iat_rva(EXPORTS[2])}
    emitted, patches = bytearray(), []
    for elf, (raw, dest) in SITES.items():
        base = scene_code_rva + len(scene_code) + len(emitted)
        t = _Thunk(base, _pe(elf), raw, iats)
        t.rel("488b35", _pe(EFFECT_CELL))            # rsi = [g_shadowSmartBlitEffect]
        t.emit("4c8b9c2400020000")                   # r11 = spill pointer (_SAVE)
        t.emit("4989b3" + bytes((dest, 0, 0, 0)).hex())  # saved dest register = rsi (the load)
        t.emit("4885f6")                             # test rsi, rsi
        t.rel("0f84", "stock")
        t.image()                                    # rdi = image base
        t.emit("ba" + _le32(elf))                    # edx = site ELF VA
        t.call("gate")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.at("stock")
        t.restore()
        t.resume()
        emitted.extend(t.finish())
        patches.append((_pe(elf), raw, base, b"\xe9"))
    # Inline cut: original load, then the native owner with the live callee-saved registers.
    base = scene_code_rva + len(scene_code) + len(emitted)
    t = _Thunk(base, _pe(INLINE_CUT), INLINE_RAW, iats)
    t.rel("488b35", _pe(EFFECT_CELL))
    t.emit("4c8b9c2400020000")
    t.emit("498973" + bytes((0x38,)).hex())          # saved rcx = the load
    t.emit("4885f6")
    t.rel("0f84", "stock")
    t.emit(INLINE_ARGS)
    t.image()
    t.call("inline")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.at("stock")
    t.restore()
    t.resume()
    t.at("native")
    t.restore()
    t.rel("e9", _pe(INLINE_REJOIN))
    emitted.extend(t.finish())
    patches.append((_pe(INLINE_CUT), INLINE_RAW, base, b"\xe9"))
    # Job cut: whole bind+dispatch of 06438840 from its job record.
    base = scene_code_rva + len(scene_code) + len(emitted)
    t = _Thunk(base, _pe(JOB_CUT), JOB_RAW, iats)
    t.emit(JOB_ARGS)
    t.image()
    t.call("job")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.rel("e9", _pe(JOB_REJOIN))
    emitted.extend(t.finish())
    patches.append((_pe(JOB_CUT), JOB_RAW, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(emitted)


def install_shadow_blit_draw(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                             read_instructions):
    for elf, raw in ((BLIT_CUT, BLIT_RAW), *BLIT_ANCHORS):
        if read_instructions(_pe(elf), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected copyDepthBlit bytes at ELF {elf:#010x}")
    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(BLIT_CUT), BLIT_RAW, {"blit": export_iat_rva(BLIT_EXPORT)})
    t.emit(BLIT_ARGS)
    t.image()
    t.call("blit")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.resume(BLIT_REJOIN)
    scene_code.extend(t.finish())
    app_retarget(_pe(BLIT_CUT), BLIT_RAW, base, b"\xe9")


def _le32(value):
    return value.to_bytes(4, "little").hex()
