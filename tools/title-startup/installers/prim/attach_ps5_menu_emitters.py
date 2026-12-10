"""Engine-side rectangle and direct-compute entry cuts (ELF VAs)."""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

RECTANGLE = sym("ApplyRetailRectanglePassAndDrawState")
DISPATCH = sym("RecordScheduledItemComputeDispatch")
DIRECT_AUTO = sym("DrawRetailDirectIndexAuto")
INSTANCED_INDEX = sym("EmitRetailInstancedIndexedDraw")
ENTRIES = (RECTANGLE, DISPATCH, DIRECT_AUTO, INSTANCED_INDEX)
# te3ff: indirect draw/dispatch emitters cut for the native job scope only (thread render state
# block): the bridge logs once and skips there (1) and replays the stock body otherwise (0).
# Visibility mode is pinned to 0, so their mode-1/2 callers are not expected in that scope.
BLOCK_ENTRIES = (
    sym("EmitRetailDrawIndirectStateFlush_115B0"),
    sym("EmitRetailDrawIndirectStateFlush_14620"),
    sym("EmitRetailDrawIndexIndirectStateFlush_71980"),
    sym("EmitRetailDrawIndexIndirectStateFlush_1279C0"),
    sym("DcbIfDrawIndirectCount_Candidate"),
    sym("DcbDispatchIndirectWithStateFlush"),
    sym("RecordContextIndirectComputeDispatch"),
)
ALL_ENTRIES = ENTRIES + BLOCK_ENTRIES
PROLOGUE = "554889e541574156"
WINDOWS = tuple((va, PROLOGUE) for va in ALL_ENTRIES)
ANCHORS = (
    (sym("MenuEmittersAnchorsAnchor5"), "e80646ef08"),           # instance count
    (sym("GateImmediateGraphicsDraw"), "f7c1000000e0740f"),   # draw-enable gate
    (sym("call_sceAgcDcbDrawIndexAuto_74c00"), "e82b45ef08"),           # non-indexed
    (sym("MenuEmittersAnchorsAnchor8"), "e85043ef08"),           # unresolved user-config write
    (sym("MenuEmittersAnchorsAnchor9"), "e86043ef08"),           # quad index path
    (sym("MenuEmittersAnchorsAnchor10"), "458b8424a0e6010041f6c001750f"),  # compute-enable gate
    (sym("MenuEmittersAnchorsAnchor11"), "e997826408"),           # stock dispatch tail jump
    (sym("MenuEmittersAnchorsAnchor12"), "e817a81000"),           # direct auto state flush
    (sym("MenuEmittersAnchorsAnchor13"), "e8449df408"),           # direct auto packet
    (sym("MenuEmittersAnchorsAnchor14"), "e82d99e2ff"),           # indexed state flush
    (sym("MenuEmittersAnchorsAnchor15"), "e9368ec608"),           # indexed tail jump
)
EXPORTS = (b"skylinevice_menu_emit",)


def entry_thunk(base, entry, iat):
    t = _Thunk(base, _pe(entry), PROLOGUE, {"emit": iat})
    t.emit("4c8b9c2400020000")  # r11 = spill block
    t.emit("498b5320")          # rdx = ctx (rdi)
    t.emit("498b4b28")          # rcx = a (rsi)
    t.emit("4d8b4330")          # r8  = b (rdx)
    t.emit("4d8b4b38")          # r9  = c (rcx)
    t.emit(b"\xbe" + entry.to_bytes(4, "little"))
    t.image()
    t.emit("4883ec10")          # aligned stack argument area, separate from YMM spill
    t.emit("4d8b4318")          # r8 = guest r8 (temporary; reload b below)
    t.emit("4c890424")          # arg 7 = guest r8
    t.emit("4d8b4330")          # r8 = b
    t.call("emit")
    t.emit("4883c410")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.emit("c3")                # void producer; return to untouched caller
    return t.finish()


def install_menu_emitters(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, raw in WINDOWS + ANCHORS:
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"unexpected menu emitter bytes at ELF {elf:#010x}")
    code, patches = bytearray(), []
    iat = export_iat_rva(EXPORTS[0])
    for entry in ALL_ENTRIES:
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(entry_thunk(address, entry, iat))
        patches.append((_pe(entry), PROLOGUE, address, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
