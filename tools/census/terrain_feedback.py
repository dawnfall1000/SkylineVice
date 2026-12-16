"""Verify the reviewed terrain feedback cut in 0354A0F0."""

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE

# The whole-function CFG loses four inline calls and three cold rollover
# calls. No page refusal or indirection site belongs to this feedback cut.
SITES = frozenset({
    0x0354A781, 0x0354AB6F, 0x0354AE19, 0x0354B0D2,
    0x0354F17F, 0x0354F191, 0x0354F1A3,
})
ENTRY = 0x0354A3AF + SHIFT
REJOIN = 0x0354B0D7 + SHIFT
THUNK = 0x100B2D9D
STOCK = bytes.fromhex("48833d09f9e90600")
JUMP = bytes.fromhex("e9e989b50c909090")
BODY = bytes.fromhex(
    "488d3d5cd2f4ef"  # lea rdi, [PE base]
    "ff15e60ce5ff"    # call [IAT RVA 0FF03A90]
    "85c00f8505000000"  # test eax, eax; jne ud2
    "e920834af30f0b"  # jmp 0354B0D7; ud2
)
ANCHOR = bytes.fromhex("8b058711e20885c00f")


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
