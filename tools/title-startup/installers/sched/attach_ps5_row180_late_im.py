"""Late `im` recipe effect: checked loads of cell 0BF1B100 and intern guards (ELF VAs).

Install after the installers that patch the row-180 effect arms. Nothing here patches
`03946310`, `0252BC80`/`02531900` bodies beyond the seven 7-byte loads and the seven
5-byte intern calls named below; no other installer touches those windows.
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
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_late_im_load", b"skylinevice_row180_late_im_guard")
CELL, INTERN = sym("RetailLateImRecipeEffect"), sym("InternRenderConfigurationAlternateEntry")
# (site, destination register): `mov r8/rsi, [rip + CELL]`. Spill offsets from `_SAVE`:
# [r11+0x18] = R8, [r11+0x28] = RSI.
LOADS = (
    (sym("LoadRetailLateImRecipeEffect"), "r8"), (sym("Row180LateImLoadsSite11"), "rsi"), (sym("Row180LateImLoadsSite12"), "r8"), (sym("Row180LateImLoadsSite13"), "rsi"),
    (sym("Row180LateImLoadsSite14"), "r8"), (sym("Row180LateImLoadsSite15"), "rsi"), (sym("Row180LateImLoadsSite16"), "r8"),
)
CALLS = (sym("ConsumeRetailStartupImSelectorRecipeDescriptor"), sym("Row180LateImCallsSite4"), sym("Row180LateImCallsSite5"), sym("Row180LateImCallsSite6"), sym("Row180LateImCallsSite7"), sym("Row180LateImCallsSite8"), sym("Row180LateImCallsSite9"))
_LOAD = {"r8": ("4c8b05", "18"), "rsi": ("488b35", "28")}


def _rel32(op, site, target):
    return bytes.fromhex(op) + struct.pack("<i", target - site - len(bytes.fromhex(op)) - 4)


WINDOWS = {
    **{site: _rel32(_LOAD[reg][0], site, CELL) for site, reg in LOADS},
    **{site: b"\xe8" + struct.pack("<i", INTERN - site - 5) for site in CALLS},
}


def install_row180_late_im(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for elf, raw in WINDOWS.items():
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected late im bytes at ELF {elf:#010x}")
    iats = {"load": export_iat_rva(EXPORTS[0]), "guard": export_iat_rva(EXPORTS[1])}
    fragment, patches = bytearray(), []

    def begin(site, opcode):
        base = scene_code_rva + len(scene_code) + len(fragment)
        raw = WINDOWS[site].hex()
        patches.append((_pe(site), raw, base, opcode))
        return _Thunk(base, _pe(site), raw, iats)

    for site, reg in LOADS:
        prefix, slot = _LOAD[reg]
        t = begin(site, b"\xe9")
        t.rel("488b05", _pe(CELL))      # RAX = the guest cell (null on this path)
        t.emit("4885c0")
        t.rel("0f85", "result")          # an existing stock effect takes precedence
        t.image()                        # RDI = image
        t.call("load")
        t.emit("4883f801")
        t.rel("0f84", "reject")          # 1: effect cannot be described
        t.rel("0f82", "stock")           # 0: no mounted FXDB yet -> stock load
        t.at("result")
        t.emit("4c8b9c2400020000" + "498943" + slot)   # spill slot of the destination register
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        t.replay(3, 7)                   # `mov reg, [rip+disp32]` with the original displacement
        fragment.extend(t.finish())

    for site in CALLS:
        t = begin(site, b"\xe8")         # CALL keeps the exact guest return word
        t.emit("4889fe")                 # RSI = descriptor (guest RDI)
        t.image()                        # RDI = image
        t.call("guard")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.rel("e9", _pe(INTERN))
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
