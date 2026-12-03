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
    0x01366FC0: (_BUILD, (0x063FB111, 0x063FB362, 0x064019E5, 0x064021D0,
                          0x064028B2, 0x064039BB, 0x0640521E, 0x0640814A,
                          0x0640A6B5, 0x0640D68D, 0x0640FF8F, 0x06411816,
                          0x0641349A)),
    0x064060F0: (_ALIGN, (0x032335F2, 0x063F83D3, 0x063F8F89, 0x063F9AE8,
                          0x063FA573, 0x06411C33, 0x06412987)),
    0x063F4480: (_ALIGN, (0x03235DA5, 0x0323677C)),
}
PSR_CALLS = {0x063F55BD: 0x2F0, 0x063F5873: 0x2E8,
             0x063F5894: 0x2F8, 0x063F58CC: 0x2E8}
PSR_VTABLES = {
    0x0A3DC2C8: (0x0286E8C0, 0x024635B0, 0x02B90360),
    0x0A3DC5E8: (0x08553540, 0x085535E0, 0x08553600),
}
# Byte-check, never detour: header-ready/fallback, allocator failure, packed
# source transfer, and both gated pre-build deformation dispatches.
ANCHORS = {
    0x01367509: "48b85053525f4256484c49394500750b41f64518400f8569020000"
                "410fb7463e48c1e03049894638",
    0x01367924: "ff10498946184885c00f8438050000",
    0x01367E73: "498b7e18498b7620488b5580e8bcf9bf0749c7462000000000"
                "418b0683e0cf83c820418906",
    0x063F5228: "833dc1289c0500",
    0x063F52D8: "ff9068010000",
    0x063F537D: "ff9068010000",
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
