"""Checked row 189 VFX vbuffer producer, unlowered readers, and retirement."""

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

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_startup_row189_vfx_vbuffer",
    "guard": b"skylinevice_guard_startup_row189_vfx_vbuffer",
    "retire": b"skylinevice_retire_startup_row189_vfx_vbuffer",
}
EXPORTS = tuple(_SYMBOLS.values())

_CHILD_CALL = sym("Row189VfxVbufferChildCall")
_CHILD = sym("Row189VfxVbufferChild")
_CHILD_CALL_STOCK = "e8ad000000"
_RETIRE = sym("Row189VfxVbufferRetire")
_RETIRE_STOCK = "4c8b3dc814e904"
_RETIRE_RESUME = sym("Row189VfxVbufferRetireResume")
_WORD_CELL = sym("Row189VfxVbufferWordCell")

# Exact RIP-relative view-cell readers from startup_row189_vfx_vbuffer.rs.
_READS = (
    # CAPACITY_READERS
    (sym("Row189VfxVbufferReadsAnchor6"), "488b05698cd70c"),
    (sym("Row189VfxVbufferReadsAnchor7"), "488b058f87d70c"),
    (sym("Row189VfxVbufferReadsAnchor8"), "488b05e385740c"),
    # BINDERS
    (sym("Row189VfxVbufferReadsAnchor9"), "488b155117ff0a"),
    (sym("Row189VfxVbufferReadsAnchor10"), "488b15e016ff0a"),
    (sym("Row189VfxVbufferReadsAnchor11"), "488b150487fe0a"),
    (sym("Row189VfxVbufferReadsAnchor12"), "488b1503bdc60a"),
    (sym("Row189VfxVbufferReadsAnchor13"), "488b153097bd06"),
    # TRACKERS
    (sym("Row189VfxVbufferReadsAnchor14"), "488b0594750d0a"),
    (sym("Row189VfxVbufferReadsAnchor15"), "488b05d96b0d0a"),
    (sym("Row189VfxVbufferReadsAnchor16"), "488b052b11e909"),
    (sym("Row189VfxVbufferReadsAnchor17"), "488b050703e909"),
    (sym("Row189VfxVbufferReadsAnchor18"), "488b050fc10f06"),
)

# From the stock ELF: verify the caller continuation, constructor inputs,
# explicit view and publication, null-root diagnostic, and skipped teardown.
_CHECKS = (
    (sym("Row189VfxVbufferChecksSite19"), "554889e5c7059e66b40a00000000" + _CHILD_CALL_STOCK
                 + "488b0546bf240c"),
    (_CHILD, "554889e54156534883ec20488b1d2669ec07488b03488945e84883ec08"
             "4531f6bf00100000be0c000000ba0100000031c941b8880000004531c9"
             "6a0041566a2de81b220b004883c420488b154865b40a48b900000000ffffffff"
             "488d75dc4889c748890e44897608e863a4e3fe4889052465b40a"
             "488b03483b45e875094883c4205b415e5dc3e80553a4060f0b"),
    (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff"),
    (_RETIRE, _RETIRE_STOCK + "66c70567caed0400004d8b77084d85f6742a41f64610047523"
              "498b46304885c0741a488b0889ca83e20783fa020f84ef9100004883e1f8"
              "4889c875e64c89ffe82c339ff9be200000004c89ffe80fc51cf84c89f731db"
              "48891d6b14e904e8cecfabf848891d5f14e904"),
    (_RETIRE_RESUME, "488b3d5014e904e89b657ffb48891d4414e904"),
    *_READS,
)


def install_row189_vfx_vbuffer(scene_code, scene_code_rva, export_iat_rva,
                               app_retarget, read_instructions):
    """Append thunks after checking the staged PE against the stock ELF bytes."""
    for elf, stock in _CHECKS:
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 189 VFX vbuffer bytes at ELF {elf:#010x}")

    iats = {kind: export_iat_rva(symbol) for kind, symbol in _SYMBOLS.items()}
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def begin(elf, stock, opcode=b"\xe9"):
        site, entry = _pe(elf), base + len(fragment)
        # Preflight the site's jump as well as the thunk fixups before writes.
        struct.pack("<i", entry - site - 5)
        patches.append((site, stock, entry, opcode))
        return _Thunk(entry, site, stock, iats)

    def stock_or_native(thunk):
        thunk.emit("85c0")               # 0 = STOCK
        thunk.rel("0f84", "stock")
        thunk.emit("83f801")             # 1 = NATIVE; reject any other value
        thunk.rel("0f85", "reject")
        thunk.restore()

    # Keep an actual CALL at the title site. Its original return is above the
    # red zone (0x80) and ten pushes (0x50) from _SAVE's pre-alignment spill.
    thunk = begin(_CHILD_CALL, _CHILD_CALL_STOCK, b"\xe8")
    thunk.emit("498bb3d0000000")          # RSI = original 025235C3 return VA
    thunk.image()
    thunk.call("prepare")
    stock_or_native(thunk)
    thunk.emit("c3")                     # Return to 025235C3, no guest publication
    thunk.at("stock")
    thunk.restore()
    thunk.rel("e9", _pe(_CHILD))          # Same return and live-ins as the stock CALL
    fragment.extend(thunk.finish())

    for elf, stock in _READS:
        thunk = begin(elf, stock)
        thunk.image()
        thunk.emit(b"\xbe" + struct.pack("<I", elf))  # ESI = ELF VA, not PE RVA
        thunk.call("guard")
        thunk.emit("85c0")
        thunk.rel("0f85", "reject")       # Guard admits only STOCK
        thunk.restore()
        thunk.replay(3, 7)                 # Relocate the original load and rejoin
        fragment.extend(thunk.finish())

    thunk = begin(_RETIRE, _RETIRE_STOCK)
    thunk.image()
    thunk.call("retire")
    stock_or_native(thunk)
    # Reproduce 081D8740's word clear, including the imm16 in the RIP base.
    thunk.rel("66c705", _pe(_WORD_CELL) - 2)
    thunk.emit("000031db")                # Zero EBX for the neighbor's slot clear at 081D87B5
    thunk.resume(_RETIRE_RESUME)
    thunk.at("stock")
    thunk.restore()
    thunk.replay(3, 7)                     # Rejoin at 081D8740; entire stock teardown stays intact
    fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
