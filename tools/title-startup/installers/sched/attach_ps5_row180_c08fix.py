"""Row-180 C08 byte-lane check (ELF VAs). Check-only: emits no thunk, patch or export.

The fix itself is `startup_row180_c08fix::lane_cell`, wired into
`startup_row180_ph_g3::lane_cell` by the diff in target/handoff-row180-stops2.md.
This installer byte-checks everything that proof relies on, in the buffer the
arena attach has already patched, so a drifting loop shape fails the attach.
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

from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = ()
GRID, RAW = 0x025D58D0, 0x0135DB40

# Loop control of the C08 builder (063263F0): lane register R15 is a byte offset.
LOOP = {
    0x06328174: bytes.fromhex("4531ff"),        # xor r15d, r15d
    0x06328F4F: bytes.fromhex("4983c708"),      # add r15, 8
    0x06328F5E: bytes.fromhex("4983ff18"),      # cmp r15, 18h
    0x06328F62: bytes.fromhex("0f85"),          # jne 0632818B (rel32 follows)
}
LOOP_BACKEDGE = (0x06328F62, 0x0632818B)

# The four lane-indexed typed-grid / alias call sites and the checks the tests make.
SITES = ((0x06328CE0, GRID), (0x06328D17, RAW), (0x06328DD4, GRID), (0x06328E0F, RAW))
LANES = (0, 8, 16)


def _rel32(site, target):
    return b"\xe8" + struct.pack("<i", target - site - 5)


def install_row180_c08fix(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for elf, raw in LOOP.items():
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected C08 lane loop bytes at ELF {elf:#010x}")
    site, target = LOOP_BACKEDGE
    rel, = struct.unpack("<i", read_instructions(_pe(site) + 2, 4))
    if site + 6 + rel != target:
        raise ValueError("C08 lane loop back-edge moved")
    for elf, callee in SITES:
        # Stock CALL, or the 5-byte JMP the G3 bank installer replaced it with.
        got = read_instructions(_pe(elf), 5)
        if got != _rel32(elf, callee) and got[0] != 0xE9:
            raise ValueError(f"Unexpected C08 bank site bytes at ELF {elf:#010x}")
