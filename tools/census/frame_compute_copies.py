"""Verify the queued frame copy loop bypass in RunInitialFrameSetup."""
import hashlib
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE


# The empty count still branches to the frame tail. On the nonempty path
# the converter owns the TLS load, so the detour starts at the following LEA.
CUT = 0x0318D69C + SHIFT
REJOIN = 0x0318D894 + SHIFT
SITES = frozenset({0x0318D882})
UNCHANGED = (
    (CUT - 15, bytes.fromhex("0f8401020000")),
    (CUT - 9, bytes.fromhex("e9b82c6a0c90909090")),
    (0x0318D882 + SHIFT, bytes.fromhex("e879d00dfd")),  # bypassed RendererCopyRegion call
    (REJOIN, bytes.fromhex("8b05f256d708b90100")),
)
THUNK = 0x100335FA
SIZE = 595
DIGEST = "edc03f1963bf6951612f8833ebe9e8549284edbc9f7258ca5f6e26f325f404bf"
CALL = 0x100336CB
IAT = 0x0FF03A00
RETURN_JUMP = 0x10033790


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if base_hash != BASE or stage_hash != STAGE:
        return frozenset()
    for at, expected in UNCHANGED:
        if section_at(at) != b".elf0" or not rb(at, len(expected)) == rs(at, len(expected)) == expected:
            return frozenset()
    if (section_at(CUT) != b".elf0" or rb(CUT, 5) != bytes.fromhex("488d44102c")
            or rs(CUT, 5) != b"\xe9" + struct.pack("<i", THUNK - (CUT + 5))):
        return frozenset()
    if (section_at(THUNK) != b".svtext" or section_at(THUNK + SIZE - 1) != b".svtext"
            or section_at(IAT) != b".svboot"):
        return frozenset()
    # Pin both restore paths, including the refusal UD2. Only status 1 may
    # resume the stock frame tail after skylinevice_frame_compute_copies.
    code = rs(THUNK, SIZE)
    if len(code) != SIZE or hashlib.sha256(code).hexdigest() != DIGEST:
        return frozenset()
    if (code[CALL - THUNK:CALL - THUNK + 6] != b"\xff\x15" + struct.pack("<i", IAT - (CALL + 6))
            or code[RETURN_JUMP - THUNK:RETURN_JUMP - THUNK + 5]
            != b"\xe9" + struct.pack("<i", REJOIN - (RETURN_JUMP + 5))):
        return frozenset()
    return SITES
