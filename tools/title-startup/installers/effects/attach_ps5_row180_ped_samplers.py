"""Install the row 180 ped sampler producer and its receiver retirement edges."""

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


_SYMBOLS = {
    "prepare": b"skylinevice_prepare_startup_ped_samplers",
    "retire": b"skylinevice_retire_startup_ped_samplers",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row180_ped_samplers(
    scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes,
):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    # All four original key mutations, lock sites and slot stores.
    start = _pe(sym("Row180PedSamplersStartSite1"))
    window = (
        "48b8000000000000404149c7060001010141c7460801010000c5f9efc0c4c17a7f460c"
        "4989461c4c8d35cc82200a4c89f7e8f468e7fb4c8d7d804c89ffe878287cff4c89f7"
        "4189c4e88d68e7fb4c89f7b304458965386641c7470a150041885f01e8c468e7fb"
        "4c89ffe84c287cff4c89f74189c4e86168e7fb4c89f74589653c6641c747010104"
        "e89e68e7fb4c89ffe826287cff4c89f74189c4e83b68e7fb4c89f74589654041885f01"
        "e87b68e7fb4c89ffe803287cff4c89f74189c7e81868e7fb45897d44"
    )
    expected = bytes.fromhex(window)
    if read_bytes(start, len(expected)) != expected:
        raise ValueError(f"Unexpected ped sampler key sequence at PE {start:#x}")

    def install(site, stock, emit):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), stock, iats)
        emit(thunk)
        code = thunk.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    def replay_call(thunk, site, target):
        thunk.restore()
        thunk.emit("50")
        thunk.rel("488d05", _pe(site + 5))
        thunk.emit("48870424")
        thunk.rel("e9", _pe(target))

    def prepare(thunk):
        thunk.rel("488d05", _pe(sym("ReturnToRetailPedStartupParentAfterSamplerInitializer")))
        thunk.emit("48394508")
        thunk.rel("0f85", "stock")
        thunk.emit("488b4d00")
        thunk.rel("488d05", _pe(sym("Row180GeometryRow180GeometryAnchor2")))
        thunk.emit("48394108")
        thunk.rel("0f85", "stock")
        thunk.emit(_move("rsi", "r13"))
        thunk.emit("488d5580")  # RDX = original 36-byte key.
        thunk.image()
        thunk.call("prepare")
        thunk.emit("83f801")
        thunk.rel("0f82", "stock")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.resume(sym("Row180PedSamplersPrepareSite5"))
        thunk.at("stock")
        replay_call(thunk, sym("Row180PedSamplersRow180PedSamplersAnchor2"), sym("PedSamplerStockReplayCall"))

    def retire(thunk, site, target):
        thunk.emit(_move("rsi", "rbx"))  # Live 0x48-byte CPU owner.
        thunk.image()
        thunk.call("retire")
        thunk.emit("83f802")
        thunk.rel("0f83", "reject")
        replay_call(thunk, site, target)

    install(sym("Row180PedSamplersRow180PedSamplersAnchor2"), "e8f468e7fb", prepare)
    install(sym("Row180PedSamplersRow180PedSamplersAnchor3"), "e849162502", lambda thunk: retire(thunk, sym("Row180PedSamplersRow180PedSamplersAnchor3"), sym("Row180PedSamplersRow180PedSamplersSite10")))
    install(sym("Row180PedSamplersRow180PedSamplersAnchor4"), "e82bac8300", lambda thunk: retire(thunk, sym("Row180PedSamplersRow180PedSamplersAnchor4"), sym("Row180PedSamplersRow180PedSamplersSite12")))
