"""Reader fences of the SIL=0 BF03728 average-luminance resource bank (cut rework phase 2).

The producer 029936B0 runs stock: its 01BC6540 / 025D58D0 / 0135DB40 / 014C9990 calls reach
the shared primitive owners, and stock stores the engine records in the bank. What remains
are the reader loads whose stock continuation reaches the thread render context
(fs:[0]-0x28) or an AGC import (recipe class 4, phase-3 debt). Each refuses only while a
bank cell holds a record with a native half (shared registries); otherwise stock runs.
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

_SYMBOLS = {
    "guard": b"skylinevice_guard_luminance_resource_reader",
}
EXPORTS = tuple(_SYMBOLS.values())

# Exact load sites. Keep their stock scheduler, branch and producer selection.
# 012DE435 (former Anchor21) is not fenced: no render-context or AGC reach found.
_DIRECT_CONSUMERS = (
    (sym("Row179LuminanceResourcesDirectConsumersAnchor1"), "488b1d9bd5e00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor2"), "488b0569d5e00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor3"), "4c8b2511d5e00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor4"), "488b0d9bc2e00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor5"), "488b05a9c2e00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor6"), "488b0556c2e00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor7"), "488b0d55c1e00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor8"), "488b0d0cc1e00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor9"), "488b1571bce00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor10"), "488b151dbce00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor11"), "488b0536bbe00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor12"), "488b0db7bae00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor13"), "488b0dd4b6e00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor14"), "488b0d8bb6e00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor15"), "488b0544b6e00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor16"), "488b15dcb5e00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor17"), "488b0539b3e00b"), (sym("Row179LuminanceResourcesDirectConsumersAnchor18"), "488b05a6b5e00b"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor19"), "488b0d125ac20a"), (sym("Row179LuminanceResourcesDirectConsumersAnchor20"), "4c8b258b56c20a"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor22"), "488b3def90cd08"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor23"), "488b056dbf6b08"), (sym("Row179LuminanceResourcesDirectConsumersAnchor24"), "488b051dbf6b08"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor25"), "4c8b05e7bd6b08"), (sym("Row179LuminanceResourcesDirectConsumersAnchor26"), "488b150fb46b08"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor27"), "488b05d2b26b08"), (sym("Row179LuminanceResourcesDirectConsumersAnchor28"), "488b1d4aa66b08"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor29"), "488b0d85a06b08"), (sym("Row179LuminanceResourcesDirectConsumersAnchor30"), "488b1dc28d6b08"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor31"), "488b0da9cc6a08"), (sym("Row179LuminanceResourcesDirectConsumersAnchor32"), "488b0dd4ce6a08"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor33"), "488b0575ce6a08"), (sym("Row179LuminanceResourcesDirectConsumersAnchor34"), "488b15f7cd6a08"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor35"), "488b0581c96a08"), (sym("Row179LuminanceResourcesDirectConsumersAnchor36"), "488b0dd2cbc105"),
    (sym("Row179LuminanceResourcesDirectConsumersAnchor37"), "488b3dfa26a705"), (sym("Row179LuminanceResourcesDirectConsumersAnchor38"), "488b3dad22a705"),
)



def install_row179_luminance_resources(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def guard(elf, before, *, rip=True):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(elf), before, iats)
        thunk.emit(b"\xbe" + elf.to_bytes(4, "little"))  # ESI = ELF reader site.
        thunk.image()
        thunk.call("guard")
        thunk.emit("85c0")
        thunk.rel("0f85", "reject")
        thunk.restore()
        if rip:
            thunk.replay(3, 7)
        else:
            thunk.replay()
        app_retarget(_pe(elf), before, base, b"\xe9")
        scene_code.extend(thunk.finish())

    for elf, original in _DIRECT_CONSUMERS:
        guard(elf, original)
    # This alternative stock binder resolves an indexed +38/+40 root when RDI is null.
    guard(sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor44"), "488d0dcf535e0b")
