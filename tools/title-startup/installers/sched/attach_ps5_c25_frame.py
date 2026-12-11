"""Entry cut of RunRetailRegularPostAdmissionOwner (ELF 000B55E0, spec S5 FD-C25).

The vehicle two-layer material compute owner is replaced whole: the prologue
`push rbp; mov rbp,rsp; push r15` (6 bytes) becomes a jump into a thunk that calls
`skylinevice_c25_frame(image, return_address)` and

  1 -> returns to the caller (`ret`): the native owner replayed the CPU program
       (gates, bank, flags, end-of-frame resets) and recorded the dispatches and
       uploads into the thread's native recording;
  anything else -> focused UD2 (named refusal printed by the owner).

The title body (24 AGC imports, inlined flush/publish code, console context
loads) is never entered. One cut serves all three callers, which are checked:
the regular callback 0113C930, the type-36 decal-hit job 03185218 and the
alternate-output callback 05308C71. `[rsp]` at the cut is the caller's return
word; the thunk passes it for the owner's log line.

Order: install where the former 000B561C cut was installed (after ph_g5, whose
remaining reader guards lie outside this function). No other installer
byte-checks this prologue. Run as a script for a byte-check preflight:
`attach_ps5_c25_frame.py <retail.exe>`.
"""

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

_SYMBOLS = {"frame": b"skylinevice_c25_frame"}
EXPORTS = tuple(_SYMBOLS.values())

SITE = sym("RunRetailRegularPostAdmissionOwner")
ORIGINAL = "554889e54157"  # push rbp; mov rbp,rsp; push r15

# Check-only windows: the rest of the prologue (frame size 0x1588, the cookie
# load) and the three callers' `call 000B55E0`.
_ANCHORS = (
    (SITE + 6, "415641554154534881ec88150000"),
    (sym("RunRetailRegularPostAdmissionWork"), "e8ab8cf7fe"),
    (sym("CallRetailRegularPostAdmissionOwnerFromDecalHitJob"), "e8c303f3fc"),
    (sym("CallRetailRegularPostAdmissionOwnerFromAlternateOutput"), "e86ac9dafa"),
)

# mov r11,[rsp+200h]: the pre-alignment spill pointer _SAVE keeps (orig rsp - 0D0h).
_SPILL = "4c8b9c2400020000"
# mov rsi,[r11+0D0h]: the original [rsp] at the cut, the caller's return word.
_RETURN_WORD = "498bb3d0000000"


def install_c25_frame(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append the byte-checked 000B55E0 entry cut. Returns the number of patches."""
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected C25 owner bytes at ELF {site:#010x}")

    check(SITE, ORIGINAL)
    for site, original in _ANCHORS:
        check(site, original)

    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(SITE), ORIGINAL, iats)
    t.emit(_SPILL)
    t.emit(_RETURN_WORD)
    t.image()
    t.call("frame")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.emit("c3")  # the native owner replaced the whole call
    fragment = t.finish()

    app_retarget(_pe(SITE), ORIGINAL, base, b"\xe9")
    scene_code.extend(fragment)
    return 1


def _preflight():
    import struct

    pe_path = _SV_Path(_SV_sys.argv[1])
    data = bytearray(pe_path.read_bytes())
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8) for i in range(count)]

    def read_bytes(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                return bytes(data[raw + rva - va:raw + rva - va + size])
        raise ValueError(f"No file-backed section for {rva:#x}")

    patched = []
    scene = bytearray()
    install_c25_frame(scene, 0x20000000, lambda name: 0x30000000,
                      lambda site, original, target, opcode: patched.append(site), read_bytes)
    print(f"verified {len(_ANCHORS) + 1} windows, {len(patched)} detour, fragment {len(scene)} bytes")


if __name__ == "__main__":
    _preflight()
