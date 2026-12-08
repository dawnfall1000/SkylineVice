"""r167: entry hook of RebuildRetailStreamedTextureView 0133FEE0 (streamed world textures).

0133FEE0(backing, request) is called once a streamed texture's pages hold its texels (four
callers, all in the mip-streaming path: 002EDEEE, 002EE879, 0300521C, 030053C0). The thunk
saves every register, calls

    skylinevice_streamed_texture_view(image, backing = RDI, request = RSI, return word)

(sv-prim startup_streamed_texture: the native image of the backing gets the detiled chain),
restores everything, replays the stock prologue `push rbp; mov rbp, rsp; push r15` and
continues at 0133FEE6. Stock 0133FEE0 always runs unchanged afterwards; the export's result is
ignored. The return word is read from the original RSP (the _SAVE spill pointer + 0xD0:
red zone 0x80, flags and nine GPRs 0x50).
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import struct

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORT = b"skylinevice_streamed_texture_view"
ENTRY = "554889e54157"          # push rbp; mov rbp, rsp; push r15
# The four stock calls (ELF VA, call rel32 -> 0133FEE0): checked, not patched.
CALLS = (
    sym("StreamedTextureViewCallDeferredReleaseA"),
    sym("StreamedTextureViewCallDeferredReleaseB"),
    sym("StreamedTextureViewCallCreateBackingA"),
    sym("StreamedTextureViewCallCreateBackingB"),
)


def call_bytes(call, callee):
    return b"\xe8" + struct.pack("<i", callee - (call + 5))


def verify(read_instructions):
    site = sym("RebuildRetailStreamedTextureView")
    if read_instructions(_pe(site), len(ENTRY) // 2) != bytes.fromhex(ENTRY):
        raise ValueError(f"Unexpected 0133FEE0 prologue at ELF {site:#010x}")
    for call in CALLS:
        if read_instructions(_pe(call), 5) != call_bytes(call, site):
            raise ValueError(f"Unexpected streamed-texture view call at ELF {call:#010x}")


def build(entry, iats):
    site = sym("RebuildRetailStreamedTextureView")
    t = _Thunk(entry, _pe(site), ENTRY, iats)   # starts with _SAVE
    t.emit("4889f2")                             # rdx = rsi (request)
    t.emit("4889fe")                             # rsi = rdi (backing)
    t.emit("4c8b9c2400020000")                   # r11 = _SAVE spill pointer
    t.emit("498b8bd0000000")                     # rcx = [r11+0xD0] (return word)
    t.image()                                    # rdi = image
    t.call("view")
    t.restore()
    t.replay()                                   # stock prologue, then 0133FEE6
    return t


def install_streamed_texture_view(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    verify(read_instructions)
    site = sym("RebuildRetailStreamedTextureView")
    entry = scene_code_rva + len(scene_code)
    code = build(entry, {"view": export_iat_rva(EXPORT)}).finish()
    app_retarget(_pe(site), ENTRY, entry, b"\xe9")
    scene_code.extend(code)
    return 1
