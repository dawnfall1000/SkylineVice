"""Checked row 180 rotation and binning FXDB declarations and consumers."""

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

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_binning",
    "native": b"skylinevice_row180_binning_native",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row180_binning(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(site, stock, emit):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), stock, iats)
        emit(thunk)
        code = thunk.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    def prepare(site, stock, rejoin, *, binning=False):
        # Stock resumes at a store of AX (the last skipped 029AADE0 lookup) into the final
        # semantic-id cell the native owner just published (PE RVA of root + 0xa + 2*(n-1));
        # hand that same word back in AX instead of the caller's stale RAX (r50-r3 audit).
        last_cell = sym("Row180BinningLastCellGlobal10") if binning else sym("Row180BinningLastCellGlobal11")

        def emit(thunk):
            thunk.emit(b"\xbe" + struct.pack("<I", site))  # ESI = ELF call site
            thunk.emit("0fb6d3")  # EDX = incoming BL
            thunk.image()
            thunk.call("prepare")
            thunk.emit("83f801")
            thunk.rel("0f82", "stock")
            thunk.rel("0f84", "native")
            if binning:
                thunk.emit("83f803")
                thunk.rel("0f85", "reject")
                thunk.restore()
                thunk.rel("0fb705", last_cell)  # movzx eax, word [last semantic cell]
                thunk.resume(rejoin)  # A missed technique leaves EBX untouched.
            else:
                thunk.rel("e9", "reject")
            thunk.at("native")
            thunk.restore()
            if binning:
                thunk.rel("0fb61d", _pe(sym("Row180BinningEmitGlobal13")))  # movzx EBX, selector
            else:
                thunk.emit("b3ff")  # 064D3F4F leaves BL at 0xff.
            thunk.rel("0fb705", last_cell)  # movzx eax, word [last semantic cell]
            thunk.resume(rejoin)
            thunk.at("stock")
            thunk.restore()
            # Keep the original required lookup's title return address.
            thunk.emit("50")
            thunk.rel("488d05", _pe(site + 5))
            thunk.emit("48870424")
            thunk.rel("e9", _pe(sym("RequireRetailRegisteredShaderEffect")))

        install(site, stock, emit)

    prepare(sym("RequireRetailRow180BinningSupportEffect"), "e8785047fd", sym("row180_rotation_fixup_binding_store_resume"))
    prepare(sym("RequireRetailRow180GeometryBinningEffect"), "e8f54f47fd", sym("row180_shader_binning_utils_binding_store_resume"), binning=True)

    def guard(site, stock, mask):
        def emit(thunk):
            thunk.test_mask("native", mask)
            thunk.rel("0f85", "reject")
            thunk.restore()
            thunk.replay(3, 7)

        install(site, stock, emit)

    # Each selected load immediately commits to the legacy pass table.
    guard(sym("Row180BinningRow180BinningAnchor5"), "488b05eb239c05", 1)
    guard(sym("Row180BinningRow180BinningAnchor6"), "488b0500aebb0b", 2)
    guard(sym("Row180BinningRow180BinningAnchor7"), "488b050f0da805", 2)
    guard(sym("Row180BinningRow180BinningAnchor8"), "488b05f53f9a05", 2)
    guard(sym("Row180BinningRow180BinningAnchor9"), "488b05e43c9a05", 2)
