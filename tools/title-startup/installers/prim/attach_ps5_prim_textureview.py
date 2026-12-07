"""Byte-checked retail same-backing texture view entry; no caller rewrites."""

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

EXPORTS = (b"skylinevice_prim_textureview", b"skylinevice_prim_textureview_late",
           b"skylinevice_prim_textureview_late_status")
SPILL_RSI = "488bb42400020000"  # mov rsi, [rsp+0x200] (_SAVE spill pointer)
ENTRY = (sym("ConstructTextureViewOfExistingBacking"), "554889e54157")  # whole instructions through push r15
CUTS = (ENTRY,)
GUARD_SLOT = sym("PrimTextureviewGuardSlot")
NULL_RESULT = sym("PrimTextureviewNullResult")
DEFERRED_DESTROY = sym("PrimRawviewDestroy")
ENTRY_RESUME = sym("TextureViewBodyAfterPrologue")  # stock body after the displaced `554889e54157`
ANCHORS = (
    (sym("TextureViewBodyAfterPrologue"), "415641554154534883ec38"),  # remaining frame setup
    (sym("PrimTextureviewAnchorsAnchor7"), "488b350d088208"),  # stock stack-canary slot
    (sym("PrimTextureviewAnchorsAnchor8"), "488b06488945d04885ff0f84fa030000"),
    (sym("PrimTextureviewAnchorsAnchor9"), "cd41"),  # null backing: reached only by stock replay
    (NULL_RESULT, "4531e4e949feffff"),  # freed-record NULL path
    (sym("PrimTextureviewAnchorsAnchor10"), "488b03483b45d00f857a0100004c89e04883c4385b415c415d415e415f5dc3"),
    (sym("ConstructDefaultAliasOfViewBacking"), "554889e5534883ec28"),  # sibling is a CPU request adapter
    (sym("PrimTextureviewAnchorsAnchor12"), "488b7f08488d75d0e81e000000"),  # it enters the same hook
    (sym("PrimaryCompanionViewRequestSeed"), "02000000000000000f00000000000000"),  # sibling request seed
    (sym("MenuWitnessR63WindF10Enqueue"), "488b0ddb85800c"),  # native queue replaces only this texture branch
    (sym("companion_view_call_descriptor_builder"), "e806110000"),  # immediate AGC descriptor build
    (sym("PrimTextureviewAnchorsAnchor16"), "4c8b35c217ea05"),  # row 252 deferred-list drain
    # w2-01: shared descriptor retire + deferred-list destroy (rawview installs later).
    (DEFERRED_DESTROY, "554889e541574156"),
)


def install_prim_textureview(scene_code, scene_code_rva, export_iat_rva,
                             app_retarget, read_instructions):
    """Stock for unmatched provenance, original NULL epilogue for failed creation."""
    for elf, stock in CUTS + ANCHORS:
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected texture-view bytes at ELF {elf:#010x}")
    elf, stock = ENTRY
    target = scene_code_rva + len(scene_code)
    t = _Thunk(target, _pe(elf), stock, {"entry": export_iat_rva(EXPORTS[0]), "late": export_iat_rva(EXPORTS[1])})
    # _SAVE: 0x80 red zone + 10 pushed qwords = 0xd0. Read untouched
    # guest return address, not the native bridge's synthetic return address.
    t.emit("4c8b9c24000200004d8b83d0000000")  # R8=[saved_sp+0xd0]
    t.emit("4889d14889f24889fe")  # RCX=old, RDX=request, RSI=backing
    t.image()
    t.call("entry")
    t.emit("4885c0")
    t.rel("0f84", "stock")
    t.emit("4883f801")
    t.rel("0f84", "null")
    t.emit("4883f802")
    t.rel("0f84", "reject")
    t.emit("4883f803")
    t.rel("0f84", "late")
    t.keep_result()
    t.restore()
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    # LATE (transient root natively placed by row 252): entry RSP is 8 mod 16.
    # Run the stock constructor as a subroutine (guest record and 0E3D1F10 queue
    # stay stock), then publish the native view beside the returned record.
    t.at("late")
    t.restore()
    t.emit("575652")  # push rdi, rsi, rdx -> RSP 0 mod 16
    t.rel("e8", "stock_body")
    t.emit("5a5e5f")  # pop rdx, rsi, rdi
    t.emit("4885c0")
    t.rel("0f84", "done")  # stock NULL result stands
    t.emit(_SAVE)
    t.emit(SPILL_RSI)
    t.image()
    t.call("late")
    t.emit("83f801")
    t.rel("0f84", "keep")
    t.emit("83f803")
    t.rel("0f85", "reject")
    # w2-01: native volume view allocation failed after stock queued this
    # record. Use the same destroyer as C06 teardown; return original null.
    t.emit(_RESTORE)
    t.emit("4889c74883ec08")  # RDI = record, align for the guest call
    t.rel("e8", _pe(DEFERRED_DESTROY))
    t.emit("4883c40831c0c3")
    t.at("keep")
    t.emit(_RESTORE)  # RAX = stock view record
    t.at("done")
    t.emit("c3")
    t.at("stock_body")
    t.emit(stock)
    t.rel("e9", _pe(ENTRY_RESUME))
    t.at("null")
    t.restore()
    # Establish the original frame and canary expected by 01BC9E69/CBA.
    # The native owner already unwound its allocations; no title allocation
    # exists for 01BC9E64 to free. Never enter the legacy descriptor pool.
    t.emit(stock + "415641554154534883ec38")
    t.rel("488b1d", _pe(GUARD_SLOT))
    t.emit("488b03488945d0")
    t.resume(NULL_RESULT)
    code = t.finish()
    app_retarget(_pe(elf), stock, target, b"\xe9")
    scene_code.extend(code)
