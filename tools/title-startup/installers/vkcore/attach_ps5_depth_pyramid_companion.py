"""Depth-pyramid readers that keep a fence (phase 2 of the cut rework, family 'world').

The companion arm at 01BC7B33 is gone: the stock root call reaches the shared texfamily
owner by its arguments, stock stores the record at 0B3EFC98 and its views in 0B3EFCA0
(whole) / 0B3EFCB0 (sampled mips) / 0B3EFD30 (storage mips), and the stock release in
ShutdownRetailCRenderer retires them through the owner's retire cuts. Readers whose
function goes on to a console call keep a fence on the record they load
(`skylinevice_world_record_native`); the other readers run stock.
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
from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row181_terrain_ped import EXPORTS as _WORLD, world_fence

BEGIN_IMAGES = b"skylinevice_begin_cull_phase_images"
CAPTURE_IMAGES = b"skylinevice_capture_cull_phase_images"
EXPORTS = (BEGIN_IMAGES, CAPTURE_IMAGES)

# Observe the published fallback first and the chosen primary immediately before
# the sampled-record loads. All three continuations run the original instructions.
CULL_IMAGES = (
    (0x0645C53E, "31f6498d7c2408", BEGIN_IMAGES, None),
    (0x064488FA, "488b4028488b4018", CAPTURE_IMAGES, "b902000000"),  # ecx = default route 2
    (0x06448A08, "488b4028488b5018", CAPTURE_IMAGES, "4489f1"),      # ecx = bank r14d
)

# Class 4: RIP-relative loads of the pyramid cells in functions with console reach
# (01352640, 02080EC0, 024A0420, 02E33470, 0369E590).
READS = (
    (0x01352691, "488b0500d6090a"), (0x01352F40, "488d0d69cd090a"), (0x013531E1, "488b05b8ca090a"),
    (0x0208158A, "488b0d0fe73609"), (0x024A0BA0, "488d05f9f0f408"), (0x024A30DD, "488d05bccbf408"),
    (0x02E35BDA, "488b05bfa05b08"), (0x036BB1D3, "488b05c64ad307"),
)
# Class 4, register-indirect (01319F00, 062D79C0): (site, original, `mov rsi,[reg]`, whole view only).
INDIRECT = (
    (0x0131AAB7, "488b094189c7", "488b31", True),       # RCX may select another resource (0131AAA5)
    (0x062D9A20, "488b08488b056e55e705", "488b30", False),
    (0x062D9C12, "488b134981c5a8000000", "488b33", False),
)


def install_depth_pyramid_companion(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iat = export_iat_rva(_WORLD[0])

    def install(site, original, code):
        app_retarget(_pe(site), original, scene_code_rva + len(scene_code), b"\xe9")
        scene_code.extend(code)

    for site, original in READS:
        install(site, original, world_fence(scene_code_rva + len(scene_code), site, original, iat))

    for site, original, load, whole_only in INDIRECT:
        t = _Thunk(scene_code_rva + len(scene_code), _pe(site), original, {"native": iat})
        if whole_only:
            t.rel("488d05", _pe(sym("DepthPyramidCompanionSelectedWholeViewGlobal20")))
            t.emit("4839c1")
            t.rel("0f85", "stock")
        t.emit(load)
        t.emit(b"\xba" + struct.pack("<I", site))
        t.image()
        t.call("native")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.at("stock")
        t.restore()
        if site == 0x062D9A20:
            # mov rcx,[rax]; mov rax,[rip+FastViewGlobal21] (relocated), then resume.
            t.emit("488b08")
            t.rel("488b05", _pe(sym("DepthPyramidCompanionFastViewGlobal21")))
            t.resume()
        else:
            t.replay()
        install(site, original, t.finish())

    for site, original, export, route in CULL_IMAGES:
        t = _Thunk(scene_code_rva + len(scene_code), _pe(site), original, {"images": export_iat_rva(export)})
        if route is not None:
            t.emit("4c89e64889c2")  # rsi = block (r12), rdx = primary (rax)
            t.emit(route)
        t.image()
        t.call("images")
        t.restore()
        t.replay()
        install(site, original, t.finish())
