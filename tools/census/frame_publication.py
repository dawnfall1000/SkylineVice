"""Verify the adjacent frame constants and rotating roots cuts in 0318C870."""
import hashlib
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE


# attach_ps5_arena.py replace_instructions spans, in PE RVAs. Both
# replacements must be intact: the constants jump lands on the roots cut.
CONSTANTS = 0x0318CAC5 + SHIFT
ROOTS = 0x0318D557 + SHIFT
REJOIN = 0x0318D661 + SHIFT
ANCHOR = bytes.fromhex("48833d57c62507007550")
TLS_INDEX = 0x0F621028
STOCK_DIGESTS = (
    "fc6a937a06c54e46d07b5e9c0dc04baadda364141fc1bf7a3eb24c273b7a64e0",
    "7b9d0e09007e2dfb9a6ee5377f903da7db713eabf3b5a1d2459be84612bcecef",
)
# skylinevice_publish_frame_constants and skylinevice_bind_startup_frame_roots
# in the pinned staged image. These are inline replacements, not .svtext jumps.
BLOCKS = ((CONSTANTS, ROOTS, 0x0FF02088), (ROOTS, REJOIN, 0x0FF02090))
SITES = frozenset({
    0x0318CFD5, 0x0318D0D4, 0x0318D1D0, 0x0318D2D1, 0x0318D3CF,
    0x0318D4D6, 0x0318D54F, 0x0318D557, 0x0318D5ED,
})


def _inline(start, end, iat):
    # Worker TLS, relinked frame context (+1340), mapped image base,
    # native call, TEST AL / JNZ over INT 41 + UD2, then direct rejoin.
    code = (
        bytes.fromhex("65488b0425580000008b0d") + struct.pack("<i", TLS_INDEX - (start + 15))
        + bytes.fromhex("488b34c84881c640130000488d3d") + struct.pack("<i", -(start + 33))
        + b"\xff\x15" + struct.pack("<i", iat - (start + 39))
        + bytes.fromhex("84c07504cd410f0be9") + struct.pack("<i", end - (start + 52))
    )
    return code.ljust(end - start, b"\x90")


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if base_hash != BASE or stage_hash != STAGE:
        return frozenset()
    for (start, end, iat), digest in zip(BLOCKS, STOCK_DIGESTS, strict=True):
        size = end - start
        if section_at(start) != b".elf0" or section_at(iat) != b".svboot":
            return frozenset()
        stock = rb(start, size)
        if len(stock) != size or hashlib.sha256(stock).hexdigest() != digest:
            return frozenset()
        if rs(start, size) != _inline(start, end, iat):
            return frozenset()
    if section_at(REJOIN) != b".elf0" or not (rb(REJOIN, len(ANCHOR)) == rs(REJOIN, len(ANCHOR)) == ANCHOR):
        return frozenset()
    return SITES
