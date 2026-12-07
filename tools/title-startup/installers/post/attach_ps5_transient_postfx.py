"""Stock-byte-checked hooks for the mixed postfx texture bank."""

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


from installers.symbols import pe_sym, sym
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PE_OFFSET = 0x10000
_MODE_RVA = pe_sym("RetailTransientRendererMode")
_PUBLISH = b"skylinevice_publish_postfx_transient_bank"
_RETIRE = b"skylinevice_retire_postfx_transient_bank"
_GUARD = b"skylinevice_guard_postfx_transient_use"
EXPORTS = (_PUBLISH, _RETIRE, _GUARD)

# The only verified B9 pass entry. The conditional body at 018E58FD is the
# next observation cut for ID 16, whose exact binding is still unverified.
ID16_OBSERVATION = (sym("TransientPostfxId16ObservationAnchor2"), "488db510f6ffff")


def install_transient_postfx(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Append native bank hooks without changing the original CPU factories."""
    iat = {name: export_iat_rva(name) for name in EXPORTS}

    def install(elf, original, build):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        stock = bytes.fromhex(original)
        build(thunk, stock)
        app_retarget(elf + _PE_OFFSET, original, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def call(thunk, symbol, arguments):
        thunk.code.extend(_SAVE)
        thunk.raw(arguments)
        thunk.rel("488d3d", 0)  # Actual relocated PE image base.
        thunk.rel("ff15", iat[symbol])
        thunk.raw("83f80174020f0b")
        thunk.code.extend(_RESTORE)

    def publish(elf, original, volumes):
        def build(thunk, stock):
            call(thunk, _PUBLISH, "4889de" + ("ba01000000" if volumes else "31d2"))
            if stock[0] == 0xE8:
                thunk.stock_call(elf, stock)
            else:
                thunk.code.extend(stock)
                thunk.rel("e9", elf + _PE_OFFSET + len(stock))
        install(elf, original, build)

    publish(sym("TransientPostfxTransientPostfxAnchor3"), "488dbb88970000", False)
    publish(sym("CallRetailRequiredPostFxLutEffectSetup"), "e86f202500", True)
    publish(sym("TransientPostfxTransientPostfxAnchor5"), "e83ae7adfd", False)

    def mode_zero_branch(thunk):
        # Preserve flags and the red zone at the original instruction.
        thunk.raw("488d6424809c")
        thunk.rel("803d", _MODE_RVA - 1)
        thunk.raw("00")
        branch = thunk.branch("0f84")
        thunk.raw("9d488da42480000000")
        return branch

    def mode_zero_rejoin(thunk, branch):
        skip = thunk.branch("e9")
        thunk.bind([branch])
        thunk.raw("9d488da42480000000")
        thunk.bind([skip])

    def recreate(thunk, stock):
        cold = mode_zero_branch(thunk)
        # The nonzero-mode recreate is still guarded. Report the exact cut
        # and receiver before the guard refuses; keep the cold stock call.
        call(thunk, _GUARD, "4889deba39244906")  # RSI = RBX, EDX = ELF site.
        thunk.raw("0f0b")
        thunk.bind([cold])
        thunk.raw("9d488da42480000000")
        thunk.stock_call(sym("ResizeRetailPostfxScratchBankCall"), stock)

    install(sym("ResizeRetailPostfxScratchBankCall"), "e8c2853dfd", recreate)

    def retire(thunk, stock):
        call(thunk, _RETIRE, "4c89e6")  # Receiver in R12.
        thunk.code.extend(stock)
        thunk.rel("e9", sym("TransientPostfxRetireSite12") + _PE_OFFSET)

    install(sym("TransientPostfxTransientPostfxAnchor7"), "498b9c24f0970000", retire)

    for elf, stock, arguments in (
        (sym("TransientPostfxTransientPostfxAnchor9"), "488b4308d0ea", "4889de"),  # Scratch after its effect/extent gates.
        (sym("TransientPostfxTransientPostfxAnchor10"), "4d89c689d3", "4c89fe"),  # Scratch selected by the LUT recipe.
        (sym("ReadRetailPostfxLutBakeTargetView"), "498b56080fb74212", "4c89f6"),  # Selected LUT bake view.
    ):
        def guard(thunk, before):
            cold = mode_zero_branch(thunk)
            call(thunk, _GUARD, arguments + "ba" + elf.to_bytes(4, "little").hex())
            mode_zero_rejoin(thunk, cold)
            thunk.code.extend(before)
            thunk.rel("e9", elf + _PE_OFFSET + len(before))
        install(elf, stock, guard)
