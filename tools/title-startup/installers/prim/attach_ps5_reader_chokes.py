"""Reader choke points of the empty and menu frame (target/census/readers.md).

ELF VAs; PE RVA = VA + 0x10000. Bridges are in startup_reader_chokes.rs and
return 0 stock, 1 native, anything else -> focused UD2 (registers restored).

  SELECT      01989580 entry (8-byte prologue): prepare native selected targets,
              then always continue the stock body (status 0).
  RT-COLOR    0012A4D5..0012A4EA  colour CX pack of 00129BB0 (dirty 0x400000):
              1 -> skip sceAgcDcbSetCxRegistersIndirect, rejoin 0012A4EA.
  RT-DEPTH    0012A541..0012A556  depth CX pack, same contract, rejoin 0012A556.
  MATERIALIZE 01989C88 / 0002DDBC call 001945B0: stock only; native -> UD2.
  READ        ten `mov reg,[reg+18h]; vmov load` pairs in 0006E830 (DRAW-AUTO),
              0008DF30 (DRAW-INDEXED) and 0026A900 (COPY): stock only;
              native/unresolved -> UD2 after the binding is recorded.
  READ-SLOT   r41-h1: the same pair in the other stock emitters (SLOT_READS, 96 sites in
              20 emitters incl. the SH bind builder table copy 085267F0 and the
              scheduled-compute flush 00B76890). Null [view+18] only -> bridge -> UD2.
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

SELECT = sym("PrepareSelectedRenderTargets")
SELECT_PROLOGUE = "554889e541574156"
RT_COLOR, RT_COLOR_RESUME = sym("ReaderChokesSite4"), sym("ReaderChokesSite5")
RT_COLOR_BYTES = "488bbdc0feffff4b8d343eba10000000e8f6ebe308"
RT_DEPTH, RT_DEPTH_RESUME = sym("ReaderChokesSite6"), sym("ReaderChokesSite7")
RT_DEPTH_BYTES = "488bbdc0feffff488d7320ba11000000e88aebe308"
SET_CX_INDIRECT = sym("ReaderChokesSetCxIndirect")
MATERIALIZE_FN = sym("MaterializeColorTargetClear")
CLEAR_CALLS = (
    (sym("prepare_call_materialize_color_target"), "e823a980fe"),  # PrepareSelectedRenderTargets
    (sym("deferred_call_materialize_color_target"), "e8ef671600"),  # ProcessDeferredRendererOperations clear op
)
# (ELF VA, original 8 bytes, view register spill offset: 0x40 RAX, 0x30 RDX)
READS = (
    (sym("ReaderChokesReadsAnchor10"), "488b4018c5fa6f00", 0x40),
    (sym("ReaderChokesReadsAnchor11"), "488b5218c5fe6f02", 0x30),
    (sym("ReaderChokesReadsAnchor12"), "488b5218c5fa6f02", 0x30),
    (sym("ReaderChokesReadsAnchor13"), "488b5218c5fe6f02", 0x30),
    (sym("ReaderChokesReadsAnchor14"), "488b4018c5fa6f00", 0x40),
    (sym("ReaderChokesReadsAnchor15"), "488b5218c5fe6f02", 0x30),
    (sym("ReaderChokesReadsAnchor16"), "488b5218c5fa6f02", 0x30),
    (sym("ReaderChokesReadsAnchor17"), "488b5218c5fe6f02", 0x30),
    (sym("ReaderChokesReadsAnchor18"), "488b4018c5fc1000", 0x40),
    (sym("ReaderChokesReadsAnchor19"), "488b4018c5fc1000", 0x40),
)
# r41-h1 READ-SLOT: the slot-table descriptor copies of the remaining stock draw/dispatch
# emitters (ELF VA, original 8 bytes, view register spill offset 0x40 RAX / 0x30 RDX / 0x18 R8,
# emitter entry). Static scan of the ELF (tools/census/r41_h1/guard_sites.json); the
# view comes from the context slot tables ctx+0x40 / ctx+0x39C0 (085267F0: DCB-relative
# -0x125D0 / -0xEC50, the same tables). No direct branch targets the second instruction.
# The thunk tests [view+0x18] inline (flags preserved, red zone skipped) and calls
# skylinevice_reader_choke_read_slot only for a null slot, which stock would dereference.
SLOT_READS = (
    (sym("DrawDirectIndexedReader"), "488b4018c5fa6f00", 0x40, sym("EmitRetailDrawIndirectStateFlush_115B0")),
    (sym("DrawIndirectReader0"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_115B0")),
    (sym("DrawIndirectReader1"), "488b5218c5fa6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_115B0")),
    (sym("DrawIndirectReader2"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_115B0")),
    (sym("DrawInstancedIndexedReader"), "488b4018c5fa6f00", 0x40, sym("EmitRetailDrawIndirectStateFlush_14620")),
    (sym("DrawIndirectInstanceReader0"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_14620")),
    (sym("DrawIndirectInstanceReader1"), "488b5218c5fa6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_14620")),
    (sym("DrawIndirectInstanceReader2"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_14620")),
    (sym("ReaderChokesSlotReadsAnchor20"), "488b4018c5fa6f00", 0x40, sym("DrawRetailDirectIndexAuto")),
    (sym("DrawDirectIndexReader"), "488b5218c5fe6f02", 0x30, sym("DrawRetailDirectIndexAuto")),
    (sym("ReaderChokesSlotReadsAnchor23"), "488b5218c5fa6f02", 0x30, sym("DrawRetailDirectIndexAuto")),
    (sym("ReaderChokesSlotReadsAnchor25"), "488b5218c5fe6f02", 0x30, sym("DrawRetailDirectIndexAuto")),
    (sym("ReaderChokesSlotReadsAnchor27"), "488b4018c5fa6f00", 0x40, sym("EmitRetailComputeDispatchStateFlush_500F0")),
    (sym("ReaderChokesSlotReadsAnchor29"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_500F0")),
    (sym("ReaderChokesSlotReadsAnchor31"), "488b5218c5fa6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_500F0")),
    (sym("ReaderChokesSlotReadsAnchor33"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_500F0")),
    (sym("ReaderChokesSlotReadsAnchor35"), "488b4018c5fa6f00", 0x40, sym("EmitRetailDrawIndirectStateFlush_6B7D0")),
    (sym("ReaderChokesSlotReadsAnchor37"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_6B7D0")),
    (sym("ReaderChokesSlotReadsAnchor39"), "488b5218c5fa6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_6B7D0")),
    (sym("ReaderChokesSlotReadsAnchor41"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndirectStateFlush_6B7D0")),
    (sym("ReaderChokesSlotReadsAnchor43"), "488b4018c5fa6f00", 0x40, sym("EmitRetailDrawIndexIndirectStateFlush_71980")),
    (sym("ReaderChokesSlotReadsAnchor45"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndexIndirectStateFlush_71980")),
    (sym("ReaderChokesSlotReadsAnchor47"), "488b5218c5fa6f02", 0x30, sym("EmitRetailDrawIndexIndirectStateFlush_71980")),
    (sym("ReaderChokesSlotReadsAnchor49"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndexIndirectStateFlush_71980")),
    (sym("ReaderChokesSlotReadsAnchor51"), "488b4018c5fa6f00", 0x40, sym("ApplyRetailRectanglePassAndDrawState")),
    (sym("ReaderChokesSlotReadsAnchor53"), "488b5218c5fe6f02", 0x30, sym("ApplyRetailRectanglePassAndDrawState")),
    (sym("ReaderChokesSlotReadsAnchor55"), "488b5218c5fa6f02", 0x30, sym("ApplyRetailRectanglePassAndDrawState")),
    (sym("ReaderChokesSlotReadsAnchor57"), "488b5218c5fe6f02", 0x30, sym("ApplyRetailRectanglePassAndDrawState")),
    (sym("ReaderChokesSlotReadsAnchor59"), "488b4018c5fa6f00", 0x40, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor61"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor63"), "488b5218c5fa6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor65"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor67"), "488b4018c5fa6f00", 0x40, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor69"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor71"), "488b5218c5fa6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor73"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor75"), "488b4018c5fa6f00", 0x40, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor77"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor79"), "488b5218c5fa6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor81"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor83"), "488b4018c5fa6f00", 0x40, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor85"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor87"), "488b5218c5fa6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor89"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_9B250")),
    (sym("ReaderChokesSlotReadsAnchor91"), "488b4018c5fa6f00", 0x40, sym("EmitRetailComputeDispatchStateFlush_AF2A0")),
    (sym("ReaderChokesSlotReadsAnchor93"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_AF2A0")),
    (sym("ReaderChokesSlotReadsAnchor95"), "488b5218c5fa6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_AF2A0")),
    (sym("ReaderChokesSlotReadsAnchor97"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_AF2A0")),
    (sym("ReaderChokesSlotReadsAnchor99"), "488b4018c5fa6f00", 0x40, sym("RunRetailRegularPostAdmissionOwner")),
    (sym("ReaderChokesSlotReadsAnchor101"), "488b5218c5fe6f02", 0x30, sym("RunRetailRegularPostAdmissionOwner")),
    (sym("ReaderChokesSlotReadsAnchor103"), "488b5218c5fa6f02", 0x30, sym("RunRetailRegularPostAdmissionOwner")),
    (sym("ReaderChokesSlotReadsAnchor105"), "488b5218c5fe6f02", 0x30, sym("RunRetailRegularPostAdmissionOwner")),
    (sym("ReaderChokesSlotReadsAnchor107"), "488b4018c5fa6f00", 0x40, sym("EmitRetailComputeDispatchStateFlush_F22A0")),
    (sym("ReaderChokesSlotReadsAnchor109"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_F22A0")),
    (sym("ReaderChokesSlotReadsAnchor111"), "488b5218c5fa6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_F22A0")),
    (sym("ReaderChokesSlotReadsAnchor113"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_F22A0")),
    (sym("ReaderChokesSlotReadsAnchor115"), "488b4018c5fa6f00", 0x40, sym("EmitRetailComputeDispatchStateFlush_F22A0")),
    (sym("ReaderChokesSlotReadsAnchor117"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_F22A0")),
    (sym("ReaderChokesSlotReadsAnchor119"), "488b5218c5fa6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_F22A0")),
    (sym("ReaderChokesSlotReadsAnchor121"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_F22A0")),
    (sym("ReaderChokesSlotReadsAnchor123"), "488b4018c5fa6f00", 0x40, sym("EmitRetailComputeDispatchStateFlush_1236D0")),
    (sym("ReaderChokesSlotReadsAnchor125"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_1236D0")),
    (sym("ReaderChokesSlotReadsAnchor127"), "488b5218c5fa6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_1236D0")),
    (sym("ReaderChokesSlotReadsAnchor129"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_1236D0")),
    (sym("ReaderChokesSlotReadsAnchor131"), "488b4018c5fa6f00", 0x40, sym("EmitRetailDrawIndexIndirectStateFlush_1279C0")),
    (sym("ReaderChokesSlotReadsAnchor133"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndexIndirectStateFlush_1279C0")),
    (sym("ReaderChokesSlotReadsAnchor135"), "488b5218c5fa6f02", 0x30, sym("EmitRetailDrawIndexIndirectStateFlush_1279C0")),
    (sym("ReaderChokesSlotReadsAnchor137"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndexIndirectStateFlush_1279C0")),
    (sym("ReaderChokesSlotReadsAnchor139"), "488b4018c5fa6f00", 0x40, sym("EmitRetailDrawIndexedWithCameraStateFlush")),
    (sym("ReaderChokesSlotReadsAnchor141"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndexedWithCameraStateFlush")),
    (sym("ReaderChokesSlotReadsAnchor143"), "488b5218c5fa6f02", 0x30, sym("EmitRetailDrawIndexedWithCameraStateFlush")),
    (sym("ReaderChokesSlotReadsAnchor145"), "488b5218c5fe6f02", 0x30, sym("EmitRetailDrawIndexedWithCameraStateFlush")),
    (sym("ReaderChokesSlotReadsAnchor147"), "488b4018c5fa6f00", 0x40, sym("EmitRetailComputeDispatchStateFlush_14D220")),
    (sym("ReaderChokesSlotReadsAnchor149"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_14D220")),
    (sym("ReaderChokesSlotReadsAnchor151"), "488b5218c5fa6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_14D220")),
    (sym("ReaderChokesSlotReadsAnchor153"), "488b5218c5fe6f02", 0x30, sym("EmitRetailComputeDispatchStateFlush_14D220")),
    (sym("ReaderChokesSlotReadsAnchor155"), "488b4018c5fa6f00", 0x40, sym("RunRetailPassDrawIndirectAndDispatch_2E2040")),
    (sym("ReaderChokesSlotReadsAnchor157"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_2E2040")),
    (sym("ReaderChokesSlotReadsAnchor159"), "488b5218c5fa6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_2E2040")),
    (sym("ReaderChokesSlotReadsAnchor161"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_2E2040")),
    (sym("ReaderChokesSlotReadsAnchor163"), "488b4018c5fa6f00", 0x40, sym("RunRetailPassDrawIndirectAndDispatch_301320")),
    (sym("ReaderChokesSlotReadsAnchor165"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_301320")),
    (sym("ReaderChokesSlotReadsAnchor167"), "488b5218c5fa6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_301320")),
    (sym("ReaderChokesSlotReadsAnchor169"), "488b5218c5fe6f02", 0x30, sym("RunRetailPassDrawIndirectAndDispatch_301320")),
    (sym("ReaderChokesSlotReadsAnchor171"), "488b4018c5fa6f00", 0x40, sym("RetailAcbCondExecHelper_B76890")),
    (sym("ReaderChokesSlotReadsAnchor173"), "488b5218c5fe6f02", 0x30, sym("RetailAcbCondExecHelper_B76890")),
    (sym("ReaderChokesSlotReadsAnchor175"), "488b5218c5fa6f02", 0x30, sym("RetailAcbCondExecHelper_B76890")),
    (sym("ReaderChokesSlotReadsAnchor177"), "488b5218c5fe6f02", 0x30, sym("RetailAcbCondExecHelper_B76890")),
    (sym("ReaderChokesSlotReadsAnchor179"), "488b4018c5fa6f00", 0x40, sym("ReaderChokesSlotReadsSite180")),
    (sym("ReaderChokesSlotReadsAnchor181"), "488b5218c5fe6f02", 0x30, sym("ReaderChokesSlotReadsSite180")),
    (sym("ReaderChokesSlotReadsAnchor183"), "488b5218c5fa6f02", 0x30, sym("ReaderChokesSlotReadsSite180")),
    (sym("ReaderChokesSlotReadsAnchor185"), "488b5218c5fe6f02", 0x30, sym("ReaderChokesSlotReadsSite180")),
    (sym("ReaderChokesSlotReadsAnchor187"), "488b4018c5f81000", 0x40, sym("ResolveResourcePointersWithNullFallback")),
    (sym("ReaderChokesSlotReadsAnchor189"), "498b7818c5fc100f", 0x18, sym("ResolveResourcePointersWithNullFallback")),
    (sym("ReaderChokesSlotReadsAnchor191"), "498b7818c5f8100f", 0x18, sym("ResolveResourcePointersWithNullFallback")),
    (sym("ReaderChokesSlotReadsAnchor193"), "498b7818c5fc100f", 0x18, sym("ResolveResourcePointersWithNullFallback")),
)
_SLOT_CMP = {0x40: "4883781800", 0x30: "48837a1800", 0x18: "4983781800"}  # cmp qword [reg+18h], 0
# Check-only anchors: the stock edges the contracts rely on.
ANCHORS = (
    (sym("ReaderChokesAnchorsAnchor195"), "4d8bb4d9d0240100"),        # r14 = ctx+124D0[rbx]
    (sym("ReaderChokesAnchorsAnchor196"), "498b9910250100"),          # rbx = ctx+12510 depth
    (sym("ReaderChokesAnchorsAnchor197"), "4c8bb4d8d0240100"),        # materialize view = ctx+124D0[rbx]
    (sym("ReaderChokesAnchorsAnchor198"), "4983c620"),                # rsi = view + 0x20
    (sym("ReaderChokesAnchorsAnchor199"), "817a5c00040000"),          # backing +5C metadata gate
    (sym("ReaderChokesAnchorsAnchor200"), "8b871c250100"),            # colour count ctx+1251C
    (sym("ReaderChokesAnchorsAnchor201"), "488db3600c0000"),          # deferred clear record rbx+C60
    (sym("ReaderChokesAnchorsAnchor202"), "488b4628"),                # COPY: view = backing+28
    (sym("ReaderChokesAnchorsAnchor203"), "498b4628"),                # COPY: view = backing+28
)
WINDOWS = ((SELECT, SELECT_PROLOGUE), (RT_COLOR, RT_COLOR_BYTES), (RT_DEPTH, RT_DEPTH_BYTES)) \
    + CLEAR_CALLS + tuple((va, raw) for va, raw, _ in READS) \
    + tuple((va, raw) for va, raw, _, _ in SLOT_READS)
SYMBOLS = {
    "select": b"skylinevice_reader_choke_select",
    "target": b"skylinevice_reader_choke_target",
    "materialize": b"skylinevice_reader_choke_materialize",
    "read": b"skylinevice_reader_choke_read",
    "read_slot": b"skylinevice_reader_choke_read_slot",
}
EXPORTS = tuple(SYMBOLS.values())

SPILL_R11 = "4c8b9c2400020000"  # mov r11, [rsp+0x200]


def _mov_esi(value):
    return b"\xbe" + value.to_bytes(4, "little")


def select_thunk(base, iats):
    t = _Thunk(base, _pe(SELECT), SELECT_PROLOGUE, iats)
    t.emit(SPILL_R11)
    t.emit("498b7320")  # rsi = ctx (rdi)
    t.emit("498b5328")  # rdx = mask (rsi)
    t.emit("498b4b30")  # rcx = depth flag (rdx)
    t.image()
    t.call("select")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    return t.finish()


def target_thunk(base, site, original, resume, depth, iats):
    t = _Thunk(base, _pe(site), original, iats)
    if depth:
        t.emit("4889da")      # rdx = view (rbx)
        t.emit("b9ff000000")  # ecx = 0xFF
    else:
        t.emit("4c89f2")      # rdx = view (r14)
        t.emit("4889d9")      # rcx = slot (rbx)
    t.emit(SPILL_R11)
    t.emit("4d8b4310")        # r8 = ctx (r9)
    t.emit(_mov_esi(site))
    t.image()
    t.call("target")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.emit(bytes.fromhex(original)[:-5])
    t.rel("e8", _pe(SET_CX_INDIRECT))
    t.rel("e9", _pe(resume))
    t.at("native")
    t.restore()
    t.rel("e9", _pe(resume))
    return t.finish()


def clear_thunk(base, site, original, iats):
    t = _Thunk(base, _pe(site), original, iats)
    t.emit(SPILL_R11)
    t.emit("498b5328")  # rdx = register record (rsi)
    t.emit(_mov_esi(site))
    t.image()
    t.call("materialize")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    # Entered by JMP: the stack args sit exactly where the original CALL saw them.
    t.rel("e8", _pe(MATERIALIZE_FN))
    t.rel("e9", _pe(site) + 5)
    return t.finish()


def read_thunk(base, site, original, spill_offset, iats):
    t = _Thunk(base, _pe(site), original, iats)
    t.emit(SPILL_R11)
    t.emit("498b53" + f"{spill_offset:02x}")  # rdx = view register
    t.emit(_mov_esi(site))
    t.image()
    t.call("read")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    return t.finish()


def slot_thunk(base, site, original, spill_offset, iats):
    """Inline null-slot test, then the READ-SLOT bridge only for a null [view+0x18]."""
    restore_rsp = "488da42480000000"  # lea rsp,[rsp+0x80]
    head = bytearray.fromhex("488d642480" "9c" + _SLOT_CMP[spill_offset])  # lea rsp,-0x80; pushfq; cmp
    fast = bytearray.fromhex("9d" + restore_rsp + original)
    head += b"\x74" + bytes((len(fast) + 5,))  # je slow
    head += fast
    head += b"\xe9" + (_pe(site) + len(original) // 2 - (base + len(head) + 5)).to_bytes(4, "little", signed=True)
    head += bytes.fromhex("9d" + restore_rsp)  # slow: flags and rsp back to the site state
    t = _Thunk(base + len(head), _pe(site), original, iats)
    t.emit(SPILL_R11)
    t.emit("498b53" + f"{spill_offset:02x}")  # rdx = view register
    t.emit(_mov_esi(site))
    t.image()
    t.call("read_slot")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    return bytes(head) + t.finish()


def install_reader_chokes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede any retarget. Returns the number of cuts."""
    for elf, original in WINDOWS + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected reader-choke bytes at ELF {elf:#010x}")
    spans = sorted((elf, elf + len(raw) // 2) for elf, raw in WINDOWS)
    for (_, end), (start, _) in zip(spans, spans[1:]):
        if start < end:
            raise ValueError(f"overlapping reader-choke windows at ELF {start:#010x}")
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    code, patches = bytearray(), []

    def add(site, original, build):
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(build(address))
        patches.append((_pe(site), original, address, b"\xe9"))

    add(SELECT, SELECT_PROLOGUE, lambda a: select_thunk(a, iats))
    add(RT_COLOR, RT_COLOR_BYTES,
        lambda a: target_thunk(a, RT_COLOR, RT_COLOR_BYTES, RT_COLOR_RESUME, False, iats))
    add(RT_DEPTH, RT_DEPTH_BYTES,
        lambda a: target_thunk(a, RT_DEPTH, RT_DEPTH_BYTES, RT_DEPTH_RESUME, True, iats))
    for site, original in CLEAR_CALLS:
        add(site, original, lambda a, s=site, o=original: clear_thunk(a, s, o, iats))
    for site, original, spill in READS:
        add(site, original, lambda a, s=site, o=original, r=spill: read_thunk(a, s, o, r, iats))
    for site, original, spill, _emitter in SLOT_READS:
        add(site, original, lambda a, s=site, o=original, r=spill: slot_thunk(a, s, o, r, iats))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
