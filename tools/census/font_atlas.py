"""Verify the embedded startup font atlas bridge in 032FED40."""
import hashlib
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE

SITES = frozenset({0x032FEF30})
CALL = 0x032FEF30 + SHIFT
ORIGINAL = 0x01BC7E10 + SHIFT
REJOIN = CALL + 5
ANCHOR = bytes.fromhex("c4c1722ac4c4e3792185e0fdffff")
THUNK = 0x08544240 + SHIFT
PIXELS = 0x09E809D0 + SHIFT
IAT = 0x0FF01FE0
NAME = 0x0FF002E2
IMPORT = b"\0\0skylinevice_upload_startup_font_atlas\0"

# The original PE still contains code here. The installer prepares the
# padding before emitting this bridge, so compare the pre-install span too.
STOCK_THUNK = "5c3047d462bac4ecbe034f4cc5d3c0ae65caf4d225eaec6bff5f4f5ee1289db5"
BRIDGE = (
    # All four argument mismatches branch to 08544273 (int 41h, ud2).
    bytes.fromhex("4885ff752e85d2752a83f90275254183f908751f")
    + bytes.fromhex("4889f74c89c64c89f1")
    + b"\x48\x8d\x15" + struct.pack("<i", PIXELS - (THUNK + 36))
    + b"\xff\x15" + struct.pack("<i", IAT - (THUNK + 42))
    + b"\x84\xc0\x74\x05"  # A false upload result takes the same trap.
    + b"\xe9" + struct.pack("<i", REJOIN - (THUNK + 51))
    + b"\xcd\x41\x0f\x0b"
)


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if (base_hash, stage_hash) != (BASE, STAGE):
        return frozenset()
    for at in (CALL, REJOIN + len(ANCHOR) - 1, THUNK, THUNK + len(BRIDGE) - 1):
        if section_at(at) != b".elf0":
            return frozenset()
    if (
        rb(CALL, 5) == b"\xe8" + struct.pack("<i", ORIGINAL - REJOIN)
        and rs(CALL, 5) == b"\xe9" + struct.pack("<i", THUNK - REJOIN)
        and rb(REJOIN, len(ANCHOR)) == rs(REJOIN, len(ANCHOR)) == ANCHOR
        and hashlib.sha256(rb(THUNK, len(BRIDGE))).hexdigest() == STOCK_THUNK
        and rs(THUNK, len(BRIDGE)) == BRIDGE
        and section_at(IAT) == section_at(NAME) == b".svboot"
        and rs(IAT, 8) == struct.pack("<Q", NAME)
        and rs(NAME, len(IMPORT)) == IMPORT
    ):
        return SITES
    return frozenset()
