"""Use mounted ped/weapon annotations in the row 180 CPU map constructor."""

from attach_ps5_row188_189 import _Thunk, _pe
from attach_ps5_txd_views import _move


EXPORTS = (b"skylinevice_startup_ped_effect_metadata",)


def install_row180_ped_metadata(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    site = 0x0418A035
    address = scene_code_rva + len(scene_code)
    stock = "e886ef7bff"
    thunk = _Thunk(address, _pe(site), stock, {"metadata": export_iat_rva(EXPORTS[0])})

    # This constructor return and the row 180 parent's return must both match.
    thunk.rel("488d05", _pe(0x04189F66))
    thunk.emit("48394508")
    thunk.rel("0f85", "stock")
    thunk.emit("488b4d00")
    thunk.rel("488d05", _pe(0x064D3CB5))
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
    thunk.resume(0x0418A0BA)

    thunk.at("stock")
    thunk.restore()
    # Replay the original call with the original title return address.
    thunk.emit("50")
    thunk.rel("488d05", _pe(site + 5))
    thunk.emit("48870424")
    thunk.rel("e9", _pe(0x03948FC0))

    code = thunk.finish()
    app_retarget(_pe(site), stock, address, b"\xe9")
    scene_code.extend(code)
