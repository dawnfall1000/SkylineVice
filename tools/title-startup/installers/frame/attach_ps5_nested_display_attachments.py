"""Install the four nested row 179 attachment factories and their cleanup."""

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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PE = 0x10000
_CHECK = b"skylinevice_check_nested_display_create"
_PUBLISH = b"skylinevice_publish_nested_display_attachment"
_CREATE = b"skylinevice_create_nested_display_standalone"
_RETIRE = b"skylinevice_retire_nested_display_attachment"
EXPORTS = (_CHECK, _PUBLISH, _CREATE, _RETIRE)


def install_nested_display_attachments(scene_code, scene_code_rva, export_iat_rva,
                                       app_retarget, read_bytes):
    """Append checked thunks alongside the dimension and buffer fragments."""
    iats = {name: export_iat_rva(name) for name in EXPORTS}
    fragment = bytearray()
    patches = []

    def check(elf, stock):
        expected = bytes.fromhex(stock)
        if read_bytes(elf + _PE, len(expected)) != expected:
            raise ValueError(f"Unexpected nested display instructions at ELF {elf:#x}")
        return expected

    def install(elf, stock, emit):
        original = check(elf, stock)
        thunk = _Thunk(scene_code_rva + len(scene_code) + len(fragment))
        emit(thunk, original)
        fragment.extend(thunk.code)
        patches.append((elf + _PE, stock, thunk.base, b"\xe9"))

    def invoke(thunk, symbol, factory, arguments):
        thunk.code.extend(_SAVE)
        thunk.raw(arguments)
        thunk.raw("be")  # ESI = factory ELF.
        thunk.code.extend(struct.pack("<I", factory))
        thunk.rel("488d3d", 0)  # RDI = mapped title image.
        thunk.raw("c5f877")
        thunk.rel("ff15", iats[symbol])
        thunk.raw("84c07502")  # True skips the focused retirement/creation guard.
        thunk.raw("0f0b")
        thunk.code.extend(_RESTORE)

    def stock_call(elf, stock, symbol, factory, arguments):
        def emit(thunk, original):
            invoke(thunk, symbol, factory, arguments)
            thunk.stock_call(elf, original)

        install(elf, stock, emit)

    # The low-capability guards are owned by the shared attacher. Check the
    # original CALLs or the exact guards when applying to an intermediate PE.
    for elf, stock in ((sym("ArenaAttachAnchor1264"), "e87b0b91fb"), (sym("ArenaAttachAnchor1265"), "e8830991fb")):
        if read_bytes(elf + _PE, 5) not in (bytes.fromhex(stock), bytes.fromhex("0f0b909090")):
            raise ValueError(f"Unexpected low-capability display guard at ELF {elf:#x}")

    def publish(factory, call, store, frame_inputs):
        # RDX = RBX receiver. RCX = RSI prior in the preflight, then stored RAX.
        stock_call(factory, call, _CHECK, factory, "4889f14889da")

        def after_store(thunk, original):
            thunk.code.extend(original)
            invoke(thunk, _PUBLISH, factory, "4889c14889da" + frame_inputs)
            thunk.rel("e9", factory + _PE + 5 + len(original))

        install(factory + 5, store, after_store)

    publish(sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor1"), "e8fb180000", "4883c420488903", "4c8d45c24c8d4dd0")
    publish(sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor2"), "e881160000", "4883c4204c8d75a46641ba010040b60148898348030000",
            "4c8d45b24c8d4dc0")

    def standalone(factory, call, original_store):
        check(factory + 5, original_store)

        def create(thunk, _):
            # RCX = original RSI prior, RDX = RBX receiver, R8/R9 = descriptor and clear.
            invoke(thunk, _CREATE, factory, "4989c94989d04889f14889da")
            # The native sidecar owns the resource. The stock slot stays nullable.
            thunk.raw("b800000000")
            thunk.rel("e9", factory + _PE + 5)

        install(factory, call, create)

    standalone(sym("CreateRetailHeatHazeStandaloneSecondPmtTarget"), "e80a160000", "4883c42048898350030000")
    standalone(sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor4"), "e8ce150000", "4883c420488b0ddb0eb80648898358030000")

    for factory, releases in (
        (sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor1"), ((sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor13"), "e8799a1600"), (sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor14"), "e803b151fd"))),
        (sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor2"), ((sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor15"), "e8cd9a1600"), (sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor16"), "e854ba51fd"))),
    ):
        for elf, stock in releases:
            # RDX = the original RDI wrapper.
            stock_call(elf, stock, _RETIRE, factory, "4889fa")

    def retire_at_load(factory, elf, stock):
        def emit(thunk, original):
            end = _PE + elf + len(original)
            slot = end + struct.unpack("<i", original[3:])[0]
            thunk.rel("488b3d", slot)  # Replay the stock load even when the slot is null.
            invoke(thunk, _RETIRE, factory, "4889fa")
            thunk.rel("e9", end)

        install(elf, stock, emit)

    for factory, loads in (
        (sym("CreateRetailHeatHazeStandaloneSecondPmtTarget"), ((sym("RetireRetailNestedDisplayPmtSecondRoot"), "488b3d458a6a08"), (sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor18"), "488b3d72a9a505"))),
        (sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor4"), ((sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor19"), "488b3d418a6a08"), (sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor20"), "488b3d5ea9a505"))),
    ):
        for elf, stock in loads:
            retire_at_load(factory, elf, stock)

    # The paired render bind selects the active and inactive RGBA slots with
    # the title's own index. Both consumers need genuine native lowering.
    for elf, stock in ((sym("GuardRetailLaterHeatHazePmtPairedRenderBind"), "498b9cc650030000"), (sym("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor12"), "4d8ba4c650030000")):
        install(elf, stock, lambda thunk, _: thunk.raw("0f0b"))

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
