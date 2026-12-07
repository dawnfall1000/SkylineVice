"""Checked cuts for the SIL=0 BF03728 average-luminance resource bank."""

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


from struct import pack

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "image": b"skylinevice_create_luminance_resource_image",
    "buffers": b"skylinevice_create_luminance_resource_buffers",
    "retire": b"skylinevice_retire_luminance_resources",
    "native": b"skylinevice_startup_luminance_resources_native",
}
EXPORTS = tuple(_SYMBOLS.values())

# Exact load sites. Keep their stock scheduler, branch and producer selection.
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
    (sym("Row179LuminanceResourcesDirectConsumersAnchor21"), "4c8b251453c20a"), (sym("Row179LuminanceResourcesDirectConsumersAnchor22"), "488b3def90cd08"),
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

    def install(elf, before, build):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(elf), before, iats)
        build(thunk)
        app_retarget(_pe(elf), before, base, b"\xe9")
        scene_code.extend(thunk.finish())

    def producer(elf, before, symbol, slot, rejoin, *, outgoing=0, clear_r15=False):
        def build(thunk):
            if symbol == "image":
                thunk.emit("4989c8")  # R8 = original RCX descriptor. R9 remains the stock source.
            thunk.emit("4889de0fb6951cfaffffb9")  # RSI = RBX, EDX = saved SIL, ECX = slot.
            thunk.emit(pack("<I", slot))
            thunk.image()
            thunk.call(symbol)
            thunk.emit("85c0")
            thunk.rel("0f84", "stock")
            thunk.emit("83f801")
            thunk.rel("0f84", "native")
            if symbol == "image":
                thunk.emit("83f803")
                thunk.rel("0f85", "reject")
                thunk.emit("cd41")  # Stock allocator diagnostic on null (01BC6ABA).
            else:
                thunk.rel("e9", "reject")
            thunk.at("native")
            thunk.restore()
            if outgoing:
                thunk.emit(bytes.fromhex("488d6424") + bytes((outgoing,)))
            if clear_r15:
                thunk.emit("41bf00000000")  # Original caller stores a null guest slot at 02993B3E.
            thunk.resume(rejoin)
            thunk.at("stock")
            thunk.restore()
            if before.startswith("e8"):
                thunk.replay(1, 5)
            else:
                thunk.replay()
        install(elf, before, build)

    for elf, before, slot, rejoin in (
        (sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor45"), "e8ec2d23ff", 0x28, sym("Row179LuminanceResourcesRow179LuminanceResourcesSite46")),
        (sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor47"), "e84b2d23ff", 0x08, sym("Row179LuminanceResourcesRow179LuminanceResourcesSite48")),
        (sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor49"), "e8f92c23ff", 0x10, sym("Row179LuminanceResourcesRow179LuminanceResourcesSite50")),
        (sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor51"), "e8322a23ff", 0x80, sym("Row179LuminanceResourcesRow179LuminanceResourcesSite52")),
        (sym("CreateRetailAlternateLuminancePmtSecondTarget"), "e83e2623ff", 0x350, sym("Row179LuminanceResourcesRow179LuminanceResourcesSite54")),
        (sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor55"), "e8df2523ff", 0x360, sym("Row179LuminanceResourcesRow179LuminanceResourcesSite56")),
    ):
        producer(elf, before, "image", slot, rejoin, outgoing=0x10, clear_r15=slot == 0x80)

    # Dispatched after the original global flag store. Region 1 starts at the
    # actual final buffer call and rejoins before the separate FXDB declaration.
    producer(sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor39"), "c78552faffff01000100", "buffers", 0, sym("Row179LuminanceResourcesRow179LuminanceResourcesSite40"))
    producer(sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor41"), "e83d1dc4ff", "buffers", 1, sym("Row179LuminanceResourcesRow179LuminanceResourcesSite42"), outgoing=0x20)

    def retire(thunk):
        thunk.image()
        thunk.call("retire")
        thunk.emit("83f801")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    # Original stock root cleanup, reached after the outer alias cleanup.
    install(sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor43"), "488b1d3bdc6908", retire)

    def guard(elf, before, *, rip=True):
        def build(thunk):
            thunk.test_mask("native", 1)
            thunk.rel("0f85", "reject")
            thunk.restore()
            if rip:
                thunk.replay(3, 7)
            else:
                thunk.replay()
        install(elf, before, build)

    for elf, original in _DIRECT_CONSUMERS:
        guard(elf, original)
    # This alternative stock binder resolves an indexed +38/+40 root when RDI is null.
    guard(sym("Row179LuminanceResourcesRow179LuminanceResourcesAnchor44"), "488d0dcf535e0b")
