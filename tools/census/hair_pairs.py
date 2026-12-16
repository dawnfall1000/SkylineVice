"""Verify the two relocated compute-item pairs in hair callback 06F684C0."""
import hashlib
import struct

if __package__:
    from . import boundary_coverage as bc
else:
    import boundary_coverage as bc

# These pins cover the reviewed control flow into the windows and the IAT
# identities. Changing another census proof must not silently move these pins.
BASE = "f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4"
STAGE = "e135fca06af4e2626c09813e19804a2d6666f077d08e16fc6efd2db591c5df9f"

# ELF entry, image-base LEA, native item export IAT RVA (bind then dispatch).
CALLEES = (
    (0x085425C0, "488d35", 0x0FF03B10),
    (0x08542770, "4c8d0d", 0x0FF03B00),
)

# ELF window, stock bytes, CPU rejoin anchor. Both end with the second call.
PAIRS = (
    (0x06F6D5CC, bytes.fromhex("4889dfe8ec4f5d010fb653304889dfbe01000000b9020000004531c0e883515d01"),
     bytes.fromhex("c6058c65200600")),
    (0x06F6EBC7, bytes.fromhex("4889dfe8f1395d010fb653304889dfbe01000000b90300000041b801000000e8853b5d01"),
     bytes.fromhex("e96debffff")),
)

# Invariant register, flags, MXCSR and YMM save/restore blocks of _Thunk.
SAVE = "08a32c12863a3e6942084ac54086f3800cff592c70d55ac1f944fdc0875db90e"
RESTORE = "68bc50c1a4ffa2009eeec771318a22bd2a3cb0941ecca6d58125313ed0a2d611"


def _thunk(site, stock, size, rb, rs, section_at):
    at = site + bc.SHIFT
    data = rs(at, len(stock))
    if (rb(at, len(stock)) != stock or len(data) != len(stock)
            or data[0] != 0xE9 or data[5:] != b"\x90" * (len(stock) - 5)):
        return None
    start = at + 5 + struct.unpack_from("<i", data, 1)[0]
    if section_at(start) != b".svtext" or section_at(start + size - 1) != b".svtext":
        return None
    code = rs(start, size)
    if len(code) != size:
        return None
    return start, code


def _target(start, code, end):
    return start + end + struct.unpack_from("<i", code, end - 4)[0]


def _runner(site, stock, anchor, rb, rs, section_at):
    rejoin = site + bc.SHIFT + len(stock)
    if not rb(rejoin, len(anchor)) == rs(rejoin, len(anchor)) == anchor:
        return False
    # runner_thunk in installers/sched/attach_ps5_hair_compute_items.py.
    # Check through the rejoin jump. The reject stub after it is unreachable.
    tail = 410 + len(stock)
    thunk = _thunk(site, stock, tail + 418, rb, rs, section_at)
    if thunk is None:
        return False
    start, code = thunk
    # Save, enter(image, first call VA), keep token in saved RAX, restore,
    # then push the token twice to preserve stack alignment across the pair.
    if not (
        hashlib.sha256(code[:193]).hexdigest() == SAVE
        and code[193:196] == bytes.fromhex("488d3d") and _target(start, code, 200) == 0
        and code[200:205] == b"\xbe" + struct.pack("<I", site + 3)
        and code[205:210] == bytes.fromhex("c5f877ff15")
        and _target(start, code, 214) == 0x0FF03B60
        and code[214:226] == bytes.fromhex("4c8b9c240002000049894340")
        and hashlib.sha256(code[226:408]).hexdigest() == RESTORE
        and code[408:410] == b"\x50\x50"
    ):
        return False
    # Only the two rel32 operands may change in the replayed instructions.
    replay = bytearray(code[410:tail])
    for offset, (callee, _, _) in zip((3, len(stock) - 5), CALLEES):
        end = offset + 5
        if (_target(site, stock, end) != callee
                or _target(start + 410, replay, end) != callee + bc.SHIFT):
            return False
        replay[offset + 1:end] = stock[offset + 1:end]
    # Save, reload the token, skip exit only for zero, restore, drop both
    # stack slots and branch to the original continuation.
    return (
        replay == stock
        and code[tail:tail + 193] == code[:193]
        and code[tail + 193:tail + 222] == bytes.fromhex(
            "4c8b9c2400020000498bbbd00000004885ff0f8409000000c5f877ff15")
        and _target(start, code, tail + 226) == 0x0FF03B68
        and code[tail + 226:tail + 408] == code[226:408]
        and code[tail + 408:tail + 414] == bytes.fromhex("488d642410e9")
        and _target(start, code, tail + 418) == rejoin
    )


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at, cuts):
    """Return original ELF call sites only when the complete proof holds."""
    if base_hash != BASE or stage_hash != STAGE:
        return frozenset()
    for entry, lea, iat in CALLEES:
        if not bc.whole_entry_installed(entry, cuts, rb, rs):
            return frozenset()
        thunk = _thunk(entry, bytes.fromhex("554889e54157"), 29, rb, rs, section_at)
        if thunk is None:
            return frozenset()
        start, code = thunk
        if not (
            code[:3] == bytes.fromhex(lea) and _target(start, code, 7) == 0
            and code[7:13] == bytes.fromhex("4883ec08ff15")
            and _target(start, code, 17) == iat
            and code[17:] == bytes.fromhex("4883c40883f80275020f0bc3")
        ):
            return frozenset()
    sites = set()
    for site, stock, anchor in PAIRS:
        if not _runner(site, stock, anchor, rb, rs, section_at):
            return frozenset()
        sites.update((site + 3, site + len(stock) - 5))
    return frozenset(sites)
