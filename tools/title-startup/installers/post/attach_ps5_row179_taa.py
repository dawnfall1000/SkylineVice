"""Retail row 179 TAA declarations, CPU configurations and resource factories."""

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


import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _move


_SYMBOLS = {
    "taa2": "prepare_startup_taa2",
    "taa2_native": "startup_taa2_native",
    "taa2_configs": "prepare_startup_taa2_configs",
    "taa2_retire": "retire_startup_taa2",
    "nested": "prepare_startup_nested_taa2",
    "nested_native": "startup_nested_taa2_native",
    "utilities": "prepare_startup_taa_utilities",
    "utilities_native": "startup_taa_utilities_native",
    "resource": "prepare_startup_taa_resource",
    "resource_retire": "retire_startup_taa_resources",
    "transient_pair": "publish_taa_transient_pair",
    "transient_root_retire": "retire_taa_transient_root",
    "transient_use_guard": "guard_taa_transient_use",
}
_SYMBOLS = {key: ("skylinevice_" + suffix).encode() for key, suffix in _SYMBOLS.items()}
EXPORTS = tuple(_SYMBOLS.values())


def install_row179_taa(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(elf, original, emit):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(elf), original, iats)
        emit(thunk)
        code = thunk.finish()
        app_retarget(_pe(elf), original, base, b"\xe9")
        scene_code.extend(code)

    def publish(elf, original, symbol, rejoin, *, setup="", native=None, call=False):
        def emit(t):
            t.emit(setup)
            t.image()
            t.call(symbol)
            t.emit("83f801")
            t.rel("0f87", "reject")
            t.rel("0f82", "stock")
            t.restore()
            if native:
                native(t)
            t.resume(rejoin)
            t.at("stock")
            t.restore()
            t.replay(1, 5) if call else t.replay()
        install(elf, original, emit)

    publish(0x062E814C, "e86f0e66fd", "taa2", 0x062E8158,
            setup="4889fa4c89f6", call=True)
    publish(0x062E8184, "b1ff0fb790f80c0000", "taa2_native", 0x062E92C4,
            setup="4c89f6")
    publish(0x062E9321, "498b86d8010000", "taa2_configs", 0x062E938F,
            setup="4c89f6")

    def nested_state(t):
        t.rel("0fb735", _pe(0x0B3D3128))
        t.rel("0fb70d", _pe(0x0B3D312C))
        t.emit("488d55b2")

    def utilities_scope_pop(t):
        t.rel("e8", _pe(0x01C9CC60))
        t.emit("ff88000c0000")

    publish(0x029A0370, "e84b8cfa00", "nested", 0x029A04D9, native=nested_state, call=True)
    publish(0x029A20ED, "e8ce6efa00", "utilities", 0x029A22AB,
            native=utilities_scope_pop, call=True)

    def resource(elf, original, kind, rejoin=None):
        def emit(t):
            t.emit("488b7508ba")  # RSI = original caller, EDX = ELF cut.
            t.emit(struct.pack("<I", elf))
            t.emit("488b8c2400020000")  # RCX = _SAVE argument spill.
            t.image()
            t.call("resource")
            t.emit("85c0")
            t.rel("0f84", "stock")
            t.emit("83f801")
            if kind == "uniform":
                t.rel("0f84", "uniform_result")
                t.emit("83f803")
                t.rel("0f85", "reject")
                t.emit("31c0")
                t.at("uniform_result")
                t.keep_result(low_byte=True)
            else:
                t.rel("0f85", "reject")
            t.restore()
            if kind == "pair":
                t.emit("b800000000")
            if rejoin is not None:
                t.emit("488d642420")  # Skip the original outgoing stack cleanup.
            t.resume(rejoin)
            t.at("stock")
            t.restore()
            t.replay(1, 5)
        install(elf, original, emit)

    resource(0x062E92DE, "e8ad050000", "history")
    resource(0x062E93F7, "e8745f93fc", "uniform")
    resource(0x029A22F8, "e873d02700", "uniform")
    for elf, original in (
        (0x029A0526, "e865a1ec00"), (0x029A0587, "e804a1ec00"),
        (0x029A2374, "e81783ec00"), (0x029A23FB, "e8404122ff"),
        (0x029A24B8, "e8834022ff"), (0x029A250F, "e82c4022ff"),
        (0x029A256A, "e8d13f22ff"), (0x029A25EE, "e84d3f22ff"),
        (0x029A2642, "e8f93e22ff"),
    ):
        resource(elf, original, "pair")
    resource(0x029A0674, "e817a0ec00", "pair", 0x029A0693)
    resource(0x029A06CD, "e8be9fec00", "pair", 0x029A06EC)

    def retire(elf, original, symbol, relocation=None):
        def emit(t):
            if symbol == "resource_retire":
                t.emit("4889fabe")  # Original receiver in RDX, ELF cut in ESI.
                t.emit(struct.pack("<I", elf))
            else:
                t.emit("4889fe")
            t.image()
            t.call(symbol)
            t.emit("83f801")
            t.rel("0f87", "reject")
            t.restore()
            t.replay(*(relocation or ()))
        install(elf, original, emit)

    retire(0x062E7FF0, "554889e55350", "taa2_retire")
    retire(0x062ED500, "488d05d9ef0504", "taa2_retire", (3, 7))
    retire(0x062E9F2A, "4c8b77604889fb", "resource_retire")
    retire(0x062C5D56, "488b1d0bd41005", "resource_retire", (3, 7))
    retire(0x062B51F7, "488d3dcac51105", "resource_retire", (3, 7))

    def transient_pair(t):
        # RBX is the base owner. Forward the real caller, registration and description.
        t.emit("4889de488b5508488b4da84c8d45b2")
        t.image()
        t.call("transient_pair")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(3, 7)

    install(0x0386B6AF, "488b05f2e8b706", transient_pair)

    def transient_slot(elf, original, symbol, slot, receiver, replay=None):
        def emit(t):
            t.emit(_move("rsi", receiver))
            t.emit(b"\xba" + struct.pack("<I", slot))
            if symbol == "transient_use_guard":
                t.emit(b"\xb9" + struct.pack("<I", elf))  # ECX: original reader, not the shared slot.
            t.image()
            t.call(symbol)
            t.emit("83f801")
            t.rel("0f87", "reject")
            t.restore()
            if replay is None:
                t.replay()
            else:
                replay(t)
        install(elf, original, emit)

    # Stock frees +60 and +78 first, then roots +58 and +70 in that order.
    transient_slot(0x062E9FDD, "488b7b584885ff", "transient_root_retire", 0x58, "rbx")
    transient_slot(0x062E9FF3, "488b7b704885ff", "transient_root_retire", 0x70, "rbx")

    transient_slot(0x062EBB6D, "498b4e6048898540feffff", "transient_use_guard", 0x60, "r14")
    transient_slot(0x062EC6DE, "48833ddad50f0400", "transient_use_guard", 0x78, "r14",
                   lambda t: t.replay(3, 8))

    def transient_fallback(t):
        t.emit("498b4658")
        t.resume(0x062EC6C7)

    transient_slot(0x062ECBB8, "498b4658e906fbffff", "transient_use_guard", 0x58, "r14",
                   transient_fallback)
    transient_slot(0x062ECB84, "c4c17c104658", "transient_use_guard", 0x58, "r14")

    def guard(elf, original, symbol, receiver=None, relocation=None):
        def emit(t):
            if symbol == "utilities_native":
                t.test_mask(symbol)
            else:
                if receiver:
                    t.emit(_move("rsi", receiver))
                t.image()
                t.call(symbol)
                t.emit("85c0")
            t.rel("0f85", "reject")
            t.restore()
            t.replay(*(relocation or ()))
        install(elf, original, emit)

    for elf, original, receiver in (
        (0x062EA618, "488b84c8a8020000", "r15"),
        (0x062EA78B, "498b87d8010000", "r15"),
        (0x062EB8C2, "4d8b9ed8010000", "r14"),
        (0x062EC4AB, "4d8b96d8010000", "r14"),
        (0x062EC8B0, "4d8b96d8010000", "r14"),
    ):
        guard(elf, original, "taa2_native", receiver)
    guard(0x062BB38F, "4c8b05a27d1105", "nested_native", relocation=(3, 7))
    guard(0x062E7690, "488b3da1ba0e05", "nested_native", relocation=(3, 7))
    for elf, original in (
        (0x0383902B, "4c8b15de87b907"), (0x03839684, "4c8b158581b907"),
        (0x0383A13E, "488b05cb76b907"), (0x0383A1D3, "488b053676b907"),
        (0x0383A280, "488b058975b907"), (0x0383A5F7, "488b051272b907"),
        (0x0383A8E1, "488b05286fb907"),
    ):
        guard(elf, original, "utilities_native", relocation=(3, 7))
