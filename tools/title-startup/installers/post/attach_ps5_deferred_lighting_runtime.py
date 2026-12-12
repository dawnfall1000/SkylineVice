"""Guard unlowered row 180 ripple/puddle runtime consumers in PS5 retail.

The SysV export takes (image base, exact engine child), not a console image
wrapper or a recipe pointer. Zero preserves the stock path. Job 62 orders
the native 1c image. Other native consumers still stop at their guards.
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
import struct
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _move

_STATUS = b"skylinevice_deferred_lighting_runtime_status"
_MIPGEN = b"skylinevice_deferred_lighting_mipgen"
_DECLARE_1C = b"skylinevice_deferred_lighting_declare_1c"
EXPORTS = (_STATUS, _MIPGEN, _DECLARE_1C)
_JOB_CHILD = sym("DeferredLightingRuntimeGuardsAnchor9")
_JOB_VIEW = 0x06F68675
_JOB_VIEW_BYTES = "488b4328488b5008"
_JOB_REJOIN = 0x06F686C2

# r28-u7: the two child mip calls. Both are `mov rdi,[r15+field]; call 01987B40` with r15 = the
# child; the native child leaves the field null, so a null rdi is "owned by the host child"
# (stock would fault at [rdi+8] in 01987B4A / 08540930). Status 0 replays the stock call,
# 1 skips it (chain recorded natively), else a focused UD2.
GENERATE_MIPS = sym("GenerateTextureMips_ImCompute")
_MIP_CALLS = (
    (sym("DeferredLightingRuntimeMipCallsSite2"), 0x7FE8),  # format 0x1c RGBA8 512^2, 6 mips
    (sym("DeferredLightingRuntimeMipCallsSite3"), 0x8028),  # format 0x31 R8G8 1024^2, 6 mips
)

# ELF VA, original complete instruction, verified child register before it.
# 019853C1 takes r15 from [r15+0x90], with r15 loaded from D7000F0 at
# 019850C7. The three other paths load [global D7000F0's value+0x90]
# into rdx (0093FBD1), rcx (0633BB87), and rax (06F6855A).
_GUARDS = (
    (sym("DeferredLightingRuntimeGuardsAnchor4"), "498b87e87f0000", "r15"),  # +7FE8, conditional first pass
    (sym("DeferredLightingRuntimeGuardsAnchor5"), "498b8728800000", "r15"),  # +8028, including 01985A4C bypass
    (sym("DeferredLightingRuntimeGuardsAnchor6"), "498b9f30800000", "r15"),  # +8030, conditional third pass
    (sym("DeferredLightingRuntimeGuardsAnchor7"), "488b82e87f0000", "rdx"),  # first of three sampled loads
    (sym("DeferredLightingRuntimeGuardsAnchor8"), "488b91e87f0000", "rcx"),  # first of two sampled loads
    (_JOB_CHILD, "488b80e87f0000", "rax"),  # before [rax+8], flags live
)

# Other recovered consumers stay unpatched. Each guard above tests ownership
# of the entire child (not a single slot), and the title keeps the same child
# through these branches:
#   01985672 -> 01985799 (498b8f20800000), 019859F6 (41ffb700800000),
#               and the first mip call at 01985A41.
#   01985AA3 -> 01985D31 (41ffb708800000), 01985DFC (498b8f18800000),
#               the second mip call at 01986435, and 01986597 (498b8728800000),
#               019865F0 (498b8f30800000), 01986664 (498b8f28800000).
#               In particular, 0198615F can bypass 01986165 via 0198642E;
#               the suffix must not rely on the conditional third-pass guard.
#   01986165 -> 019863EA (41ffb710800000), the third-pass recipe push.
#   0093FBD8 -> 0093FBDF (488b8a28800000), 0093FBE6 (488b9230800000),
#               before the branch at 0093FBF0 and all three [wrapper+8] loads.
#   0633BB8E -> 0633BB95 (488b8928800000), before either [wrapper+8] load.
# The viewport mismatch branches re-enter *after* their respective root checks,
# and must remain dominated if these entry guards are moved during lowering.


def install_deferred_lighting_runtime(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Append checked guard thunks; creation, CPU recipes and release are separate."""
    iats = {"status": export_iat_rva(_STATUS), "mipgen": export_iat_rva(_MIPGEN)}
    iats["declare_1c"] = export_iat_rva(_DECLARE_1C)
    for elf, stock, child in _GUARDS:
        base = scene_code_rva + len(scene_code)
        site = _pe(elf)
        thunk = _Thunk(base, site, stock, iats)
        # _Thunk saves volatile guest GPRs, flags, MXCSR and all YMMs, and
        # aligns the stack without overwriting the guest red zone. Copy the
        # child before loading the image base (notably when the child is RAX).
        thunk.emit(_move("rsi", child))
        thunk.image()
        thunk.call("status")
        if elf == _JOB_CHILD:
            thunk.emit("83f801")
            thunk.rel("0f84", "owned")
        thunk.emit("85c0")  # test eax,eax: only 0 allows stock execution.
        thunk.rel("0f85", "reject")
        thunk.restore()
        # All six stolen instructions are base+disp32 loads with no RIP
        # operands or branches. Replay unchanged, then jump to site+7.
        thunk.replay()
        if elf == _JOB_CHILD:
            thunk.at("owned")
            thunk.restore()
            # RBX is callee-saved. Complementing the user pointer tags it
            # without changing flags for the stock JNE at 06F68574. Run the
            # two unrelated declarations before consuming this tag.
            thunk.emit("4889c348f7d3")  # mov rbx,rax; not rbx
            thunk.resume(_JOB_CHILD + 11)
        code = thunk.finish()
        app_retarget(site, stock, base, b"\xe9")
        scene_code.extend(code)

    base = scene_code_rva + len(scene_code)
    thunk = _Thunk(base, _pe(_JOB_VIEW), _JOB_VIEW_BYTES, iats)
    thunk.emit("4885db")  # test rbx,rbx
    thunk.rel("0f89", "stock")  # jns: original user-mode backing
    thunk.emit("4889de48f7d6")  # mov rsi,rbx; not rsi
    thunk.image()
    thunk.call("declare_1c")
    thunk.emit("83f801")
    thunk.rel("0f85", "reject")
    thunk.restore()
    thunk.resume(_JOB_REJOIN)  # fresh cmp, RBX dead
    thunk.at("stock")
    thunk.restore()
    thunk.replay()
    app_retarget(_pe(_JOB_VIEW), _JOB_VIEW_BYTES, base, b"\xe9")
    scene_code.extend(thunk.finish())

    for site, field in _MIP_CALLS:
        original = b"\xe8" + struct.pack("<i", GENERATE_MIPS - (site + 5))
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), original.hex(), iats)
        thunk.emit("4885ff")  # test rdi,rdi: nonnull = a stock wrapper, replay the stock call
        thunk.rel("0f85", "stock")
        thunk.emit(_move("rsi", "r15"))
        thunk.emit(b"\xba" + struct.pack("<I", field))
        thunk.image()
        thunk.call("mipgen")
        thunk.emit("83f801")
        thunk.rel("0f84", "native")
        thunk.emit("85c0")
        thunk.rel("0f85", "reject")
        thunk.at("stock")
        thunk.restore()
        thunk.replay(1, 5)  # relocated call 01987B40, then resume at site+5
        thunk.at("native")
        thunk.restore()
        thunk.resume()
        code = thunk.finish()
        app_retarget(_pe(site), original.hex(), base, b"\xe9")
        scene_code.extend(code)
