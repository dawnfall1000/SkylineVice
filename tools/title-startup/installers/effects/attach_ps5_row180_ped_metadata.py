"""Use mounted ped/weapon annotations in the row 180 CPU map constructor."""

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
from installers.prim.attach_ps5_txd_views import _move


EXPORTS = (b"skylinevice_startup_ped_effect_metadata",)


def install_row180_ped_metadata(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    site = sym("Row180PedMetadataSite")
    address = scene_code_rva + len(scene_code)
    stock = "e886ef7bff"
    thunk = _Thunk(address, _pe(site), stock, {"metadata": export_iat_rva(EXPORTS[0])})

    # This constructor return and the row 180 parent's return must both match.
    thunk.rel("488d05", _pe(sym("ReturnToRetailPedStartupParentAfterSamplerInitializer")))
    thunk.emit("48394508")
    thunk.rel("0f85", "stock")
    thunk.emit("488b4d00")
    thunk.rel("488d05", _pe(sym("Row180GeometryRow180GeometryAnchor2")))
    thunk.emit("48394108")
    thunk.rel("0f85", "stock")

    thunk.emit(_move("rsi", "rdi"))  # Static name selected by r13.
    thunk.emit(_move("rdx", "r13"))  # Qword offset in the title table.
    thunk.emit("4489f9")  # ECX = incoming R15D on the nonnull TLS arm.
    thunk.emit(_move("r8", "rbx"))  # FS[-0x40] value read by original code.
    thunk.image()
    thunk.call("metadata")
    thunk.emit("4889c148c1e92083f901")
    thunk.rel("0f82", "stock")
    thunk.rel("0f85", "reject")
    thunk.emit("4189c7")  # R15D = exact metadata key.
    thunk.restore()
    thunk.emit("4c89b570ffffff4c8b9578ffffff")  # Original name spill and map receiver.
    thunk.resume(sym("Row180PedMetadataRow180PedMetadataSite2"))

    thunk.at("stock")
    thunk.restore()
    # Replay the original call with the original title return address.
    thunk.emit("50")
    thunk.rel("488d05", _pe(site + 5))
    thunk.emit("48870424")
    thunk.rel("e9", _pe(sym("RequireRetailRegisteredShaderEffect")))

    code = thunk.finish()
    app_retarget(_pe(site), stock, address, b"\xe9")
    scene_code.extend(code)
