"""Opt-in PSR batch-entry observation only; the Rust seam owns no guest ABI."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk

VA_TO_RVA = 0x10000
EXPORTS = (b"skylinevice_observe_rt_build_batch",)
ENTRIES = (sym("RtBuildSeamEntriesSite1"), sym("RtBuildSeamEntriesSite2"))
CALLERS = (sym("RtBuildSeamCallersSite3"), sym("RtBuildSeamCallersSite4"))
_PROLOGUE = "554889e54157415641554154534883e4e0"
STOCK = {
    ENTRIES[0]: _PROLOGUE + "4881ec80c20100",
    ENTRIES[1]: _PROLOGUE + "4881ec60c20100",
    sym("RtBuildSeamStockSite5"): "4881c7b0210100e967000000",
    sym("RtBuildSeamStockSite6"): "4881c3102601004889df4883c4185b415c415d415e415f5de9c837feff",
    **dict.fromkeys(CALLERS, "ff90e8020000"),
}


def preflight(read):
    for va, hex_bytes in STOCK.items():
        expected = bytes.fromhex(hex_bytes)
        if read(va + VA_TO_RVA, len(expected)) != expected:
            raise ValueError(f"PSR build seam stock mismatch: ELF {va:08X}")


def install_rt_build_seam(scene_code, scene_code_rva, export_iat_rva, app_retarget, read):
    """Both entries replay stock, regardless of observation/owner/success."""
    preflight(read)
    iats = {"observe": export_iat_rva(EXPORTS[0])}
    fragment = bytearray()
    patches = []
    for entry in ENTRIES:
        site = entry + VA_TO_RVA
        base = scene_code_rva + len(scene_code) + len(fragment)
        t = _Thunk(base, site, _PROLOGUE, iats)
        t.emit("498bb3d0000000")  # rsi = original absolute return PC
        for caller in CALLERS:
            t.rel("488d05", caller + VA_TO_RVA + 6)
            t.emit("4839c6")
            t.rel("0f84", "observe")
        t.rel("e9", "stock")
        t.at("observe")
        # SysV (image_base, original return PC, adjusted recorder context,
        #       ELF recorder VA, u32 count). No guest row cells are touched.
        t.emit("4889fa")
        t.emit(b"\xb9" + struct.pack("<I", entry))
        t.image()
        t.call("observe")
        t.at("stock")
        t.restore()
        t.replay()
        fragment.extend(t.finish())
        patches.append((site, _PROLOGUE, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
