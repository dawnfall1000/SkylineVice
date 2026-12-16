"""Verify the I+E cut of 0354A0F0 against the staged terrain VT installer."""
import struct

SHIFT = 0x10000
ENTRY = 0x0354D2FD + SHIFT
REJOIN = 0x0354E68B + SHIFT
STOCK = bytes.fromhex("be36000000")
ANCHOR = bytes.fromhex("488b03483b45d0")

# The side entrance at 0354D1FF and the cold rollover loops make a simple
# interval test unsound. Keep the entire audited CFG (including the P+C
# detour, TLS shims and IAT) pinned until a new image has been reviewed.
BASE = "f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4"
STAGE = "20748a117c3e9201e86edcc9e99fbc362f65916733cc2216e7379b60d72127a0"
SITES = frozenset({
    0x0354D375, 0x0354D43F, 0x0354D615, 0x0354D7CD, 0x0354D83D, 0x0354D997,
    0x0354DB7B, 0x0354DE05, 0x0354DFAD, 0x0354E03B, 0x0354E066, 0x0354E091,
    0x0354E17F, 0x0354E2CD, 0x0354E388, 0x0354E54F, 0x0354F1D1, 0x0354F200,
})


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if base_hash != BASE or stage_hash != STAGE:
        return frozenset()
    # skylinevice_arena.dll!skylinevice_terrain_vt_indirection in STAGE
    return SITES if installed(rb, rs, section_at) == 0x0FF03AA0 else frozenset()


def installed(rb, rs, section_at):
    """Return the indirect call's IAT RVA for the caller to check by name."""
    if rb(ENTRY, 5) != STOCK:
        return None
    jump = rs(ENTRY, 5)
    if len(jump) != 5 or jump[0] != 0xE9:
        return None
    start = ENTRY + 5 + struct.unpack_from("<i", jump, 1)[0]
    if section_at(start) != b".svtext":
        return None
    # The PE reader only returns a complete span within one raw section.
    code = rs(start, 52)
    if len(code) != 52:
        return None

    def relative(end):
        return start + end + struct.unpack_from("<i", code, end - 4)[0]

    # Reissue the rotating-frame row bind, pass the PE base to the native
    # indirection operation, trap on failure, then restore the stack guard.
    if not (
        code[:13] == bytes.fromhex("488bb8d8ffffffbe36000000e8")
        and relative(17) == 0x01208090 + SHIFT
        and code[17:20] == b"\x48\x8d\x3d"
        and relative(24) == 0
        and code[24:26] == b"\xff\x15"
        and code[30:38] == bytes.fromhex("85c00f850c000000")
        and code[38:41] == b"\x48\x8b\x1d"
        and relative(45) == 0x0A3E9FA8 + SHIFT
        and code[45] == 0xE9
        and relative(50) == REJOIN
        and code[50:] == b"\x0f\x0b"
        and rb(REJOIN, len(ANCHOR)) == rs(REJOIN, len(ANCHOR)) == ANCHOR
    ):
        return None
    iat = relative(30)
    return iat if 0 < iat <= 0xFFFF_FFF8 else None
