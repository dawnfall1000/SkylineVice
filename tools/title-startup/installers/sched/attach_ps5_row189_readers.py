"""Checked guard at the vehicle interior list gate (03257B2E) and reader byte checks.

ELF VAs; PE RVA = VA + 0x10000. The gate `cmp dword [0D65C1C4], 0; jz 03258012` is
the only edge into the vehicle block of the scene batch draw 03256CB0, which holds
every reader of the vehicle cut outputs AAE2448 / AAE244C (see
target/handoff-row189-readers.md). The thunk asks the native owner; count 0 or an
inactive native regime replays the stock compare and branch, anything else traps.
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

import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {"gate": b"skylinevice_row189_readers_gate"}
EXPORTS = tuple(_SYMBOLS.values())

GATE = 0x03257B2E
GATE_STOCK = "833d8f46400a00" "0f84d7040000"  # cmp [0D65C1C4],0 ; jz 03258012
LIST_COUNT = 0x0D65C1C4
GATE_SKIP = 0x03258012  # stock target of the jz (no vehicle list)
GATE_FALL = 0x03257B3B  # first block of the vehicle draw

# Every reader of the cut outputs and of the list, byte-checked (preflight only).
_CHECKS = (
    (GATE, GATE_STOCK),
    (0x03257CBC, "448b2585a78807"),  # mov r12d,[AAE2448]
    (0x03257D4C, "0fb70df9a68807"),  # movzx ecx,word [AAE244C]
    (0x03257F31, "e80a00fc04"),  # call 08217F40(pass,4)
    (0x03257F3E, "e8fdfffb04"),  # call 08217F40(pass,5)
    (0x03C5CEF9, "440fb7254b55e806"),  # 03C5CED0 reads AAE244C
    (0x03C5CF47, "448b25fa54e806"),  # 03C5CED0 reads AAE2448
    (0x00821C19, "833da4a5e30c00"),  # 820AE0 list count test
    (0x00B7F73D, "833d80caad0c00"),  # B7DE20 list count test
    (0x00BD61AA, "833d1360a80c00"),  # BD5FD0 list count test
    (0x00BD7420, "833d9d4da80c00"),  # BD5FD0 list count test
    (0x0627EF6D, "8b0551d23d07"),  # 627EB70 list append reads count
)
# The stock jz must still land on GATE_SKIP.
assert GATE + 7 + 6 + struct.unpack("<i", bytes.fromhex(GATE_STOCK)[9:13])[0] == GATE_SKIP
assert GATE + 7 + struct.unpack("<i", bytes.fromhex(GATE_STOCK)[2:6])[0] == LIST_COUNT


def install_row189_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for site, original in _CHECKS:
        data = bytes.fromhex(original)
        if read_instructions(_pe(site), len(data)) != data:
            raise ValueError(f"Unexpected row 189 reader bytes at ELF {site:#010x}")
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    entry = scene_code_rva + len(scene_code)
    t = _Thunk(entry, _pe(GATE), GATE_STOCK, iats)
    t.emit(b"\xbe" + struct.pack("<I", GATE))  # ESI = site
    t.image()  # RDI = image base
    t.call("gate")
    t.emit("83f802")  # focused stop
    t.rel("0f84", "reject")
    t.restore()
    # Stock compare (RIP-relative, imm8 follows the displacement) and branch, relocated.
    t.rel("833d", _pe(LIST_COUNT) - 1)
    t.emit("00")
    t.rel("0f84", _pe(GATE_SKIP))
    t.resume()  # falls into the vehicle block at 03257B3B
    scene_code.extend(t.finish())
    app_retarget(_pe(GATE), GATE_STOCK, entry, b"\xe9")
