"""Dedicated row 180 constant fallback. Install producer, all guards and teardown together."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall

_BASE = 0x10000
_OWNER = sym("Row180SemanticFallbackOwner")
_FACTORY = (sym("Row180SemanticFallbackFactoryAnchor2"), "e887ad2800")
_RETIRE = (sym("Row180SemanticFallbackRetireAnchor3"), "e897dde2fc")
# All exact direct loads of the shell other than retirement. Guard before
# +0x5540 cache comparison/publication (including the second context in each pair).
_INGRESS = (
    (sym("Row180SemanticFallbackIngressAnchor4"), "488b0de942620e"),
    (sym("Row180SemanticFallbackIngressAnchor5"), "488b0d1942620e"),
    (sym("Row180SemanticFallbackIngressAnchor6"), "488b0d4161340e"),
    (sym("Row180SemanticFallbackIngressAnchor7"), "488b0d5c60340e"),
    (sym("Row180SemanticFallbackIngressAnchor8"), "488b0dccc9280e"),
    (sym("Row180SemanticFallbackIngressAnchor9"), "488b0dfdc8280e"),
    (sym("Row180SemanticFallbackIngressAnchor10"), "488b0ddb15070c"),
    (sym("Row180SemanticFallbackIngressAnchor11"), "488b0d3515070c"),
)
_ANCHORS = (
    (sym("Row180SemanticFallbackAnchorsAnchor12"), "488905781ace0b"),  # original CPU shell publication
    (sym("Row180SemanticFallbackAnchorsAnchor13"), "498b06"),          # original cookie epilogue, AL is dead
    (sym("Row180SemanticFallbackAnchorsAnchor14"), "4c8b35647819084d85f674154c89f7"),
    (sym("Row180SemanticFallbackAnchorsAnchor15"), "be400000004c89f7e89a64ecf9"),  # original CPU free
    (sym("Row180SemanticFallbackAnchorsAnchor16"), "48c7053878190800000000"),      # original owner clear
)
_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_semantic_fallback",
    "owner": b"skylinevice_row180_semantic_fallback_owner",
    "retire": b"skylinevice_retire_row180_semantic_fallback",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row180_semantic_fallback(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_bytes):
    """Append byte-checked thunks; leave the shared factory and semantic IDs alone."""
    for elf, original in (_FACTORY, _RETIRE, *_INGRESS, *_ANCHORS):
        expected = bytes.fromhex(original)
        if read_bytes(elf + _BASE, len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 semantic fallback instructions at ELF {elf:#x}")

    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    base = scene_code_rva + len(scene_code)
    fragment = bytearray()
    patch = []

    def install(entry, build):
        elf, original = entry
        t = _Thunk(base + len(fragment), elf + _BASE, original, iats)
        build(t)
        fragment.extend(t.finish())
        patch.append((t.site, original, t.base, b"\xe9"))

    def stock_call(t):
        call = _StockCall(t.base + len(t.code))
        call.stock_call(t.site - _BASE, t.original)
        t.emit(call.code)

    def produce(t):
        # Original: shell/count/stride/mode/descriptor/flags in RDI..R9,
        # tail byte at pre-call RSP. _SAVE's spill pointer is RSP - 0xd0.
        t.emit("450fb693d0000000")  # tail -> R10D
        t.emit("4883ec104c890c244c89542408")  # flags & tail in separate outgoing stack
        t.emit("4d89c14189c889d189f24889fe")  # insert image before the six live-ins
        t.image()
        t.call("prepare")
        t.emit("4883c41083f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "stock")
        t.restore()
        t.emit("b801000000")
        t.resume()
        t.at("stock")
        t.restore()
        stock_call(t)

    def guard(t):
        # Snapshot the original load once. Compare to the exact native owner
        # shell; do not trap a stock object or a null title cell.
        t.rel("488b0d", _OWNER + _BASE)
        t.emit("4885c9")
        t.rel("0f84", "stock")
        t.rel("488b05", iats["owner"])
        t.emit("483b08")
        t.rel("0f84", "reject")
        t.at("stock")
        t.emit("4c8b9c240002000049894b38")  # replay original RCX result, preserve flags
        t.restore()
        t.resume()

    def retire(t):
        t.emit("4889fe")
        t.image()
        t.call("retire")
        t.emit("83f801")
        t.rel("0f87", "reject")
        # The native bridge requires the original shell fields to remain cold;
        # therefore its original destructor takes the empty CPU path as well.
        t.restore()
        stock_call(t)

    install(_FACTORY, produce)
    for entry in _INGRESS:
        install(entry, guard)
    install(_RETIRE, retire)
    for args in patch:
        app_retarget(*args)
    scene_code.extend(fragment)
