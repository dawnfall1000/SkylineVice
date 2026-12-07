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


from installers.symbols import sym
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

    publish(sym("lookup_selected_taa2_shader_set"), "e86f0e66fd", "taa2", sym("Row179TaaRow179TaaSite2"),
            setup="4889fa4c89f6", call=True)
    publish(sym("SelectRetailTaa2ReceiverTechnique"), "b1ff0fb790f80c0000", "taa2_native", sym("Row179TaaRow179TaaSite4"),
            setup="4c89f6")
    publish(sym("PrepareRetailTaa2ReceiverConfigurations"), "498b86d8010000", "taa2_configs", sym("Row179TaaRow179TaaSite6"),
            setup="4c89f6")

    def nested_state(t):
        t.rel("0fb735", _pe(sym("RetailNestedTaa2Width")))
        t.rel("0fb70d", _pe(sym("RetailNestedTaa2Height")))
        t.emit("488d55b2")

    def utilities_scope_pop(t):
        t.rel("e8", _pe(sym("ArenaAttachSite1238")))
        t.emit("ff88000c0000")

    publish(sym("RequireRetailNestedTaa2Effect"), "e84b8cfa00", "nested", sym("Row179TaaRow179TaaSite8"), native=nested_state, call=True)
    publish(sym("RequireRetailTaaUtilitiesEffect"), "e8ce6efa00", "utilities", sym("Row179TaaRow179TaaSite10"),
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

    resource(sym("CreateRetailTaa2HistoryTargets"), "e8ad050000", "history")
    resource(sym("AllocateRetailTaa2ReceiverUniform"), "e8745f93fc", "uniform")
    resource(sym("CreateRetailTaaUtilitiesUniform"), "e873d02700", "uniform")
    for elf, original in (
        (sym("CreateRetailFirstNestedTaa2Target"), "e865a1ec00"), (sym("CreateRetailSecondNestedTaa2Target"), "e804a1ec00"),
        (sym("Row179TaaRow179TaaAnchor34"), "e81783ec00"), (sym("Row179TaaRow179TaaAnchor35"), "e8404122ff"),
        (sym("Row179TaaRow179TaaAnchor36"), "e8834022ff"), (sym("Row179TaaRow179TaaAnchor37"), "e82c4022ff"),
        (sym("Row179TaaRow179TaaAnchor38"), "e8d13f22ff"), (sym("Row179TaaRow179TaaAnchor39"), "e84d3f22ff"),
        (sym("Row179TaaRow179TaaAnchor40"), "e8f93e22ff"),
    ):
        resource(elf, original, "pair")
    resource(sym("CreateRetailFirstOptionalNestedTaa2TargetPair"), "e817a0ec00", "pair", sym("Row179TaaRow179TaaSite15"))
    resource(sym("CreateRetailSecondOptionalNestedTaa2TargetPair"), "e8be9fec00", "pair", sym("Row179TaaRow179TaaSite17"))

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

    retire(sym("RetireRetailTaa2ReceiverEffect"), "554889e55350", "taa2_retire")
    retire(sym("Row179TaaRow179TaaAnchor19"), "488d05d9ef0504", "taa2_retire", (3, 7))
    retire(sym("RetireRetailTaa2ReceiverResources"), "4c8b77604889fb", "resource_retire")
    retire(sym("Row179TaaRow179TaaAnchor21"), "488b1d0bd41005", "resource_retire", (3, 7))
    retire(sym("Row179TaaRow179TaaAnchor22"), "488d3dcac51105", "resource_retire", (3, 7))

    def transient_pair(t):
        # RBX is the base owner. Forward the real caller, registration and description.
        t.emit("4889de488b5508488b4da84c8d45b2")
        t.image()
        t.call("transient_pair")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(3, 7)

    install(sym("reference___stack_chk_guard_386b6af"), "488b05f2e8b706", transient_pair)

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
    transient_slot(sym("RetireRetailTaa2FirstTransientBaseRoot"), "488b7b584885ff", "transient_root_retire", 0x58, "rbx")
    transient_slot(sym("RetireRetailTaa2SecondTransientBaseRoot"), "488b7b704885ff", "transient_root_retire", 0x70, "rbx")

    transient_slot(sym("Row179TaaRow179TaaAnchor26"), "498b4e6048898540feffff", "transient_use_guard", 0x60, "r14")
    transient_slot(sym("Row179TaaRow179TaaAnchor27"), "48833ddad50f0400", "transient_use_guard", 0x78, "r14",
                   lambda t: t.replay(3, 8))

    def transient_fallback(t):
        t.emit("498b4658")
        t.resume(sym("Row179TaaTransientFallbackSite41"))

    transient_slot(sym("LoadRetailTaa2BaseRootFallback"), "498b4658e906fbffff", "transient_use_guard", 0x58, "r14",
                   transient_fallback)
    transient_slot(sym("ReadRetailTaa2TransientBaseBeforeEscapedCopy"), "c4c17c104658", "transient_use_guard", 0x58, "r14")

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
        (sym("ReadRetailTaa2HistoryForRecording"), "488b84c8a8020000", "r15"),
        (sym("Row179TaaRow179TaaAnchor43"), "498b87d8010000", "r15"),
        (sym("load_selected_taa2_frame_shader_set"), "4d8b9ed8010000", "r14"),
        (sym("Row179TaaRow179TaaAnchor45"), "4d8b96d8010000", "r14"),
        (sym("Row179TaaRow179TaaAnchor46"), "4d8b96d8010000", "r14"),
    ):
        guard(elf, original, "taa2_native", receiver)
    guard(sym("Row179TaaRow179TaaAnchor30"), "4c8b05a27d1105", "nested_native", relocation=(3, 7))
    guard(sym("Row179TaaRow179TaaAnchor31"), "488b3da1ba0e05", "nested_native", relocation=(3, 7))
    for elf, original in (
        (sym("GuardRetailTaaUtilitiesRecording"), "4c8b15de87b907"), (sym("Row179TaaRow179TaaAnchor48"), "4c8b158581b907"),
        (sym("Row179TaaRow179TaaAnchor49"), "488b05cb76b907"), (sym("Row179TaaRow179TaaAnchor50"), "488b053676b907"),
        (sym("Row179TaaRow179TaaAnchor51"), "488b058975b907"), (sym("Row179TaaRow179TaaAnchor52"), "488b051272b907"),
        (sym("Row179TaaRow179TaaAnchor53"), "488b05286fb907"),
    ):
        guard(elf, original, "utilities_native", relocation=(3, 7))
