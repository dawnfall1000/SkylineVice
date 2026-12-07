"""Checked entry detours for the raw-view primitive 0135DB40 and its
deferred-view destroyer 08521AA0 (ELF VAs; PE RVA = VA + 0x10000).

0135DB40 entry dispatcher, in order:
  1. typed-grid policy arm (skylinevice_prim_typedgrid_entry, site RAW):
     1 -> return null (native alias in the host registry), >1 -> UD2.
  2. raw-view owner (skylinevice_prim_rawview_entry):
     0 -> replay the original prologue and continue stock with the caller's
          own return word and registers;
     4 -> late view of a natively placed backing: run the stock constructor as
          a subroutine (record + 0E3D1F10 queue stay stock), then
          skylinevice_prim_rawview_late: 1 -> return the view, 3 -> destroy it
          through stock 08521AA0 and return null (original failure value);
     anything else -> focused UD2.
  3. The immediate and materialized arms reach 0135DC79 / 0135E0BD after
     clamp. The shared call thunk resolves a native root, returns true/false
     into the original continuation, or tail-calls the stock builder.
08521AA0 and 01BCBAB0: unpublish native identity before stock unlink/release.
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
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE

RAW = sym("PrimRawviewRaw")
DESTROY = sym("PrimRawviewDestroy")
PROLOGUE = "554889e541574156"  # push rbp; mov rbp,rsp; push r15; push r14
RELEASE = sym("PrimRawviewRelease")
IMMEDIATE = sym("PrimRawviewImmediate")
DESCRIPTOR = sym("PrimRawviewDescriptor")
IMMEDIATE_CALL = "e8d2040000"
# w2-01: the same descriptor primitive when tag-2 entry +0x10 == 1.
MATERIALIZED = (sym("PrimRawviewMaterializedAnchor6"), "e88e000000")
WINDOWS = ((RAW, PROLOGUE), (DESTROY, PROLOGUE), (RELEASE, PROLOGUE), (IMMEDIATE, IMMEDIATE_CALL), MATERIALIZED)
# Check-only anchors: stock record/queue/drain edges this contract relies on.
ANCHORS = (
    (sym("PrimRawviewAnchorsAnchor7"), "4885ff0f84c6040000"),          # null root -> 0135E038
    (sym("PrimRawviewAnchorsAnchor8"), "41f64710040f842c010000"),      # immediate flag test
    (sym("PrimRawviewAnchorsAnchor9"), "807811ff0f848bfeffff"),        # tag-2 slot 0xFF -> immediate
    (sym("PrimRawviewAnchorsAnchor10"), "807910010f84a0020000"),        # materialized -> 0135E150
    (sym("PrimRawviewAnchorsAnchor11"), "488b0de840070d"),              # 0E3D1F10 deferred queue
    (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff"),              # null-root assertion
    (sym("AssertRetailDisplayGridViewDescriptorFailure"), "cd414531e4e949fdffff"),        # raw pool assertion
    (sym("PrimRawviewAnchorsAnchor14"), "e810d8e2f8"),                  # drain -> 0135E150
    # w2-01: materialized live-ins and original success/free continuations.
    (sym("PrimRawviewAnchorsAnchor15"), "4c89e74c89fe4889da"),
    (sym("PrimRawviewAnchorsAnchor16"), "488b4db884c00f8546fdffffbe200000004c89e7e8c56b04ff"),
)
SYMBOLS = {
    "grid": b"skylinevice_prim_typedgrid_entry",
    "entry": b"skylinevice_prim_rawview_entry",
    "late": b"skylinevice_prim_rawview_late",
    "immediate": b"skylinevice_prim_rawview_immediate",
    "retire": b"skylinevice_prim_rawview_retire",
}
STATUS_EXPORT = b"skylinevice_prim_rawview_status"  # reader guards (Rust/IAT)
EXPORTS = (SYMBOLS["entry"], SYMBOLS["late"], SYMBOLS["immediate"], SYMBOLS["retire"], STATUS_EXPORT)

SPILL = "488b{reg}2400020000"  # mov reg, [rsp+0x200] (_SAVE spill pointer)


def entry_thunk(base, site, resume, destroy, iats, *, grid=True):
    """`site` = PE RVA of the patched entry, `resume` = site + 8 (stock body)."""
    t = _Thunk(base, site, PROLOGUE, iats)
    if grid:
        t.emit(SPILL.format(reg="94"))  # RDX = spill
        t.image()
        t.emit(b"\xbe" + RAW.to_bytes(4, "little"))
        t.call("grid")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "own")
        t.restore()
        t.emit("31c0c3")  # typed-grid owns: null guest view, native identity
        t.at("own")
    t.emit(SPILL.format(reg="b4"))  # RSI = spill
    t.image()
    t.call("entry")
    t.emit("83f804")
    t.rel("0f84", "late")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()  # original prologue, jmp site+8
    # Late: entry RSP is 8 mod 16. Keep the three args across the stock call.
    t.at("late")
    t.restore()
    t.emit("575652")  # push rdi, rsi, rdx  -> RSP 0 mod 16
    t.rel("e8", "stock_body")
    t.emit("5a5e5f")  # pop rdx, rsi, rdi
    t.emit("4885c0")
    t.rel("0f84", "done")  # stock null result stands
    t.emit(_SAVE)
    t.emit(SPILL.format(reg="b4"))
    t.image()
    t.call("late")
    t.emit("83f801")
    t.rel("0f84", "keep")
    t.emit("83f803")
    t.rel("0f85", "reject")
    t.emit(_RESTORE)
    t.emit("4889c74883ec08")  # rdi = view; align for the stock destroyer
    t.rel("e8", destroy)
    t.emit("4883c40831c0c3")
    t.at("keep")
    t.emit(_RESTORE)  # RAX = view
    t.at("done")
    t.emit("c3")
    t.at("stock_body")
    t.emit(PROLOGUE)
    t.rel("e9", resume)
    return t.finish()


def retire_thunk(base, site, iats):
    t = _Thunk(base, site, PROLOGUE, iats)
    t.emit("4889fe")  # RSI = view (RDI)
    t.image()
    t.call("retire")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.restore()
    t.replay()
    return t.finish()


def immediate_thunk(base, site, descriptor, iats, stock=IMMEDIATE_CALL):
    """Preserve the exact stock caller return for unclaimed descriptor calls."""
    t = _Thunk(base, site, stock, iats)
    t.emit("4889d14889f24889fe")  # RCX recipe, RDX root, RSI view
    t.image()
    t.call("immediate")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f84", "success")
    t.emit("83f803")
    t.rel("0f85", "reject")
    t.restore()
    t.emit("31c0c3")  # stock TEST AL takes 0135E05D free/null
    t.at("success")
    t.restore()
    t.emit("b801000000c3")
    t.at("stock")
    t.restore()
    t.rel("e9", descriptor)  # real callee returns to 0135DC7E
    return t.finish()


def install_prim_rawview(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                         read_bytes, *, typed_grid=True):
    """Install the checked detours; all byte checks precede any retarget."""
    def check(elf, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected raw-view bytes at ELF {elf:#010x}")

    for elf, original in WINDOWS + ANCHORS:
        check(elf, original)
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()
            if key != "grid" or typed_grid}
    code, patches = bytearray(), []
    address = scene_code_rva + len(scene_code)
    code.extend(entry_thunk(address, _pe(RAW), _pe(RAW) + 8, _pe(DESTROY), iats,
                            grid=typed_grid))
    patches.append((_pe(RAW), PROLOGUE, address, b"\xe9"))
    address = scene_code_rva + len(scene_code) + len(code)
    code.extend(retire_thunk(address, _pe(DESTROY), iats))
    patches.append((_pe(DESTROY), PROLOGUE, address, b"\xe9"))
    address = scene_code_rva + len(scene_code) + len(code)
    code.extend(retire_thunk(address, _pe(RELEASE), iats))
    patches.append((_pe(RELEASE), PROLOGUE, address, b"\xe9"))
    for elf, stock in ((IMMEDIATE, IMMEDIATE_CALL), MATERIALIZED):
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(immediate_thunk(address, _pe(elf), _pe(DESCRIPTOR), iats, stock))
        patches.append((_pe(elf), stock, address, b"\xe8"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
