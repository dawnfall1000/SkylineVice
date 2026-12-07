"""Retail engine-side RT observation; never replaces PSR work or publications."""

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
from installers.sched.attach_ps5_row180_gpu_scratch import WINDOWS as SCRATCH_WINDOWS, _CHECKS
from installers.rt.attach_ps5_rt_scene import preflight as preflight_scene

VA_TO_RVA = 0x10000
EXPORTS = (b"skylinevice_observe_rt_scene_entry",)
_BUILD = "554889e54157415641554154534881ec98000000"
_ALIGN = "554889e54157415641554154534883e4e0"
# Entry -> (whole overwritten instructions, allowed direct CALL sites).
ENTRIES = {
    sym("BvhStreamStockSite2"): (_BUILD, (sym("RtSceneHooksEntriesSite22"), sym("RtSceneHooksEntriesSite23"), sym("BuildBillboard32RaySceneGeometry"), sym("RtSceneHooksEntriesSite25"),
                          sym("RtSceneHooksEntriesSite26"), sym("RtSceneHooksEntriesSite27"), sym("RtSceneHooksEntriesSite28"), sym("RtSceneHooksEntriesSite29"),
                          sym("RtSceneHooksEntriesSite30"), sym("RtSceneHooksEntriesSite31"), sym("RtSceneHooksEntriesSite32"), sym("RtSceneHooksEntriesSite33"),
                          sym("RtSceneHooksEntriesSite34"))),
    sym("BvhStreamStockSite1"): (_ALIGN, (sym("RtSceneHooksEntriesSite35"), sym("RtSceneHooksEntriesSite36"), sym("RtSceneHooksEntriesSite37"), sym("RtSceneHooksEntriesSite38"),
                          sym("RtSceneHooksEntriesSite39"), sym("RtSceneHooksEntriesSite40"), sym("RtSceneHooksEntriesSite41"))),
    sym("RtSceneHooksEntriesSite3"): (_ALIGN, (sym("RtSceneHooksEntriesSite42"), sym("RtSceneHooksEntriesSite43"))),
}
PSR_CALLS = {sym("RtSceneHooksPsrCallsSite4"): 0x2F0, sym("RtBuildSeamCallersSite3"): 0x2E8,
             sym("RtSceneHooksPsrCallsSite6"): 0x2F8, sym("RtBuildSeamCallersSite4"): 0x2E8}
PSR_VTABLES = {
    sym("RetailGfxContextWrapperVtable"): (sym("RtSceneHooksPsrVtablesTable16"), sym("RtSceneHooksPsrVtablesTable17"), sym("RtSceneHooksPsrVtablesTable18")),
    sym("RtSceneHooksPsrVtablesTable9"): (sym("RtSceneHooksPsrVtablesTable19"), sym("RtSceneHooksPsrVtablesTable20"), sym("RtSceneHooksPsrVtablesTable21")),
}
# Byte-check, never detour: header-ready/fallback, allocator failure, packed
# source transfer, and both gated pre-build deformation dispatches.
ANCHORS = {
    sym("BvhStreamStockSite9"): "48b85053525f4256484c49394500750b41f64518400f8569020000"
                "410fb7463e48c1e03049894638",
    sym("RtSceneHooksAnchorsSite11"): "ff10498946184885c00f8438050000",
    sym("RtSceneHooksAnchorsSite12"): "498b7e18498b7620488b5580e8bcf9bf0749c7462000000000"
                "418b0683e0cf83c820418906",
    sym("RtSceneHooksAnchorsSite13"): "833dc1289c0500",
    sym("RtSceneHooksAnchorsSite14"): "ff9068010000",
    sym("RtSceneHooksAnchorsSite15"): "ff9068010000",
}


def preflight(read):
    """Check every window before the existing scratch installer runs."""
    preflight_scene(read)
    for va, hex_bytes in SCRATCH_WINDOWS + _CHECKS:
        data = bytes.fromhex(hex_bytes)
        if read(va + VA_TO_RVA, len(data)) != data:
            raise ValueError(f"RT scene scratch preflight: ELF {va:08X}")
    for entry, (_, callers) in ENTRIES.items():
        for site in callers:
            want = b"\xe8" + struct.pack("<i", entry - site - 5)
            if read(site + VA_TO_RVA, 5) != want:
                raise ValueError(f"RT scene caller preflight: ELF {site:08X}")
    for site, slot in PSR_CALLS.items():
        want = b"\xff\x90" + struct.pack("<I", slot)
        if read(site + VA_TO_RVA, len(want)) != want:
            raise ValueError(f"RT scene PSR slot preflight: ELF {site:08X}")
    for site, hex_bytes in ANCHORS.items():
        data = bytes.fromhex(hex_bytes)
        if read(site + VA_TO_RVA, len(data)) != data:
            raise ValueError(f"RT scene ABI anchor: ELF {site:08X}")


def install_rt_scene_hooks(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Install before the stock-byte-checked Row 180 scratch attachment.

    No branch on the observer's return. For every path (claimed or not) run
    the original prologue and continue, including stock allocation failures.
    None of the PSR slot calls or existing scratch windows is retargeted here.
    """
    preflight(read_bytes)
    iats = {"observe": export_iat_rva(EXPORTS[0])}
    fragment = bytearray()
    patches = []
    for entry, (original, callers) in ENTRIES.items():
        site = entry + VA_TO_RVA
        base = scene_code_rva + len(scene_code) + len(fragment)
        t = _Thunk(base, site, original, iats)
        # _SAVE keeps R11 = pre-alignment spill address. From there the
        # original RSP is +0xd0 (red zone plus flags and nine GPR pushes).
        t.emit("498bb3d0000000")  # rsi = original absolute return PC
        for call in callers:
            t.rel("488d05", call + VA_TO_RVA + 5)
            t.emit("4839c6")     # cmp rsi, rax
            t.rel("0f84", "observe")
        t.rel("e9", "stock")
        t.at("observe")
        # SysV (image, return PC, opaque arg0, entry ELF VA, raw arg2, raw arg3).
        t.emit("4189d04189c94889fa")  # r8d=edx; r9d=ecx; rdx=rdi
        t.emit(b"\xb9" + struct.pack("<I", entry))
        t.image()
        t.call("observe")
        t.at("stock")
        t.restore()
        t.replay()
        fragment.extend(t.finish())
        patches.append((site, original, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
