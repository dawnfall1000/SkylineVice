"""Verify the temporary camera activation and restoration in 01959330."""
import hashlib
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE


SITES = frozenset({0x019593C4, 0x019595D5})
# PE RVAs. Both stock paths select the camera through 00136AE0.
SELECT = 0x00136AE0 + SHIFT
ACTIVATE = 0x01959359 + SHIFT
REJOIN = 0x019593C9 + SHIFT
TAIL = 0x019595D5 + SHIFT
RESTORE = 0x06F64E40 + SHIFT
IAT = 0x0FF020A8  # skylinevice_activate_post_primary_camera
ANCHOR = bytes.fromhex("803ddc26e60c014889c30f8426020000")

# The operation 1 replacement starts on a converted TLS jump. Operation 3
# uses a code cave in .elf0. Pin both complete spans, including the -1
# refusal branches (INT 41, UD2), stack restoration, RET and padding.
WINDOWS = (
    (ACTIVATE, REJOIN,
     "698ccc953e4a4939a078a7d5f3b422403d54d320e29cf05778ed038134a2d6c6",
     "9d2b0a476d236e96ec78ef347ea385f352f3456211e12a0eba70c717971f02cd"),
    (RESTORE, 0x06F64EA0 + SHIFT,
     "4c6bb17a381024def78d9237c4ef8f99b64403c8a48aecf06cfc44db23db793a",
     "170c47a6fc89f5c65904299af0ab4f146cd44857c1b668fa7364134344abdd49"),
)


def _branch(read, at, opcode, target):
    size = len(opcode) + 4
    return read(at, size) == opcode + struct.pack("<i", target - at - size)


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if (base_hash, stage_hash) != (BASE, STAGE) or section_at(IAT) != b".svboot":
        return frozenset()
    for start, end, stock, replacement in WINDOWS:
        if section_at(start) != b".elf0" or section_at(end - 1) != b".elf0":
            return frozenset()
        for read, digest in ((rb, stock), (rs, replacement)):
            data = read(start, end - start)
            if len(data) != end - start or hashlib.sha256(data).hexdigest() != digest:
                return frozenset()
    if not (
        section_at(REJOIN) == section_at(TAIL) == b".elf0"
        and rb(REJOIN, len(ANCHOR)) == rs(REJOIN, len(ANCHOR)) == ANCHOR
        and _branch(rb, 0x019593C4 + SHIFT, b"\xe8", SELECT)
        and _branch(rb, TAIL, b"\xe9", SELECT)
        and _branch(rs, 0x01959390 + SHIFT, b"\xff\x15", IAT)
        and _branch(rs, 0x019593A0 + SHIFT, b"\xe9", REJOIN)
        and _branch(rs, TAIL, b"\xe9", RESTORE)
        and _branch(rs, 0x06F64E74 + SHIFT, b"\xff\x15", IAT)
    ):
        return frozenset()
    return SITES
