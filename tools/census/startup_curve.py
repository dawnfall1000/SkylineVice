"""Verify the easing curve image handoff inside the 26-row sample loop."""
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE


START = 0x0408F826 + SHIFT
STOCK = bytes.fromhex("42ffb4e308020000488d8540ffffff50e895c4b3fd4883c4104a8984e308020000")
NEXT = START + len(STOCK)
LOOP = bytes.fromhex("49ffc44983fc1a0f8502ffffff")
THUNK = 0x0FF0F09D
PUBLISH = 0x0FF021D0  # skylinevice_publish_startup_curve
JUMP = (b"\xe9" + struct.pack("<i", THUNK - START - 5)).ljust(len(STOCK), b"\x90")
# Owner, row, description, samples, clear value and previous image. Only
# success returns to inc r12 / cmp r12,26. Failure traps before advancing.
CODE = (
    bytes.fromhex("4889df4c89e6488d950affffff488d8d18ffffff4c8d8540ffffff4e8b8ce308020000ff15")
    + struct.pack("<i", PUBLISH - THUNK - 41)
    + bytes.fromhex("84c075020f0be9") + struct.pack("<i", NEXT - THUNK - 52)
)


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if (base_hash == BASE and stage_hash == STAGE
            and section_at(START) == section_at(NEXT) == b".elf0"
            and section_at(THUNK) == b".svtext" and section_at(PUBLISH) == b".svboot"
            and rb(START, len(STOCK)) == STOCK and rs(START, len(STOCK)) == JUMP
            and rs(THUNK, len(CODE)) == CODE
            and rb(NEXT, len(LOOP)) == rs(NEXT, len(LOOP)) == LOOP):
        return frozenset({0x0408F836})
    return frozenset()
