"""Verify the reviewed mode-15 rectangle prepass cut in 0113C130."""

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE

# Replacing only the 0113CF44 edge with 0113D10C in the original CFG
# removes exactly these ELF calls. The PE readers take RVAs.
SITES = frozenset({0x0113CFD5, 0x0113D097, 0x0113D107})
ENTRY = 0x0113CF44 + SHIFT
REJOIN = 0x0113D10C + SHIFT
THUNK = 0x0FF0ECC2
STOCK = bytes.fromhex("48833d74cd2a0900")
JUMP = bytes.fromhex("e9791ddc0e909090")
BODY = bytes.fromhex(
    "488db570ffffff488b9560ffffff4c89f14d89f8"  # rectangle arguments
    "488d3d23130ff0"  # lea rdi, [PE base]
    "ff159d34ffff"  # skylinevice_record_regular_ui_prepass via IAT 0FF02180
    "84c075020f0b"  # test al, al and trap on refusal
    "e91ee423f1"  # jmp 0113D10C
)
ANCHOR = bytes.fromhex("488dbd70ffffff")


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    """Require the exact audited images, detour and stock continuation."""
    if (
        base_hash == BASE
        and stage_hash == STAGE
        and rb(ENTRY, len(STOCK)) == STOCK
        and rs(ENTRY, len(JUMP)) == JUMP
        and section_at(THUNK) == b".svtext"
        and rs(THUNK, len(BODY)) == BODY
        and rb(REJOIN, len(ANCHOR)) == rs(REJOIN, len(ANCHOR)) == ANCHOR
    ):
        return SITES
    return frozenset()
