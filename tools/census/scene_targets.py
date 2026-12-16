"""Verify the scene colour and quarter-size integer target folds in 04236B30."""
import hashlib
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE


SITES = frozenset({0x04236D03, 0x04236D4B, 0x04237DF3, 0x04237E34})
# PE RVAs. Both stock paths construct the backing then release a previous
# reference. Pin the warm branches, native publications and all padding.
COLOR = 0x04236CCA + SHIFT
COLOR_END = 0x04236DAF + SHIFT
COLOR_FAILURE = 0x04239FF1 + SHIFT
COLOR_NULL = 0x04236D50 + SHIFT
QUARTER = 0x04237DC5 + SHIFT
QUARTER_END = 0x04237EA9 + SHIFT
QUARTER_FAILURE = 0x0423A00B + SHIFT
WINDOWS = (
    (COLOR, COLOR_END,
     "9461b946a64a19c7e9e9aa55a92d4365213e47f30b1062d835f58a105fa1c323",
     "0b1061cc1d607ba73a392bcaa84c3ac88cee6e9e288d122a424df58b5b819551"),
    (QUARTER, QUARTER_END,
     "b6a536bd7521640c6f2d2f4fd6e1e3ce5691a0c403c711ab083ed21ee890d9b4",
     "d305c8ffef7a1caf70c7af9e7d0473be34226542f893e41be3a332d717a35f22"),
)
# skylinevice_arena.dll import identities in the pinned staged image.
CALLS = (
    (0x04236CEF + SHIFT, 0x0FF020F0),  # skylinevice_create_startup_scene_color
    (0x04237DE7 + SHIFT, 0x0FF020F8),  # skylinevice_create_startup_scene_target
)
ANCHORS = (
    (COLOR_END, bytes.fromhex("48833de935ce0700488905ea35ce07")),
    (QUARTER_END, bytes.fromhex("664183fd02ba01000000b901000000")),
    # Stock INT 41 resumes with R14 zero. Restore R13 for scene colour
    # and EBX for the quarter target, then rejoin their distinct paths.
    (COLOR_FAILURE, bytes.fromhex("cd414531f64c8bad38feffffe94ecdffff")),
    (QUARTER_FAILURE, bytes.fromhex("cd414531f68b9d64feffffe98edeffff")),
)


def _branch(read, at, opcode, target):
    size = len(opcode) + 4
    return read(at, size) == opcode + struct.pack("<i", target - at - size)


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if (base_hash, stage_hash) != (BASE, STAGE):
        return frozenset()
    for start, end, stock, replacement in WINDOWS:
        if section_at(start) != b".elf0" or section_at(end - 1) != b".elf0":
            return frozenset()
        for read, digest in ((rb, stock), (rs, replacement)):
            data = read(start, end - start)
            if len(data) != end - start or hashlib.sha256(data).hexdigest() != digest:
                return frozenset()
    for at, expected in ANCHORS:
        if (section_at(at) != b".elf0" or section_at(at + len(expected) - 1) != b".elf0"
                or not rb(at, len(expected)) == rs(at, len(expected)) == expected):
            return frozenset()
    for at, iat in CALLS:
        if section_at(iat) != b".svboot" or not _branch(rs, at, b"\xff\x15", iat):
            return frozenset()
    if not (
        _branch(rb, 0x04236D03 + SHIFT, b"\xe8", 0x01BC7E10 + SHIFT)
        and _branch(rb, 0x04236D4B + SHIFT, b"\xe8", 0x00C87990 + SHIFT)
        and _branch(rb, 0x04237DF3 + SHIFT, b"\xe8", 0x01BC7E10 + SHIFT)
        and _branch(rb, 0x04237E34 + SHIFT, b"\xe8", 0x00C87990 + SHIFT)
        and _branch(rs, 0x04236CF8 + SHIFT, b"\x0f\x84", COLOR_FAILURE)
        and _branch(rs, 0x04236D12 + SHIFT, b"\xe9", COLOR_END)
        and _branch(rs, COLOR_FAILURE + 12, b"\xe9", COLOR_NULL)
        # A resumed allocation failure publishes the null colour then traps.
        and rs(COLOR_NULL, 9) == bytes.fromhex("4c89354936ce070f0b")
        # Quarter target status -1 traps at the old constructor call.
        and rs(0x04237DED + SHIFT, 8) == bytes.fromhex("4883f8ff75020f0b")
        and _branch(rs, 0x04237DF8 + SHIFT, b"\x0f\x84", QUARTER_FAILURE)
        and _branch(rs, 0x04237E12 + SHIFT, b"\xe9", QUARTER_END)
        and _branch(rs, QUARTER_FAILURE + 11, b"\xe9", QUARTER_END)
    ):
        return frozenset()
    return SITES
