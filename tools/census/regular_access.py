"""Verify the regular and alternate 0113C130 resource access guards."""
import hashlib
import struct

if __package__:
    from .terrain_indirection import SHIFT
else:
    from terrain_indirection import SHIFT


# Pin the reviewed incoming control flow and the continuations after each call.
BASE = "f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4"
STAGE = "63266225c98ac2550907093e897a50105c55b0508a42e8878634eaef19b89bb7"
ACCESS = 0x0023F890 + SHIFT
# ELF window, original store / range merge / call, staged thunk RVA.
GUARDS = (
    (0x0113CD7C, bytes.fromhex("c68724210100014809c1e8052b10ff"), 0x100949A5),
    (0x0113DA30, bytes.fromhex("c68724210100014809c1e8511e10ff"), 0x10094A81),
)
SITES = frozenset(site + 10 for site, _, _ in GUARDS)


def colorless_rebind(base_hash, stage_hash, rb, rs, section_at):
    """0113D4B7 replaces the phase-three selection through 0113D4BE."""
    at = 0x0113D4B7 + SHIFT
    thunk = 0x10044919
    iat = 0x0FF02178
    resume = 0x0113CF44 + SHIFT
    if base_hash != BASE or stage_hash != STAGE:
        return frozenset()
    if (section_at(at) != b".elf0" or section_at(resume) != b".elf0"
            or section_at(thunk) != b".svtext" or section_at(thunk + 605) != b".svtext"
            or section_at(iat) != b".svboot"):
        return frozenset()
    if (rb(at, 12) != bytes.fromhex("b90100000031f6e87de80a00")
            or rs(at, 12) != b"\xe9" + struct.pack("<i", thunk - at - 5) + b"\x90" * 7
            or rs(resume, 8) != bytes.fromhex("e9791ddc0e909090")):
        return frozenset()
    # The complete thunk includes the register saves, image/r13/r14/3,
    # skylinevice_regular_attachment_state, both restore sequences, failure
    # UD2 and the reload of r13b before jumping to the UI prepass.
    code = rs(thunk, 606)
    if hashlib.sha256(code).hexdigest() != "dbebc79a52a0da9e9074cd767fb66931e3e8520cb1ec0fec7db6cb0fb5451ba7":
        return frozenset()
    return frozenset({0x0113D4BE})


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
