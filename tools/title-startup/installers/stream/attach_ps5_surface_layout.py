"""Optional scalar detour only. Keep the retail builder and all validation."""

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

EXPORTS = (b"skylinevice_surface_select_mode",)
ENTRY = (sym("SurfaceLayoutEntryAnchor2"), "b909000000410fb7570b")
CONTINUE = sym("SurfaceLayoutContinue")
ANCHORS = (
    (sym("BuildRetailTextureFormatAndTileDescription"), "554889e5415741564154534881ec9003"),
    (sym("SurfaceLayoutAnchorsAnchor4"), "0fbae20c720d410fb64f0881f9ff0000007450"),
    (CONTINUE, "488dbd50fcffff4889de894b30c5f9efc0c5fe7f4714c5fe7f07e8c3c3d00885c07513488dbd88fcffff488db550fcffffe8cc551201498b0424"),
    (sym("SurfaceLayoutAnchorsAnchor5"), "85c07449b91800000041f6c64075a14489f1be0b01000083e120c4e248f7d2c1e90509cab91b0000007585b90500000083f8030f8477ffffff31c04584f60f99c08d0c8501000000e963ffffff31c9e95cffffff"),
)


def install_surface_layout(scene_code, scene_code_rva, export_iat_rva,
                           app_retarget, read_instructions):
    for elf, stock in (ENTRY, *ANCHORS):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected surface description at ELF {elf:#010x}")
    elf, stock = ENTRY
    target = scene_code_rva + len(scene_code)
    t = _Thunk(target, _pe(elf), stock, {"select": export_iat_rva(EXPORTS[0])})
    t.emit("4c89ff410fb6f6")  # RDI=record (R15), ESI=zero-extended R14B
    t.call("select")
    t.emit("4c8b9c240002000049894338")  # restored RCX is continuation's mode
    t.restore()
    t.resume(CONTINUE)
    app_retarget(_pe(elf), stock, target, b"\xe9")
    scene_code.extend(t.finish())
