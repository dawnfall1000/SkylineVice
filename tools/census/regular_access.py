"""Verify the regular and alternate 0113C130 resource access guards."""
import struct

if __package__:
    from .terrain_indirection import SHIFT
else:
    from terrain_indirection import SHIFT


# Pin the reviewed incoming control flow and the continuations after each call.
BASE = "f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4"
STAGE = "276761eb6ac83eec645df480f2be9cc7dc5a83185c7ec341d1cecffe30e787c9"
ACCESS = 0x0023F890 + SHIFT
# ELF window, original store / range merge / call, staged thunk RVA.
GUARDS = (
    (0x0113CD7C, bytes.fromhex("c68724210100014809c1e8052b10ff"), 0x100949A5),
    (0x0113DA30, bytes.fromhex("c68724210100014809c1e8511e10ff"), 0x10094A81),
)
SITES = frozenset(site + 10 for site, _, _ in GUARDS)


def _guard(start, resume):
    # Null RDI branches past the original call. A live context sets its
    # pending byte, merges the range, and pushes the same return address
    # in place of saved RAX before tail-jumping to the native S1 entry.
    return (
        bytes.fromhex("4885ff0f84") + struct.pack("<i", resume - (start + 9))
        + bytes.fromhex("c68724210100014809c150488d05") + struct.pack("<i", resume - (start + 27))
        + bytes.fromhex("48870424e9") + struct.pack("<i", ACCESS - (start + 36))
    )


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at, access_installed):
    if base_hash != BASE or stage_hash != STAGE or not access_installed:
        return frozenset()
    for site, stock, start in GUARDS:
        at = site + SHIFT
        detour = b"\xe9" + struct.pack("<i", start - (at + 5)) + b"\x90" * 10
        if rb(at, len(stock)) != stock or rs(at, len(stock)) != detour:
            return frozenset()
        code = _guard(start, at + len(stock))
        if (section_at(start) != b".svtext" or section_at(start + len(code) - 1) != b".svtext"
                or rs(start, len(code)) != code):
            return frozenset()
    return SITES
