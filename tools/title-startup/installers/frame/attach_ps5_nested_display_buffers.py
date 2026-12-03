"""Install the normal row 179 display bank's two typed buffers."""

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

_PREPARE = b"skylinevice_prepare_nested_display_buffer"
_RETIRE = b"skylinevice_retire_nested_display_buffer"
_CHECK_READ = b"skylinevice_check_nested_display_buffer_read"
EXPORTS = (_PREPARE, _RETIRE, _CHECK_READ)

_FACTORIES = (
    (0x025D6B24, "e8a7edffff", "4883c42048894350"),
    (0x025D6B50, "e8eb6fd8fe", "48894358"),
    (0x025D6CAC, "e81fecffff", "4883c42048894348"),
)
_RETIRE_LOADS = (
    (0x038653A4, "488b3dcd83d108"),
    (0x038653BB, "488b3dae83d108"),
    (0x038653D2, "488b3d8f83d108"),
)
_READS = (
    (0x0384787C, "4c8b3df55ed308"),
    (0x03847957, "488b051a5ed308"),
    (0x03847B32, "488b053f5cd308"),
    (0x0384A816, "488b1d532fd308"),
)


def install_nested_display_buffers(scene_code, scene_code_rva, export_iat_rva,
                                   app_retarget, read_bytes):
    """Append checked call and slot hooks. The original slot stores still execute."""
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "retire": export_iat_rva(_RETIRE),
        "check_read": export_iat_rva(_CHECK_READ),
    }
    base = scene_code_rva + len(scene_code)
    fragment = bytearray()
    patches = []

    def check(elf, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected display buffer instructions at ELF {elf:#x}")

    def begin(elf, original):
        check(elf, original)
        target = base + len(fragment)
        patches.append((_pe(elf), original, target, b"\xe9"))
        thunk = _Thunk(target, _pe(elf), original, iats)
        thunk.emit(b"\xbe" + struct.pack("<I", elf))  # ESI = site.
        return thunk

    check(0x025D6B6D, "e90e000000")  # The original computed-parameter tail.
    check(0x0135E038, "cd41e933fbffff")  # Stock null-root diagnosis in the view factory.
    for elf, code in (
        (0x038653EB, "e8104b36feebbe"),
        (0x038653F2, "e8790343fdebce"),
        (0x038653F9, "e8720343fdebde"),
    ):
        check(elf, code)

    for elf, original, store in _FACTORIES:
        check(elf + 5, store)
        thunk = begin(elf, original)
        thunk.emit("4889da488b8c24000200004989e8")  # RDX = shell, RCX = _SAVE spill, R8 = RBP.
        thunk.image()
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        if elf == 0x025D6B50:
            thunk.emit("83f804")
            thunk.rel("0f84", "stock")  # Missing backing: original RDI is null.
        thunk.emit("83f801")
        thunk.rel("0f84", "sidecar")
        thunk.emit("83f803")
        thunk.rel("0f85", "reject")
        thunk.at("sidecar")
        thunk.emit("31c0")  # The nullable slot contains no guest pointer for a native resource.
        thunk.keep_result()
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        thunk.replay(1, 5)
        fragment.extend(thunk.finish())

    # Cleanup begins at the slot loads, which also execute on the stock null path.
    for group, symbol in ((_RETIRE_LOADS, "retire"), (_READS, "check_read")):
        for elf, original in group:
            thunk = begin(elf, original)
            thunk.image()
            thunk.call(symbol)
            thunk.emit("84c0")
            thunk.rel("0f84", "reject")
            thunk.restore()
            thunk.replay(3, 7)
            fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
