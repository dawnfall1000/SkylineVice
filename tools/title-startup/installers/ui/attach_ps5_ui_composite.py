"""Package 12b: the title's absent per-thread render state (TLS-0x28), the ordered
menu pass's alternate composite (018E484E) and the fade fallback (05251F00).

The ELF/PE windows are byte-checked by ``attach_ps5_arena.app_retarget``. Every
hook is a *call-site or entry* hook that admits only a null TLS-0x28 context; a
live context replays the original bytes, so unrelated callers are unchanged.
``ctx_refuse`` rows are focused refusals at the first unconditional use of the
absent context (see SITES); they never continue natively.
The one export is ``skylinevice_thread_render_state(image, op, p0..p3)``
(``startup_ui_composite.rs``): 0/1 = handled, 2 = refused (focused UD2).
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


from installers.symbols import ANYPS5_TLS_INDEX_RVA, sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.prim.attach_ps5_txd_views import _move

SHIFT = 0x10000
EXPORT = b"skylinevice_thread_render_state"
EXPORTS = (EXPORT,)

TLS_INDEX = ANYPS5_TLS_INDEX_RVA  # PE RVA of the translated title TLS index cell
CTX_SLOT = 0x1318  # TLS block + 0x1340 (fs:0) - 0x28
SECONDARY_OUTPUT = sym("RendererConfiguredSecondaryOutputEnable")  # ELF VA, RendererConfiguredSecondaryOutputEnable

(OP_RANGE, OP_TAKE_DIRTY, OP_PEEK_PUSH, OP_POP, OP_BIND, OP_FADE, OP_COMPOSITE,
 OP_MOVIE_BEGIN, OP_MOVIE_END, OP_ORDERED_POST, OP_QR_DRAW, OP_ABSENT_CONTEXT) = range(12)
OP_ORDERED_HDR_BODY = 15  # ops 12..14 belong to other packages of the same export

# AI2: CompositeRetailOrderedUiHdrOutput 018E4F80 body entry LABEL_7 (reached only with
# g_retailActiveRenderCallbackRecord 0E6B7038 empty, after the stock scheduler once-guard)
# and the stack-guard epilogue it rejoins (RBX still holds the guard slot from 018E4F94).
ORDERED_HDR_BODY = 0x018E5003  # cmp qword [ThirdFinishWeakCell], 0
ORDERED_HDR_EXIT = 0x018E612F  # mov rax, [rbx]; cmp rax, [rbp-0x30]


# (name, ELF VA, original bytes, kind, extra)
#   skip    : reg==0 -> native op, resume at `rejoin`; else stock replay
#   call    : like skip, but the stock replay is the original call
SITES = (
    # 018E4F80 LABEL_7: with an absent context the whole body is the native owner
    # (native_post::ordered_hdr); a live context replays the RIP-relative compare.
    ("ordered_hdr_body", ORDERED_HDR_BODY, "48833db54cb00800", "body_cut", dict(op=OP_ORDERED_HDR_BODY, rejoin=ORDERED_HDR_EXIT, rip=(3, 8))),
    # 018E4F80 -> 011F5120(TLS-0x28, 0xB8): range boundary of the legacy command context.
    ("range_b8", sym("UiContextLegacyFrontiersAnchor25"), "e8f40091ff", "call", dict(reg="rdi", callee=sym("SwitchRetailLegacyCommandRange"), op=OP_RANGE, args="range")),
    ("range_b9", sym("UiCompositeSitesSite4"), "e831f890ff", "call", dict(reg="rdi", callee=sym("SwitchRetailLegacyCommandRange"), op=OP_RANGE, args="range")),
    # Wrapped vtable +30 only. The CPU +34 gate, resolved-target null gate,
    # base movie draw and the second +34 test stay stock. The other caller,
    # DrawRetailUiVideoLayerRecord, is deliberately not admitted.
    ("wrapped_movie_begin", sym("UiCompositeSitesSite5"), "e852000000", "movie_begin", dict(callee=sym("UiCompositeSitesSite29"))),
    ("wrapped_movie_end", sym("UiCompositeSitesSite6"), "e9c9020000", "movie_end", dict(callee=sym("UiCompositeSitesSite30"))),
    # 018E4600(0): inline `if (flag == 1) flag = 0` on +0x1222C, both occurrences.
    ("dirty_pre", sym("UiContextLegacyFrontiersAnchor27"), "80bf2c22010001", "skip", dict(reg="rdi", op=OP_TAKE_DIRTY, rejoin=sym("UiCompositeSitesSite31"))),
    ("dirty_post", sym("UiContextLegacyFrontiersAnchor28"), "80b82c22010001", "skip", dict(reg="rax", op=OP_TAKE_DIRTY, rejoin=sym("UiCompositeSitesSite32"))),
    # 018E47ED / 018E488A -> 011DA9C0(ctx): restore of the pushed target binding.
    ("restore_call", sym("UiCompositeSitesSite9"), "e8ce618fff", "call", dict(reg="rdi", callee=sym("PopRendererStateStack"), op=OP_POP, args=None)),
    ("restore_tail", sym("UiCompositeSitesSite10"), "e931618fff", "tail", dict(reg="rdi", callee=sym("PopRendererStateStack"), op=OP_POP)),
    # 018E4430(0, ..): flag read + 0648E6C0 push (direct arm; the weak arm calls address 0).
    ("peek_push_direct", sym("UiCompositeSitesSite11"), "80bf2c22010000", "peek", dict(reg="rdi", clean=sym("UiCompositeSitesSite35"), dirty=sym("UiCompositeSitesSite36"))),
    # 018E4430 -> 053084E0(ctx, has, &color, depth, prepare): bind of the alternate output.
    ("bind_output", sym("UiCompositeSitesSite12"), "e80f3fa203", "call", dict(reg="rdi", callee=sym("UiCompositeSitesSite37"), op=OP_BIND, args="bind53")),
    # 018E484E -> 02F5F0C0: HDR composite (late-im selector 5), never the SDR D213 arm.
    ("composite_alt", sym("UiContextLegacyFrontiersAnchor29"), "e86da86701", "composite", dict(callee=sym("CompositeRetailSelectedColorIntoOutput"))),
    # 05251F00 fallback, direct arm.
    ("fade_flag", sym("UiContextLegacyFrontiersAnchor32"), "8a832c220100", "fade_flag", dict(reg="rbx", clean=sym("UiCompositeSitesSite39"), dirty=sym("UiCompositeSitesSite40"))),
    ("fade_bind_a", sym("UiContextLegacyFrontiersAnchor33"), "e8ca9bf9fb", "call", dict(reg="rdi", callee=sym("UiCompositeSitesSite41"), op=OP_BIND, args="bind_fade", rejoin=sym("UiCompositeSitesSite42"))),
    ("fade_bind_b", sym("UiContextLegacyFrontiersAnchor35"), "e8be9af9fb", "call", dict(reg="rdi", callee=sym("UiCompositeSitesSite41"), op=OP_BIND, args="bind_fade", rejoin=sym("UiCompositeSitesSite44"))),
    ("fade_restore", sym("UiCompositeSitesSite17"), "e8e687f8fb", "call", dict(reg="rdi", callee=sym("PopRendererStateStack"), op=OP_POP, args=None)),
    # 05210900 non-direct arm (DrawRetailUiVideoLayerRecord): 05210AAF loads TLS-0x28
    # and tests +0x1222C; set -> inline 0648E6C0 push and 05210B3C, clear -> 05210B64.
    # Native PEEK_PUSH is the same push; the dirty arm pops at 05210B5D after 051D8D30.
    ("video_layer_peek", sym("ReadRetailUiVideoLayerDirtyFlag"), "488b80d8ffffff8a882c22010084c90f84a0000000", "video_peek",
     dict(clean=sym("ResumeRetailUiVideoLayerCleanArm"), dirty=sym("ResumeRetailUiVideoLayerDirtyArm"))),
    ("video_layer_pop", sym("PopRetailUiVideoLayerTarget"), "e85e9efcfb", "call", dict(reg="rdi", callee=sym("PopRendererStateStack"), op=OP_POP, args=None)),
    # 08C10070 entry: Rust checks the selected target for a live context.
    ("fade_draw", sym("UiCompositeSitesSite18"), "554889e54157", "entry", dict()),
    # Verified null-context frontiers (r66 w2a2). Each window is the first
    # unconditional TLS-0x28 use that dominates the listed stock sites in the
    # private IDA CFG; with a live context the original bytes replay. With an
    # absent context stock would fault at this very instruction, so these are
    # focused refusals, not lowerings.
    #   018E52A6: 018E4F80 once MarkRetailOrderedUiRenderCallback (018E4CB0) is
    #   nonzero; dominates 018E58EA/5AE3/5E24/5EE6 and the 018E5536/5BA2/5C19/
    #   5C6E callees (06493D50, 062BA480, 062A8B60 and their publication sites).
    ("ordered_post_gate", sym("UiCompositeSitesSite19"), "80b82c22010001", "ctx_refuse", dict(op=OP_ORDERED_POST, flags_rbp=-0x621)),
    #   0647F6F2: 0647F440 (QR draw) after its record/key gates; dominates
    #   0647F7CE and 0647F8E7.
    ("qr_draw_gate", sym("UiCompositeSitesSite20"), "4c8bb8d8ffffff", "ctx_refuse", dict(op=OP_QR_DRAW)),
    #   The remaining gates share OP_ABSENT_CONTEXT; p1 is the gate's ELF VA and
    #   names the stock pass in the export's refusal. Each loads or first
    #   dereferences the context unconditionally on every path to the listed sites.
    #   064956CB: 06495670 (footage rectangle), on entry; 06495776, 06495879.
    ("footage_rect_gate", sym("UiCompositeSitesSite21"), "4c8ba8d8ffffff", "ctx_refuse", dict(op=OP_ABSENT_CONTEXT, arg=sym("UiCompositeSitesSite21"))),
    #   062BA52F: 062BA480 (TurbulentDisplace pass), merge of both TLS arms with
    #   RAX = context; 062BA667, 062BA944, 062BAB9B.
    ("turbulent_pass_gate", sym("UiCompositeSitesSite22"), "66398828220100", "ctx_refuse", dict(op=OP_ABSENT_CONTEXT, arg=sym("UiCompositeSitesSite22"))),
    #   062BAC94: 062BABE0 (turbulent constants); 062BAD58.
    ("turbulent_constants_gate", sym("UiCompositeSitesSite23"), "488b98d8ffffff", "ctx_refuse", dict(op=OP_ABSENT_CONTEXT, arg=sym("UiCompositeSitesSite23"))),
    #   062A8C03: 062A8B60 (fullscreen postfx constants), merge with RAX = context; 062A8D21.
    ("fullscreen_constants_gate", sym("UiCompositeSitesSite24"), "4883b810220100ff", "ctx_refuse", dict(op=OP_ABSENT_CONTEXT, arg=sym("UiCompositeSitesSite24"))),
    #   064941CA / 06494B6E: 06493D50 (RecordPostFxComposite) footage input
    #   reference and constants; 064941E3 and 06494B78.
    ("postfx_input_gate", sym("UiCompositeSitesSite25"), "488bb8d8ffffff", "ctx_refuse", dict(op=OP_ABSENT_CONTEXT, arg=sym("UiCompositeSitesSite25"))),
    ("postfx_constants_gate", sym("UiCompositeSitesSite26"), "488b98d8ffffff", "ctx_refuse", dict(op=OP_ABSENT_CONTEXT, arg=sym("UiCompositeSitesSite26"))),
)
OWNED = frozenset(va for _, va, *_ in SITES)

TEST = {"rdi": "4885ff", "rax": "4885c0", "rbx": "4885db"}


def _exact_call(t, callee):
    # Tail transfer with the original call's exact stack and return PC.
    t.emit("50")
    t.rel("488d05", t.site + 5)
    t.emit("48870424")
    t.rel("e9", callee + SHIFT)


def _args(t, op, kind):
    """Load (image, op, p0, p1, p2) while the original registers are still live."""
    if kind == "range":
        t.emit(_move("rdx", "rsi"))  # p0 = range id (esi at the call)
    elif kind == "bind53":
        # p0 = &color slot (rdx), p1 = depth (rcx), p2 = has | (prepare << 1)
        t.emit("4489c0" "83e001" "01c0" "83e601" "09f0" "4189c0")
    elif kind == "bind_fade":
        t.emit("31c9")  # p1 = no depth (stock 011EB9D0(ctx, 0, 1, 0))
        t.emit("41b805000000")  # p2 = has color | mark dirty (flag stores at 05252189)
    t.emit(b"\xbe" + struct.pack("<I", op))
    t.image()


def _tls_context(t, *, require_absent=True):
    """RAX = title TLS block, ZF/branch: stock when TLS-0x28 is live."""
    t.emit("65488b042558000000")
    t.rel("8b0d", TLS_INDEX)
    t.emit("488b04c8")
    if require_absent:
        t.emit("4883b8" + struct.pack("<I", CTX_SLOT).hex() + "00")  # cmp qword [rax+0x1318],0
        t.rel("0f85", "stock")


def build(base, row, iat):
    name, va, original, kind, extra = row
    t = _Thunk(base, va + SHIFT, original, {"state": iat})
    if kind in ("skip", "call", "tail", "peek", "fade_flag"):
        t.emit(TEST[extra["reg"]])
        t.rel("0f85", "stock")
    if kind in ("skip", "call", "tail"):
        _args(t, extra["op"], extra.get("args"))
        t.call("state")
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.restore()
        if kind == "tail":
            t.emit("c3")  # the stock tail jump would return to our caller
        else:
            t.resume(extra.get("rejoin"))
    elif kind in ("peek", "fade_flag"):
        t.emit(b"\xbe" + struct.pack("<I", OP_PEEK_PUSH))
        t.image()
        t.call("state")
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.emit("89c0")  # zero-extend the u32 result
        t.keep_result()
        t.restore()
        t.emit("85c0")
        t.rel("0f84", extra["clean"] + SHIFT)
        if kind == "peek":
            t.resume(extra["dirty"])
        else:
            # Stock re-tests RendererConfiguredSecondaryOutputEnable at 05252105 and
            # then branches at 0525212C; both operands are rejoined natively.
            t.emit("803d")
            t.rel("", SECONDARY_OUTPUT + SHIFT - 1)  # trailing imm8 follows the rel32
            t.emit("01")
            t.rel("e9", extra["dirty"] + SHIFT)
    elif kind == "video_peek":
        # RAX is the guest TLS pointer; the window ends with `jz clean`.
        t.emit("488378d800")  # cmp qword [rax-0x28], 0
        t.rel("0f85", "stock")
        t.emit(b"\xbe" + struct.pack("<I", OP_PEEK_PUSH))
        t.image()
        t.call("state")
        t.emit("83f802")
        t.rel("0f83", "reject")
        t.emit("89c0")
        t.keep_result()
        t.restore()
        t.emit("85c0")
        t.rel("0f84", extra["clean"] + SHIFT)
        t.rel("e9", extra["dirty"] + SHIFT)
        t.at("stock")
        t.restore()
        stock = bytes.fromhex(original)
        assert stock[-6:-4] == b"\x0f\x84", "video peek window must end with its jz"
        t.emit(stock[:-6])
        t.rel("0f84", extra["clean"] + SHIFT)
        t.resume()
        return t
    elif kind == "entry":
        _tls_context(t, require_absent=False)
        t.emit("488d9040130000")  # p0 = TLS + 0x1340
        t.emit(b"\xbe" + struct.pack("<I", OP_FADE))
        t.image()
        t.call("state")
        t.emit("83f801")
        t.rel("0f84", "stock")
        t.rel("0f87", "reject")
        t.restore()
        t.emit("c3")  # stock fade returns to the 5251F00 arm or its tail-jump caller
    elif kind in ("movie_begin", "movie_end"):
        if kind == "movie_begin":
            t.emit(_move("r10", "rcx"))  # _tls_context loads _tls_index into ECX
        _tls_context(t)
        if kind == "movie_begin":
            # p0 = target; p1 = RG bits from the entry RCX (kept in R10); p2 = BA bits
            # from XMM0; p3 = clear flag from DL. The wrapper's ESI=1 is stock metadata.
            t.emit(_move("r9", "rdx") + _move("rdx", "rdi") + bytes.fromhex("66490f7ec0") + _move("rcx", "r10"))
            op = OP_MOVIE_BEGIN
        else:
            t.emit(_move("rdx", "rdi") + _move("rcx", "rsi"))
            op = OP_MOVIE_END
        t.emit(b"\xbe" + struct.pack("<I", op))
        t.image()
        t.call("state")
        t.emit("83f801")
        t.rel("0f87", "reject")
        if kind == "movie_begin":
            t.emit("89c0")
            t.keep_result()
            t.restore()
            # Stock aggregate result: RAX=target, RDX=0x100 | old_dirty.
            t.emit("488d90000100004889f8")
            t.resume()
        else:
            t.restore()
            t.emit("c3")  # The wrapper already popped its frame.
    elif kind == "ctx_refuse":
        _tls_context(t)
        t.emit("488d9040130000")  # p0 = TLS + 0x1340
        if "flags_rbp" in extra:
            # p1 = the caller frame's flag byte (stock RBP is still live).
            t.emit("488d8d" + struct.pack("<i", extra["flags_rbp"]).hex())
        elif "arg" in extra:
            t.emit(b"\xb9" + struct.pack("<I", extra["arg"]))  # p1 = gate VA
        else:
            t.emit("31c9")
        t.emit(b"\xbe" + struct.pack("<I", extra["op"]))
        t.image()
        t.call("state")
        t.rel("e9", "reject")  # no native continuation exists; the export always refuses
    elif kind == "body_cut":
        _tls_context(t)
        t.emit("488d9040130000")  # p0 = TLS + 0x1340
        t.emit(b"\xbe" + struct.pack("<I", extra["op"]))
        t.image()
        t.call("state")
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.restore()
        t.resume(extra["rejoin"])
    elif kind == "composite":
        _tls_context(t)
        t.emit(_move("rdx", "rdi") + _move("rcx", "rsi") + bytes.fromhex("4c8d8040130000"))
        t.emit(b"\xbe" + struct.pack("<I", OP_COMPOSITE))
        t.image()
        t.call("state")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.resume()
    else:
        raise ValueError(kind)
    t.at("stock")
    t.restore()
    if kind in ("call", "composite", "movie_begin"):
        _exact_call(t, extra["callee"])
    elif kind in ("tail", "movie_end"):
        t.rel("e9", extra["callee"] + SHIFT)
    elif "rip" in extra:
        t.replay(*extra["rip"])
    else:
        t.replay()
    return t


def install_ui_composite(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iat = export_iat_rva(EXPORT)
    for row in SITES:
        t = build(scene_code_rva + len(scene_code), row, iat)
        scene_code.extend(t.finish())
        app_retarget(t.site, row[2], t.base, b"\xe9")
