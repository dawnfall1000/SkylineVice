"""Native owners for the engine's fullscreen default clear.

  CLEAR 022EDB90 entry admits the color-only wrapped UI request (051E26AB)
        on live native attachments before registry access (022EDC20).

ELF VAs; PE RVA = VA + 0x10000. The bridge lives in startup_toolkit_ops.rs and
returns 0 stock, 1 native (stock draw skipped), anything else -> focused UD2
with every register restored.

  DRAW  022EDE80 entry (8-byte prologue). Callers: ClearRetailBoundRenderTargets
        022EDDAE (itself called from 8 sites: RenderRetailRegularCallback
        0113CCD4, 01368601/01368835, BindRetailRenderTargetBacking 022EDAF9,
        02D21119, 0322A7DA/0322A81F/0322C77A) and PrepareSelectedRenderTargets
        0198A2C7. Args: rdi=ctx, esi=colour-slot mask, rdx=float[4] carriers,
        xmm0=depth. Native admission needs every selected target to be a native
        attachment; otherwise the original prologue is replayed.

The rest of the Toolkit (62 programs, bank built at 00001340) is catalogued in
CATALOG below and lowered through startup_toolkit_ops.rs; it needs no patch
window because the native bindings never reach the console metadata producers
(see target/handoff-toolkit-ops.md).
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

CLEAR = sym("ToolkitOpsClear")
CLEAR_PROLOGUE = "554889e54157415641554154"
WRAPPED_UI_CLEAR = sym("ToolkitOpsWrappedUiClear")
DRAW = sym("RecordDefaultClearDraw")
DRAW_PROLOGUE = "554889e541574156"          # push rbp; mov rbp,rsp; push r15; push r14
DRAW_FUNCTION_SIZE = 0x89B
CALLERS = (
    (sym("deferred_clear_call_draw_fallback"), "e8cd000000"),             # ClearRetailBoundRenderTargets
    (sym("prepare_targets_call_grouped_clear_draw"), "e8b43b9600"),             # PrepareSelectedRenderTargets
)
# Check-only anchors the contract relies on.
ANCHORS = CALLERS + (
    (WRAPPED_UI_CLEAR, "e8e0b410fd"),        # exact caller of the color-only producer arm
    (sym("RecordDefaultClearDraw") + 8, "415541545350488b"),   # rest of the stock prologue
)
WINDOWS = ((DRAW, DRAW_PROLOGUE), (CLEAR, CLEAR_PROLOGUE))
SYMBOLS = {"clear": b"skylinevice_toolkit_default_clear"}
EXPORTS = tuple(SYMBOLS.values())
SPILL_R11 = "4c8b9c2400020000"              # mov r11, [rsp+0x200]  (saved register block)

# --- Toolkit catalog: name -> (class, reach, wrapper/engine sites). Class: a
# metadata only, b data work, c unknown operands. Sites are ELF VAs of calls
# outside the bank constructor (IDA xrefs to the cell, then callers of the
# wrapper that loads the cell). Programs absent from SITES have no reference
# outside the constructor (statically dead).
WRAPPERS = {
    "fill": sym("ToolkitOpsWrappersSite4"),        # Toolkit setUint/memset(cb, dst, dwords, pattern, ncomp, mask, elem)
    "fill_bytes": sym("ToolkitOpsWrappersSite5"),  # metadata byte fill per mip/slice range (calls fill)
    "fill_pattern": sym("ToolkitOpsWrappersSite6"),  # metadata dword pattern per range (calls fill)
    "clear_texture": sym("ToolkitOpsWrappersSite7"),  # clearTexture(cb, T#, mips, value, ncomp, frag)
    "storage_alias": sym("UploadOwnerAnchorsAnchor9"),  # builds the console storage T# for a backing (not a clear)
    "materialize": sym("MaterializeColorTargetClear"),  # MaterializeColorTargetClear
}
SITES = {
    "fill": (sym("ToolkitOpsSitesSite12"), sym("ToolkitOpsSitesSite13"), sym("ToolkitOpsSitesSite14"), sym("ToolkitOpsSitesSite15"), sym("ToolkitOpsSitesSite16"), sym("ToolkitOpsSitesSite17"),
             sym("ToolkitOpsSitesSite18"), sym("ToolkitOpsSitesSite19"), sym("ToolkitOpsSitesSite20"), sym("ToolkitOpsSitesSite21"), sym("ToolkitOpsSitesSite22"), sym("ToolkitOpsSitesSite23")),
    "clear_texture": (sym("materialize_apply_split_mip_clear"), sym("ToolkitOpsSitesSite25"), sym("ToolkitOpsSitesSite26"), sym("ToolkitOpsSitesSite27"), sym("ToolkitOpsSitesSite28")),
    "dcc_cleartopixel_frags": (sym("load_clear_to_pixel_compute_program"),),
    "dcc_retile_32": (sym("ReaderDeferredAnchorsAnchor23"),), "dcc_retile_64": (sym("ReaderDeferredAnchorsAnchor24"),),
    "htile_fixup": (sym("ToolkitOpsSitesSite32"),), "htile_his_fixup": (sym("ToolkitOpsSitesSite33"),),
    "vex_clear_vv": (sym("ToolkitOpsSitesSite34"), sym("ToolkitOpsSitesSite35"), sym("ToolkitOpsSitesSite36"), sym("ToolkitOpsSitesSite37"), sym("ToolkitOpsSitesSite38"), sym("ToolkitOpsSitesSite39"),
                     sym("ToolkitOpsSitesSite40"), sym("ToolkitOpsSitesSite41"), sym("ToolkitOpsSitesSite42"), sym("ToolkitOpsSitesSite43"), sym("ToolkitOpsSitesSite44"), sym("ToolkitOpsSitesSite45")),
    "pix_dummy_exp32gr": (sym("ToolkitOpsSitesSite46"), sym("ToolkitOpsSitesSite47")),
}
LIVE = {
    "cs_set_uint_c": "fill", "cs_set_uint4_c": "fill", "cs_set_uint_mask_c": "fill",
    "cs_set_uint4_mask_c": "fill", "cs_dcc_cleartopixel_c": "fill",
    "cs_cleartexture1d_c": "clear_texture", "cs_cleartexture2d_c": "clear_texture",
    "cs_cleartexture2d_frag0_c": "clear_texture", "cs_cleartexture2d_frag23_c": "clear_texture",
    "cs_cleartexture2d_frag234567_c": "clear_texture", "cs_cleartexture3d_c": "clear_texture",
    "cs_dcc_cleartopixel_frags_c": "dcc_cleartopixel_frags",
    "cs_dcc_retile_32bpp_c": "dcc_retile_32", "cs_dcc_retile_64bpp_c": "dcc_retile_64",
    "cs_htile_fixup_c": "htile_fixup", "cs_htile_his_fixup_c": "htile_his_fixup",
    "vex_clear_vv": "vex_clear_vv", "pix_dummy_exp32gr_p": "pix_dummy_exp32gr",
}


def draw_thunk(base, iats, *, color_only=False):
    site, original = (CLEAR, CLEAR_PROLOGUE) if color_only else (DRAW, DRAW_PROLOGUE)
    t = _Thunk(base, _pe(site), original, iats)
    t.emit(SPILL_R11)
    if color_only:
        # _SAVE spill is original RSP - 0xd0. Preserve unreviewed callers,
        # including tail callers of the common clear entry, byte-for-byte.
        t.rel("488d05", _pe(WRAPPED_UI_CLEAR + 5))
        t.emit("493983d0000000")  # cmp qword [r11+0xd0], rax
        t.rel("0f85", "stock")
        t.emit("4885ff")          # test rdi,rdi (stock requires live ctx)
        t.rel("0f84", "stock")
        t.emit("84c9")            # test cl,cl (depth write)
        t.rel("0f85", "stock")
        t.emit("4584c0")          # test r8b,r8b (stencil write)
        t.rel("0f85", "stock")
    t.emit("ba01000000" if color_only else "31d2")  # edx = clear request kind
    t.emit("4c89de")      # rsi = saved register block
    t.image()             # rdi = image base; xmm0 (depth) is still the guest value
    t.call("clear")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.at("stock")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.emit("31c0c3")      # xor eax,eax; ret  (stock result is ignored by every caller)
    return t.finish()


def install_toolkit_ops(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede any retarget. Returns the number of cuts."""
    for elf, original in WINDOWS + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected toolkit-op bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    for site, original in WINDOWS:
        address = scene_code_rva + len(scene_code)
        code = draw_thunk(address, iats, color_only=site == CLEAR)
        app_retarget(_pe(site), original, address, b"\xe9")
        scene_code.extend(code)
    return len(WINDOWS)
