"""Scaleform prepared-batch draw 01A1FFA0 with a null console context (r78, ui/startup_sf_hal_draw.rs).

DrawRetailUiPreparedPrimitiveBatches (HAL vslot +198, Scaleform
ShaderHAL::DrawProcessedPrimitive) is CPU logic interleaved with six console
windows that read the per-thread command context [HAL+9BA0] (null natively).
Each window is cut only for a null context; a live context replays the
original bytes. All CPU work between the windows (material selection,
uniform packing into HAL+12B0, dirty-range scan, blend-mode selection, frame
owner retains, mesh-cache LRU move) runs stock.

  op 0  01A20D6F..01A20D8B  constant publication: the dirty vec4 ranges of the
        VS (eax end, r8d start, ecx first float) and PS (r12d end, r13d start,
        ebx first float) uniform arrays at [rbp-0xD0] go to the console
        constant slots [[HAL+2580]+0A]>>2 / +0C>>2 (00090520 copies them into
        the DCB; ctx+5540[slot] is the pass table F entry). R13 is handed over
        in the spilled R11 slot. Resumes 01A20E2E with R14 = 0 (the context).
  op 1  01A20E69  ctx+121D0 vertex declaration store; RAX = record
        [[[HAL+2578]+10]+10]. Resumes 01A20E81 (HAL+2588 cache store stays stock).
  op 2  01A20E88..01A21023  texture user-data words HAL+9B50 (count HAL+9B60)
        into ctx SGPR shadows and SetShRegisterRangeDirect: console only.
        Resumes 01A21023 with R12 = [rbp-0xB0].
  --    01A210A4  with a null context the stock blend selection 01A210B1..E6 is
        still run (it reads only HAL fields); stock skips it because it has no
        context to write. The resulting colour id goes to op 3.
  op 3  01A210EF  ctx+12228 colour id compare/store; CX = word [HAL+9F02+2*idx].
        Resumes 01A210FC (HAL+212 store stays stock).
  op 4  01A211E2..01A2122F  stream 0 / index object bind (ctx+122B0/123C8/124C8);
        RAX = [[entry+60]+60] vertex record, RSI = [[entry+68]+60] index record,
        RDX = [entry+70] byte offset, EDI = stride, R8 = entry, RBX = batch.
        Resumes 01A21239 (first index [entry+80]>>1).
  op 5  01A21269..01A21290  01A21276 RendererDrawIndexed(ctx, count, first, 0) and
        the ctx rollover check: the native indexed draw (ESI = count, RDX =
        first index). Resumes the CPU continuation 01A21290.
  op 6  01A22245  batch type 2 (SubmitRetailScaleformInstancedIndexedBatch):
        not served, the focused stop after the bridge log.
  op 7  08D063B2  complex mesh draw. The earlier stream helper returns the
        base index at 08CF8068 only for this caller without a console context.
        The stock CPU callbacks run through the draw handoff. RDI in the
        spill holds the interface. Resume at 08D063D1 after the submit call.

BeginDisplay default render target (export skylinevice_sf_default_target,
ui/startup_sf_default_target.rs):
  0050E3BE..0050E3CE  `mov rax,[HAL+9BA0]; test rax,rax; jz 0050E49B`. A live
        context reloads RAX and resumes 0050E3CE (stock). With a null context the
        native owner supplies the selected regular pass's colour / depth engine
        view records (the records stock reads from [ctx+124D0] / [ctx+12510]) in
        RSI / RDX and resumes 0050E3EA (stock 0050E700 builds the RenderTarget,
        0050C0F0 pushes it); status 0 takes the stock skip 0050E49B; 2 traps.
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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _Light
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORT = b"skylinevice_sf_hal_draw"
DEFAULT_TARGET_EXPORT = b"skylinevice_sf_default_target"
EXPORTS = (EXPORT, DEFAULT_TARGET_EXPORT)
OP_CONST, OP_DECL, OP_TEX, OP_COLOUR, OP_STREAMS, OP_SUBMIT, OP_INSTANCED = range(7)
OP_COMPLEX = 7

# (ELF VA, original bytes, native resume ELF VA)
CONST_SITE = (sym("SfHalDrawConstantsWindow"),
              "488b9550ffffff488bb260250000488b92802500004c8bb6a09b0000", sym("SfHalDrawConstantsResume"))
DECL_SITE = (sym("SfHalDrawDeclarationStore"), "493986d0210100", sym("SfHalDrawDeclarationResume"))
TEX_SITE = (sym("SfHalDrawTextureWindow"), "4d8b96d8210100", sym("SfHalDrawTextureResume"))
BLEND_LOAD = (sym("SfHalDrawBlendContextLoad"), "498b8424a09b0000", sym("SfHalDrawBlendSelection"))
COLOUR_SITE = (sym("SfHalDrawColourStore"), "66398828220100", sym("SfHalDrawColourResume"))
STREAM_SITE = (sym("SfHalDrawStreamBind"), "498b8c24a09b0000", sym("SfHalDrawStreamResume"))
SUBMIT_SITE = (sym("SfHalDrawSubmitContextLoad"), "4d8bb424a09b0000", sym("ScaleformPostDrawCpuContinuation"))
INSTANCED_SITE = (sym("SfHalDrawInstancedSubmit"), "8b4b484c89e74989d0", None)
DEFAULT_TARGET_SITE = (sym("SfHalDefaultTargetContextLoad"), "488b83a09b00004885c00f84cd000000", sym("SfHalDefaultTargetBuild"))

MASK_BEGIN_DEPTH = (sym("SfHalMaskBeginDepthLoad"), "488b8ba09b0000488b8910250100", sym("SfHalMaskBeginDepthTest"))
MASK_REPEAT_DEPTH = (sym("SfHalMaskRepeatDepthLoad"), "488b93a09b0000488b9210250100", sym("SfHalMaskRepeatDepthTest"))
MASK_POP_ROOT = sym("ScaleformHalComplexEmitFilterPop")
MASK_POP_DEPTH = (MASK_POP_ROOT + 0x159, "488b93a09b0000488b9210250100", MASK_POP_ROOT + 0x167)
MASK_DEPTH_SITES = (MASK_BEGIN_DEPTH, MASK_REPEAT_DEPTH, MASK_POP_DEPTH)
COMPLEX_STREAM = (0x08CF8012, "498b96a09b0000", 0x08CF8068)
COMPLEX_RETURN = 0x08D05B56
COMPLEX_DRAW = (0x08D063B2, "e809adc1f7", 0x08D063D1)

# Original bytes the cuts depend on (ELF VA, bytes).
ANCHORS = (
    (0x08D05B03, "4180bda812000000"),
    (COMPLEX_RETURN - 5, "e84a24ffff"),
    (COMPLEX_STREAM[2], "488b8380000000"),
    (COMPLEX_DRAW[2] - 5, "e8af1cffff"),
    (MASK_BEGIN_DEPTH[2], "4885c97426"),
    (MASK_REPEAT_DEPTH[2], "4885d2741e"),
    # 01A1DD71..01A1DDA4 forms R14 = [HAL+1A8] + [HAL+1B0]*340h.
    (MASK_POP_ROOT + 0x21, "488b93b00100004c8bb3a80100004869ca40030000418b440ed485c00f8401010000"
                           "4885d20f84f80000004901ce41807ef0010f85f5000000"),
    (MASK_POP_ROOT + 0x14F, "31c941884ef141884ef3"),
    (MASK_POP_DEPTH[2], "4885d27428"),
    (sym("SfHalDrawConstantsResume"), "488b85e8feffff488b8d50ffffff"),   # 01A20E2E: rax=[rbp-118], rcx=[rbp-B0]
    (sym("SfHalDrawDeclarationResume"), "48898188250000"),               # 01A20E81: HAL+2588 = decl (CPU)
    (sym("SfHalDrawTextureResume"), "418b44245c488b9de0feffffa820"),     # 01A21023: flags, batch, bit 20
    (sym("SfHalDrawBlendContextLoad") + 8, "4885c0744b"),                 # test rax,rax; jz 01A210FC
    (sym("SfHalDrawBlendSelection"), "85ff7408"),                         # 01A210B1: selection uses only HAL fields
    (sym("SfHalDrawColourStore") + 7, "0f8581150000"),                    # jnz 01A2267D after the compare
    (sym("SfHalDrawColourResume"), "41889c2412020000"),                   # 01A210FC: HAL+212 = bl
    (sym("SfHalDrawStreamResume"), "498b908000000048d1ea"),               # 01A21239: rdx=[r8+80]>>1
    (sym("SfHalDrawSubmitContextLoad") + 8, "31c94c89f7"),                # xor ecx; mov rdi,r14 (then PUBLISH_TAPS[0])
    (sym("ScaleformPostDrawCpuContinuation"), "498b0424"),                # 01A21290: CPU continuation
    (sym("SfHalDrawInstancedSubmit") + 9, "4531c9e82a5f2d07"),            # xor r9d; call 08CF8180
    (sym("SfHalDefaultTargetStackCheck"), "4883bbb0010000000f85bf000000488bb0d0240100488b9010250100"),
    (sym("SfHalDefaultTargetBuild"), "4889dfe80e030000"),                  # 0050E3EA: mov rdi,rbx; call 0050E700
    (sym("SfHalDefaultTargetSkip"), "4889dfe80dfbffff"),                   # 0050E49B: mov rdi,rbx; call 0050DFB0
)

_SPILL = "4c8b9c2400020000"   # mov r11,[rsp+0x200]: the GPR spill (r11,r10,r9,r8,rdi,rsi,rdx,rcx,rax)


def _bridge(t, op):
    # (image, op, spill, rbp, rbx, r12)
    t.emit(_SPILL)
    t.emit("4c89da")                                   # mov rdx,r11
    t.emit("4889e9")                                   # mov rcx,rbp
    t.emit("4989d8")                                   # mov r8,rbx
    t.emit("4d89e1")                                   # mov r9,r12
    t.emit(b"\xbe" + op.to_bytes(4, "little"))         # mov esi,op
    t.image()
    t.call("draw")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()


def build_const(base, iat):
    va, original, resume = CONST_SITE
    t = _Thunk(base, _pe(va), original, {"draw": iat})
    t.restore()
    t.emit(original)                                   # the four loads, R14 = [HAL'+9BA0]
    t.emit("4d85f6")                                   # test r14,r14
    t.rel("0f85", _pe(va) + len(t.original))          # live context: stock 01A20D8B
    t.emit(_save_again())
    t.emit(_SPILL)
    t.emit("4d892b")                                   # mov [r11],r13 (PS start, op 0 input)
    _bridge(t, OP_CONST)
    t.emit("4531f6")                                   # xor r14d,r14d: the null context
    t.resume(resume)
    return t


def _save_again():
    from installers.prim.attach_ps5_txd_views import _SAVE
    return _SAVE


def _null_cut(base, site, iat, op, test, *, after=""):
    va, original, resume = site
    t = _Thunk(base, _pe(va), original, {"draw": iat})
    t.emit(test)
    t.rel("0f85", "stock")
    _bridge(t, op)
    if after:
        t.emit(after)
    t.resume(resume)
    t.at("stock")
    t.restore()
    t.replay()
    return t


def build_decl(base, iat):
    return _null_cut(base, DECL_SITE, iat, OP_DECL, "4d85f6")       # test r14,r14


def build_tex(base, iat):
    # R12 = [rbp-0xB0] (HAL) for 01A21023, as the skipped 01A21003 load sets it.
    return _null_cut(base, TEX_SITE, iat, OP_TEX, "4d85f6", after="4c8ba550ffffff")


def build_blend_load(base, iat=None):
    del iat
    va, original, selection = BLEND_LOAD
    t = _Thunk(base, _pe(va), original, {})
    t.restore()
    t.emit(original)                                   # mov rax,[r12+9BA0]
    t.emit("4885c0")
    t.rel("0f85", _pe(va) + len(t.original))          # live context: stock test/jz at 01A210AC
    t.rel("e9", _pe(selection))                        # null: run the CPU selection 01A210B1
    return t


def build_colour(base, iat):
    return _null_cut(base, COLOUR_SITE, iat, OP_COLOUR, "4885c0")   # test rax,rax


def build_streams(base, iat):
    return _null_cut(base, STREAM_SITE, iat, OP_STREAMS, "4983bc24a09b000000")


def build_submit(base, iat):
    return _null_cut(base, SUBMIT_SITE, iat, OP_SUBMIT, "4983bc24a09b000000")


def build_instanced(base, iat):
    va, original, _ = INSTANCED_SITE
    t = _Thunk(base, _pe(va), original, {"draw": iat})
    t.emit("4983bc24a09b000000")
    t.rel("0f85", "stock")
    _bridge(t, OP_INSTANCED)                           # always refuses after its log
    t.at("stock")
    t.restore()
    t.replay()
    return t


def build_complex_stream(base, iat=None):
    del iat
    va, original, resume = COMPLEX_STREAM
    t = _Thunk(base, _pe(va), original, {})
    t.emit(original)                                    # mov rdx,[r14+9BA0]
    t.emit(_SPILL)
    t.emit("49895330")                                  # replay RDX through the saved slot
    t.emit("4885d2")
    t.rel("0f85", "stock")
    t.rel("4c8d1d", _pe(COMPLEX_RETURN))                # lea r11,[rip+return]
    t.emit("4c395d08")                                  # cmp [rbp+8],r11
    t.rel("0f85", "stock")
    t.restore()
    t.resume(resume)
    t.at("stock")
    t.restore()
    t.resume()
    return t


def build_complex_draw(base, iat):
    va, original, resume = COMPLEX_DRAW
    t = _Thunk(base, _pe(va), original, {"draw": iat})
    t.emit("4983bda09b000000")                          # cmp qword [r13+9BA0],0
    t.rel("0f85", "stock")
    _bridge(t, OP_COMPLEX)
    t.resume(resume)
    t.at("stock")
    t.restore()
    # Tail transfer with the original 08D063B7 return word and live inputs.
    call = _Light(base + len(t.code))
    call.stock_call(va, t.original)
    t.emit(call.code)
    return t


def build_default_target(base, iat):
    va, original, resume = DEFAULT_TARGET_SITE
    t = _Thunk(base, _pe(va), original, {"target": iat})
    t.emit("4883bba09b000000")                          # cmp qword [rbx+9BA0],0
    t.rel("0f85", "stock")
    t.emit(_SPILL)
    t.emit("498d4b28")                                  # lea rcx,[r11+28]: out -> saved rsi, rdx
    t.emit("4889ea")                                    # mov rdx,rbp
    t.emit("4889de")                                    # mov rsi,rbx
    t.image()
    t.call("target")
    t.emit("83f801")
    t.rel("0f84", "records")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.rel("e9", _pe(sym("SfHalDefaultTargetSkip")))     # stock skip 0050E49B
    t.at("records")
    t.restore()                                         # RSI / RDX = colour / depth records
    t.resume(resume)                                    # 0050E3EA -> stock 0050E700
    t.at("stock")
    t.restore()
    t.emit(original[:14])                               # mov rax,[rbx+9BA0] (non-null)
    t.rel("e9", _pe(sym("SfHalDefaultTargetStackCheck")))
    return t


SITES = (CONST_SITE, DECL_SITE, TEX_SITE, BLEND_LOAD, COLOUR_SITE, STREAM_SITE, SUBMIT_SITE, INSTANCED_SITE,
         DEFAULT_TARGET_SITE, COMPLEX_STREAM, COMPLEX_DRAW) + MASK_DEPTH_SITES

# The indexed submit has one owner (this installer). With a live console
# context the stock route continues from 01A21271 into these two typed taps of
# the Scaleform publication bridge (startup_sf_publish.rs ops 5/6), moved here
# from attach_ps5_sf_publish: (op, ELF VA, original bytes, callee).
#   01A21276 call RendererDrawIndexed: publish the receipt for this draw, then
#            tail-transfer to the callee with the original return word 01A2127B;
#   01A2127B mov r15,[r14+12118]: clear an unconsumed receipt and replay.
# With a null context op 5 at 01A21269 records the draw natively and resumes
# the CPU continuation 01A21290, so neither tap runs (the publication bridge
# has nothing to publish without a context).
PUBLISH_EXPORT = b"skylinevice_sf_publish"
PUBLISH_TAPS = (
    (5, sym("SubmitRetailUiIndexedBatch"), "e8b5cc66fe", sym("RendererDrawIndexed")),
    (6, sym("SfPublishSitesAnchor11"), "4d8bbe18210100", None),
)


def windows():
    return (tuple((va, raw) for va, raw, _ in SITES) + ANCHORS
            + tuple((va, raw) for _, va, raw, _ in PUBLISH_TAPS))


def install_publish_taps(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    from installers.ui.attach_ps5_sf_publish import build_tap
    for _, va, raw, _ in PUBLISH_TAPS:
        if read_instructions(_pe(va), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected Scaleform submit tap bytes at ELF {va:#010x}")
    iats = {"bridge": export_iat_rva(PUBLISH_EXPORT)}
    patches = []
    for op, va, raw, callee in PUBLISH_TAPS:
        entry = scene_code_rva + len(scene_code)
        scene_code.extend(build_tap(entry, op, va, raw, callee, iats).finish())
        patches.append((_pe(va), raw, entry, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    return len(patches)


def build_mask_depth(base, site):
    # The stock test at the join overwrites flags. Only use its input register
    # as scratch, preserving the pre-zeroed AL (begin) or CL (repeat/pop).
    _, original, resume = site
    if site == MASK_BEGIN_DEPTH:
        test, top, holder, depth = "4885c9", "488b8fc0fcffff", "488b4918", "488b4928"  # RCX, E=RDI
    else:
        top = "498b96c0fcffff" if site == MASK_POP_DEPTH else "488b90c0fcffff"  # E=R14 or RAX
        test, holder, depth = "4885d2", "488b5218", "488b5228"  # RDX
    t = _Light(base)
    t.raw(original[:14])                # context from HAL+9BA0
    t.raw(test)
    native = t.branch("0f84")
    t.raw(original[14:])                # live context+12510
    t.rel("e9", _pe(resume))
    t.bind([native])
    for load in (top, holder):           # [E-340h] -> [target+18h]
        t.raw(load)
        t.raw(test)
        t.rel("0f84", _pe(resume))      # absent link: stock provisioning sees zero
    t.raw(depth)                        # retained holder+28h
    t.rel("e9", _pe(resume))
    return t.code


def install_sf_hal_draw(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw in windows():
        value = bytes.fromhex(raw)
        if read_instructions(_pe(va), len(value)) != value:
            raise ValueError(f"Unexpected Scaleform HAL draw bytes at ELF {va:#010x}")
    iat = export_iat_rva(EXPORT)
    builds = (
        (build_const, CONST_SITE), (build_decl, DECL_SITE), (build_tex, TEX_SITE),
        (build_blend_load, BLEND_LOAD), (build_colour, COLOUR_SITE),
        (build_streams, STREAM_SITE), (build_submit, SUBMIT_SITE),
        (build_instanced, INSTANCED_SITE), (build_default_target, DEFAULT_TARGET_SITE),
        (build_complex_stream, COMPLEX_STREAM), (build_complex_draw, COMPLEX_DRAW),
    )
    patches = []
    for build, (va, raw, _) in builds:
        t = build(scene_code_rva + len(scene_code),
                  export_iat_rva(DEFAULT_TARGET_EXPORT) if build is build_default_target else iat)
        scene_code.extend(t.finish())
        patches.append((t.site, raw, t.base, b"\xe9"))
    for site in MASK_DEPTH_SITES:
        va, raw, _ = site
        entry = scene_code_rva + len(scene_code)
        scene_code.extend(build_mask_depth(entry, site))
        patches.append((_pe(va), raw, entry, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    return len(patches) + install_publish_taps(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                               read_instructions)
