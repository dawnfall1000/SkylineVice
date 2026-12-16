"""First scheduler callback, including the camera call into an inline code cave."""
import hashlib
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE

# 06F64C5D..06F651DF contains four replacements and the camera bridge.
# The E8 at 06F64D78 remains a call but its target is in .elf0, not .svtext.
PRIMARY = 0x06F64C5D + SHIFT
SECOND = 0x06F651DF + SHIFT
MODE = 0x06F651E4 + SHIFT
TAIL = 0x06F6520C + SHIFT
SITES = frozenset({0x06F64CC0, 0x06F64CD1, 0x06F64CF7, 0x06F64D78, 0x06F651DA, 0x06F65207})
WINDOWS = (
    (PRIMARY, SECOND,
     "39e6a365754a54c3044f09ff92272d91387df8d40004eda527a074637e99f83d",
     "a0b1f9d70abdc5cdfa8e8f478b3d61bbd5742c5c2725ec30a964609dfd6b2c2f"),
    (MODE, TAIL,
     "9b00b2862d2049cbf59bb1e4fbbef13352c20470e58dc5f4f8d10b57943469c3",
     "11e6190353d7326d743684df2bda49e3eaad1412d7ba5de6c7024cd78150197c"),
)
# PE RVAs of each IAT call and its reviewed skylinevice_arena.dll slot.
CALLS = (
    (0x06F74C64, 0x0FF02098),  # prepare_startup_primary
    (0x06F74D1D, 0x0FF020A0),  # select_post_primary_camera
    (0x06F74CB4, 0x0FF020A8),  # activate_post_primary_camera
    (0x06F74D9E, 0x0FF020B0),  # apply_post_camera_defaults
    (0x06F751EB, 0x0FF020B8),  # set_first_frame_mode
)


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if (base_hash, stage_hash) != (BASE, STAGE):
        return frozenset()
    for start, end, stock, replacement in WINDOWS:
        if (section_at(start) != b".elf0" or section_at(end) != b".elf0"
                or hashlib.sha256(rb(start, end - start)).hexdigest() != stock
                or hashlib.sha256(rs(start, end - start)).hexdigest() != replacement):
            return frozenset()
    for at, iat in CALLS:
        if section_at(iat) != b".svboot" or rs(at, 6) != b"\xff\x15" + struct.pack("<i", iat - at - 6):
            return frozenset()
    for at, anchor in ((SECOND, "e84c419ffa"), (TAIL, "8a05ee42040484c0")):
        expected = bytes.fromhex(anchor)
        if not rb(at, len(expected)) == rs(at, len(expected)) == expected:
            return frozenset()
    return SITES
