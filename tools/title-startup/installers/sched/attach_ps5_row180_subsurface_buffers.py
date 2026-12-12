"""Attach the row 180 subsurface table and two seeded indirect-buffer pairs."""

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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_subsurface_buffer",
    "guard": b"skylinevice_guard_row180_subsurface_buffer",
    "retire": b"skylinevice_retire_row180_subsurface_buffer",
    "upload": b"skylinevice_upload_row180_subsurface_table",
}
EXPORTS = tuple(_SYMBOLS.values())

# ELF sites in startup_row180_subsurface_buffers.rs. The stock continuation
# owns stack cleanup and guest-slot publication for both kinds of producer.
_PRODUCERS = (
    (sym("Row180SubsurfaceBuffersProducersAnchor1"), "e8c522b3fe", False),  # Uninitialized 128 x 48 table.
    (sym("Row180SubsurfaceBuffersProducersAnchor2"), "e874e1c3ff", False),  # First seeded 8 x 4 buffer.
    (sym("Row180SubsurfaceBuffersProducersAnchor3"), "e8b4639cfe", True),   # First whole-buffer byte view.
    (sym("Row180SubsurfaceBuffersProducersAnchor4"), "e80fe1c3ff", False),  # Independent second seeded buffer.
    (sym("Row180SubsurfaceBuffersProducersAnchor5"), "e85c639cfe", True),   # Second whole-buffer byte view.
)

_UPLOAD = (sym("Row180SubsurfaceBuffersGuardsAnchor7"), "488b15a45aeb07")
_DIRTY_CLEAR = sym("ClearSubsurfaceTableUploadDirty")

# Fence the loads, not the later declaration guards: several stock branches
# null-test the shell and would otherwise silently skip native work.
_GUARDS = (
    (sym("Row180SubsurfaceBuffersGuardsAnchor6"), "488b0d57d75e0b"),  # Table inline read view.
    (sym("Row180SubsurfaceBuffersGuardsAnchor8"), "488b052f5aeb07"),  # Full table DMA destination.
    (sym("Row180SubsurfaceBuffersGuardsAnchor9"), "488b15dd59eb07"),  # Table bookkeeping after the upload.
    (sym("Row180SubsurfaceBuffersGuardsAnchor10"), "488b05bf3da705"),  # First writable view, then reload.
    (sym("Row180SubsurfaceBuffersGuardsAnchor11"), "488b05783da705"),
    (sym("Row180SubsurfaceBuffersGuardsAnchor12"), "488b150c35a705"),  # First root, then indirect dispatch.
    (sym("Row180SubsurfaceBuffersGuardsAnchor13"), "488b357533a705"),
    (sym("Row180SubsurfaceBuffersGuardsAnchor14"), "488b053f31a705"),  # Second writable view, then reload.
    (sym("Row180SubsurfaceBuffersGuardsAnchor15"), "488b05f730a705"),
    (sym("Row180SubsurfaceBuffersGuardsAnchor16"), "488b15bf2ca705"),  # Second root, then indirect dispatch.
    (sym("Row180SubsurfaceBuffersGuardsAnchor17"), "488b35252ba705"),
)

# Stock cleanup visits each explicit view before its root. The hooks detach
# only the matching native owner; replay leaves stock null handling intact.
_RETIRE = (
    (sym("Row180SubsurfaceBuffersRetireAnchor18"), "488b3d7324a405", "c705e96f4c05000000004885ff7410"),
    (sym("Row180SubsurfaceBuffersRetireAnchor19"), "4c8b351124a405", "4d85f67452"),
    (sym("Row180SubsurfaceBuffersRetireAnchor20"), "488b3dab23a405", "4885ff7410"),
    (sym("Row180SubsurfaceBuffersRetireAnchor21"), "4c8b35af23a405", "4d85f67452"),
    (sym("Row180SubsurfaceBuffersRetireAnchor22"), "488b3d4923a405", "4885ff7410"),
)

# Pin the frame/argument setup and guest publication without checking through
# sibling detours. The CPU/file call at 02997419 stays stock; the reflection
# lookup calls at 029976DD/029976F0/029977F5 stay owned by the SSS effect hook.
_ANCHORS = (
    (sym("CopySubsurfaceRecordsFromStack"), "e84d0420fc"),
    (_DIRTY_CLEAR, "c605d459eb0700"),
    (sym("AssertRetailSlotChildDescriptorPoolCapacity"), "cd41"),  # Stock table capacity assertion, not a detour.
    (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41"),  # Stock explicit-view failure if its root is null.
    (sym("Row180SubsurfaceBuffersAnchorsAnchor25"), "e8f20e8101"),
    (sym("Row180SubsurfaceBuffersAnchorsAnchor26"), "4883ec08bf80000000be30000000ba0100000031c941b808010000"
                 "4531c9415441546a2d"),
    (sym("Row180SubsurfaceBuffersAnchorsAnchor27"), "4883c420bfe4cd94ce31f6488905c3875809"),
    (sym("Row180SubsurfaceBuffersAnchorsAnchor28"), "c5fc1005a3da2e07668905a6875809488d45b0488d5d8848890348c7430820000000"
                 "c5fc1100c5f857c0c5f81143104c89631d4883ec08bf0800000041bd27000000"
                 "be04000000ba010000004889d941b8900000004531c9ff351587580941544155"),
    (sym("Row180SubsurfaceBuffersAnchorsAnchor29"), "4883c4204c8db57cffffff49bf00000000ffffffff4889c7488905ed865809"
                 "31d24c89f64d893e45896608"),
    (sym("Row180SubsurfaceBuffersAnchorsAnchor30"), "488905dd8658094883ec08bf08000000be04000000ba010000004889d9"
                 "41b8900000004531c9ff35c886580941544155"),
    (sym("Row180SubsurfaceBuffersAnchorsAnchor31"), "4883c420488db57cffffff4889c74d893e31d2488905a586580945896608"),
    (sym("Row180SubsurfaceBuffersAnchorsAnchor32"), "bf5d356c3cbe0300000048890593865809"),
)


def _upload_table(thunk):
    # The stock dirty branch has already built 128 x 48 bytes on the stack.
    # Only replace the native table declarations and copy, not the dirty reset.
    thunk.image()
    thunk.emit("4c89f6")  # rsi = r14
    thunk.call("upload")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")
    thunk.emit("83f801")
    thunk.rel("0f85", "reject")
    thunk.restore()
    thunk.resume(_DIRTY_CLEAR)
    thunk.at("stock")
    thunk.restore()
    thunk.replay(3, 7)  # relocated mov rdx,[rip+BF1FEA0]


def install_row180_subsurface_buffers(scene_code, scene_code_rva, export_iat_rva,
                                       app_retarget, read_bytes):
    """Append byte-checked producer, consumer guard, and cleanup thunks."""
    base = scene_code_rva + len(scene_code)
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 subsurface buffer bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def invoke(thunk, site, symbol):
        thunk.image()
        thunk.emit(b"\xbe" + struct.pack("<I", site))
        thunk.call(symbol)

    for site, original in _ANCHORS:
        check(site, original)

    for site, original, view in _PRODUCERS:
        thunk = begin(site, original)
        # SysV (RDI=image, ESI=ELF site, RDX=saved GPRs, RCX=guest RBP).
        # The JMP doesn't push a return address: saved +0xd0 is the first
        # outgoing stack argument, exactly as the Rust bridge expects.
        thunk.emit("488b9424000200004889e9")
        invoke(thunk, site, "prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        if view:
            # Native root allocation failed: preserve stock's null-root INT 41.
            thunk.emit("83f804")
            thunk.rel("0f84", "stock")
        thunk.emit("83f801")
        thunk.rel("0f84", "native")
        thunk.emit("83f803")
        thunk.rel("0f85", "reject")
        thunk.at("native")
        thunk.restore()
        thunk.emit("b800000000")  # Return null without changing original flags.
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        # Give the constructor the exact return address and stack arguments.
        stock = _StockCall(thunk.base + len(thunk.code))
        stock.stock_call(site, thunk.original)
        thunk.emit(stock.code)
        fragment.extend(thunk.finish())

    def replay_load(site, original, symbol):
        thunk = begin(site, original)
        invoke(thunk, site, symbol)
        if symbol == "retire":
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")  # Replay on status 0 or 1.
        else:
            thunk.emit("85c0")
            thunk.rel("0f85", "reject")  # Replay only on status 0.
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    thunk = begin(*_UPLOAD)
    _upload_table(thunk)
    fragment.extend(thunk.finish())

    for site, original in _GUARDS:
        replay_load(site, original, "guard")
    for site, original, following in _RETIRE:
        check(site + 7, following)
        replay_load(site, original, "retire")

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
