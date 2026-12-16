"""Keyed-only callers of 0386BC10. See live-anykyty/buffer-replay.md.

Full PE pins protect the reviewed control flow. Reproduce the predecessor
check in test_keyed_buffer_paths.py. Never apply this to the zero-key arm.
"""
import hashlib
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE


# Caller, call, MOV EDI site and nonzero immediate in ELF coordinates.
WINDOWS = (
    (0x02993F90, 0x02994039, 0x02994018, 0x00B10028),
    (0x02993F90, 0x029940CD, 0x029940AC, 0x00B10028),
    (0x02993F90, 0x02994150, 0x0299412F, 0x00B10028),
    (0x02996140, 0x02996272, 0x0299624C, 0x00280028),
    (0x0386B700, 0x0386B897, 0x0386B87B, 0x001D001C),
    (0x0386BAF0, 0x0386BBC0, 0x0386BBA7, 0x002E002E),
    (0x0386C1F0, 0x0386C8DF, 0x0386C8BE, 0x00670067),
    (0x041FD000, 0x041FE764, 0x041FE743, 0x004F004F),
    (0x041FD000, 0x041FF9BD, 0x041FF99C, 0x004F0046),
    (0x041FD000, 0x041FFA16, 0x041FF9F5, 0x004F0046),
    (0x041FD000, 0x041FFA6B, 0x041FFA4A, 0x004F0046),
    (0x041FD000, 0x041FFAC0, 0x041FFA9F, 0x004F0046),
    (0x041FD000, 0x041FFB15, 0x041FFAF4, 0x004F0046),
    (0x041FD000, 0x041FFB6A, 0x041FFB49, 0x004F0046),
    (0x041FD000, 0x04200189, 0x04200166, 0x0077002A),
    (0x04248F00, 0x0424AA99, 0x0424AA78, 0x00490047),
    (0x04248F00, 0x0424ABED, 0x0424ABCC, 0x00490047),
    (0x04248F00, 0x0424AC5D, 0x0424AC3C, 0x00490047),
    (0x04248F00, 0x0424ACCD, 0x0424ACAC, 0x00470047),
    (0x04248F00, 0x0424ADA1, 0x0424AD7D, 0x00490046),
    (0x04248F00, 0x0424AE00, 0x0424ADDC, 0x00490046),
    (0x04248F00, 0x0424AE5F, 0x0424AE3B, 0x00490046),
    (0x04248F00, 0x0424AEBE, 0x0424AE9A, 0x00490046),
    (0x04248F00, 0x0424AF1D, 0x0424AEF9, 0x00490046),
    (0x04248F00, 0x0424AF7C, 0x0424AF58, 0x00490046),
    (0x04248F00, 0x0424AFDB, 0x0424AFB7, 0x00490046),
    (0x04248F00, 0x0424B09F, 0x0424B07B, 0x00460046),
    (0x04248F00, 0x0424B0FE, 0x0424B0DA, 0x00460046),
    (0x04248F00, 0x0424B15D, 0x0424B139, 0x00460046),
    (0x04248F00, 0x0424B1BC, 0x0424B198, 0x00460046),
    (0x04248F00, 0x0424B229, 0x0424B208, 0x00460046),
    (0x04248F00, 0x0424B290, 0x0424B26C, 0x00460046),
    (0x04248F00, 0x0424B2F9, 0x0424B2D8, 0x006F0046),
    (0x04248F00, 0x0424B369, 0x0424B348, 0x00480046),
    (0x04248F00, 0x0424B3A1, 0x0424B37D, 0x00480048),
    (0x04248F00, 0x0424B432, 0x0424B40E, 0x00480046),
    (0x04248F00, 0x0424B4A2, 0x0424B481, 0x00480047),
    (0x04248F00, 0x0424B504, 0x0424B4E0, 0x00480047),
    (0x04248F00, 0x0424B728, 0x0424B707, 0x00480048),
    (0x04248F00, 0x0424B78E, 0x0424B76A, 0x00480046),
    (0x04248F00, 0x0424B7F0, 0x0424B7CC, 0x00480046),
    (0x04248F00, 0x0424B856, 0x0424B832, 0x00480046),
    (0x04248F00, 0x0424B8B8, 0x0424B894, 0x00480046),
    (0x04248F00, 0x0424B92B, 0x0424B90A, 0x00490049),
    (0x04248F00, 0x0424BB28, 0x0424BB07, 0x00490049),
    (0x04248F00, 0x0424BB8B, 0x0424BB6A, 0x00480048),
    (0x04248F00, 0x0424BD85, 0x0424BD64, 0x00480048),
    (0x04248F00, 0x0424BDE8, 0x0424BDC4, 0x00480046),
    (0x04248F00, 0x0424BE47, 0x0424BE23, 0x00480046),
    (0x04248F00, 0x0424BEA9, 0x0424BE85, 0x00490046),
    (0x04248F00, 0x0424BF0B, 0x0424BEE7, 0x00490046),
    (0x04248F00, 0x0424BF6D, 0x0424BF49, 0x00490046),
    (0x04248F00, 0x0424BFCF, 0x0424BFAB, 0x00490046),
    (0x04248F00, 0x0424C031, 0x0424C00D, 0x00490046),
    (0x04248F00, 0x0424C09B, 0x0424C07A, 0x00480047),
    (0x04248F00, 0x0424C0FC, 0x0424C0D8, 0x00460046),
    (0x04248F00, 0x0424C15D, 0x0424C139, 0x00460046),
    (0x04248F00, 0x0424C1BE, 0x0424C19A, 0x00460046),
    (0x04248F00, 0x0424C21F, 0x0424C1FB, 0x00460046),
    (0x04248F00, 0x0424C28A, 0x0424C269, 0x00460046),
    (0x04248F00, 0x0424C2F1, 0x0424C2CD, 0x00460046),
    (0x05B98F70, 0x05B9913C, 0x05B99111, 0x00340003),
    (0x05B98F70, 0x05B991EB, 0x05B991C0, 0x00360003),
    (0x062FEDB0, 0x062FF80B, 0x062FF7EA, 0x00490046),
    (0x062FEDB0, 0x062FF87C, 0x062FF851, 0x00490046),
    (0x062FEDB0, 0x062FFBFC, 0x062FFBD8, 0x004A0046),
    (0x062FEDB0, 0x06300EA8, 0x06300E84, 0x00490046),
    (0x062FEDB0, 0x06300F11, 0x06300EED, 0x004A0049),
    (0x062FEDB0, 0x06301047, 0x06301023, 0x00490046),
    (0x062FEDB0, 0x063010A9, 0x06301085, 0x00490046),
    (0x062FEDB0, 0x06301101, 0x063010DD, 0x00490046),
    (0x062FEDB0, 0x0630115D, 0x0630113C, 0x00490046),
    (0x062FEDB0, 0x06301225, 0x06301204, 0x004A0046),
    (0x062FEDB0, 0x06301475, 0x06301451, 0x00490046),
    (0x062FEDB0, 0x0630154C, 0x06301528, 0x00490046),
    (0x062FEDB0, 0x063017BA, 0x06301799, 0x00490049),
    (0x062FEDB0, 0x06301816, 0x063017F5, 0x00490046),
    (0x063263F0, 0x063292F4, 0x063292D0, 0x004B004B),
    (0x063EF5E0, 0x063EF7C3, 0x063EF7A5, 0x00450029),
    (0x063EF5E0, 0x063EF82A, 0x063EF809, 0x006F0029),
    (0x063EF5E0, 0x063EF930, 0x063EF912, 0x00450029),
    (0x063EF5E0, 0x063EF98B, 0x063EF96A, 0x006F0029),
    (0x063EF5E0, 0x063F01D7, 0x063F01B4, 0x00480029),
    (0x0643E0C0, 0x0643E250, 0x0643E22F, 0x00230022),
)

# XOR R15D and SETE R15B select 0 or 1. Both row 180 calls preserve R15,
# so the LEA at 041FE6C5 supplies 004F0046 or 004F004F to this call only.
COMPUTED_START = 0x041FE603
COMPUTED_SITE = 0x041FE703
COMPUTED_BASE = "d5b46d58c725bf1e3424f160cbd9591063fcdb1d2fbf59c59537680dc2d14bfc"
COMPUTED_STAGE = "4d6b606bb166032b63e9292265e3bed87e59a2c4afc60d6404954409856ea67f"

# PE RVAs. Include both returns into stock, the prior storage selector,
# registry allocation and all three refusal paths through their UD2.
BRIDGES = (
    (0x100B5319, 0x336, "398383c7dc7daacd4d3c0c463a1c4df24c1f6b002635dd5206445b770b9fcce5"),
    (0x1000998F, 0x327, "d8298a6f7704cc18a09d23aed6c183cbba91f7d17fc225301436d6884fff825a"),
    (0x10003F54, 0x31F, "40c8ea6068e7d183c71ab31ad68b4c23eb1e13d0c23b82120c3492a99f1bd1dc"),
)


def reviewed_sites(base_hash, stage_hash, rb, rs, section_at):
    if (base_hash, stage_hash) != (BASE, STAGE):
        return frozenset()
    for start, size, digest in BRIDGES:
        if (section_at(start) != b".svtext" or section_at(start + size - 1) != b".svtext"
                or hashlib.sha256(rs(start, size)).hexdigest() != digest):
            return frozenset()
    entry = 0x0386BC10 + SHIFT
    if (hashlib.sha256(rb(entry, 0x442)).hexdigest() !=
            "5f249c026559ea0e8e1ebb257159dc0626e8958554e84d60ccc10495ab49487c"
            or hashlib.sha256(rs(entry, 0x442)).hexdigest() !=
            "d653d3a19fd5a88c642580b4e0cd2b4606bf4f0619335f2d1f45493143f08b39"
            or rs(0x01BCB3A0 + SHIFT, 6) != bytes.fromhex("e9af8b420e90")):
        return frozenset()
    sites = set()
    for _, site, start, key in WINDOWS:
        size = site + 5 - start
        window = rb(start + SHIFT, size)
        if (key and len(window) == size and window == rs(start + SHIFT, size)
                and window[:5] == struct.pack("<BI", 0xBF, key)
                and window[-5:] == struct.pack("<Bi", 0xE8, 0x0386BC10 - site - 5)):
            sites.add(site)
    size = COMPUTED_SITE + 5 - COMPUTED_START
    if (hashlib.sha256(rb(COMPUTED_START + SHIFT, size)).hexdigest() == COMPUTED_BASE
            and hashlib.sha256(rs(COMPUTED_START + SHIFT, size)).hexdigest() == COMPUTED_STAGE):
        sites.add(COMPUTED_SITE)
        # RBX is the aligned stack base. Both arms rejoin without altering
        # the saved key at +10. Include the reload and second call.
        saved = 0x041FE6E3 + SHIFT
        size = 0x041FE8A8 - 0x041FE6E3
        if (hashlib.sha256(rb(saved, size)).hexdigest() ==
                "c38db944516ae0c1daaafad71596cbb2187c61bdfb68d6615c2ef1aec41bd06c"
                and hashlib.sha256(rs(saved, size)).hexdigest() ==
                "1c0abb9f89e70c37218df80c941f707b8683790eea9d39689fb1686a8aa5c544"):
            sites.add(0x041FE8A3)
    sites.update(forwarded_keys(rb, rs))
    # Both original and staged graphs initialize the same three nonzero
    # low dwords per column before either loop. See test_denoising_keys.
    if all(hashlib.sha256(read(SR_ENTRY + SHIFT, 0x06328F68 - SR_ENTRY)).hexdigest()
           == "55e2ccaebcbf613145cc0943a8325e5656719de5b0db2018786056a9bc5ff0b5"
           for read in (rb, rs)):
        sites.update(SR_SITES)
    if all(water_key_installed(read) for read in (rb, rs)):
        sites.add(0x062C7AAC)
    return frozenset(sites)


def water_key_installed(read):
    """Both water objects have pass key 00430042 after title startup.

    Pin the descending constructor list through the initializer, both
    writers and the direct calls. See test_water_buffer_key.py.
    """
    for start, end, digest in (
        (0x45, 0x6B, "ed0a89f029f7f62079ac86d01e5b67daf4b48945c474d458cee104a8dbc4920f"),
        (0x0A3EBC40, 0x0A3ED968, "40c673d9f0a407cb016db49e97b4e77c73470c51b54e33d6202e1bab143aa80f"),
        (0x06486730, 0x06489633, "484e910949b3473e2203463c07e601d9274586012d23507ffa7df481c7e37e5b"),
        (0x040D2DD0, 0x040D2E89, "8d36e0aee0d7ad8b0798f6e3818a0f2e6ab40295b92981c7beb05bf9e70cefba"),
        (0x0650DA33, 0x0650DA76, "3c351009cbe340ca54eb27248521dc30efff3aa8edfe432b2e374d0b74ee32f2"),
        (0x062C7830, 0x062C7AB1, "95f6ab690f2e27d5f77c174b52ef59df0211d8569c1bdbd62cd067ebca73b6e7"),
    ):
        if hashlib.sha256(read(start + SHIFT, end - start)).hexdigest() != digest:
            return False
    return True


SR_ENTRY = 0x063263F0
# Call -> pass table column relative to the aligned RBX stack base.
SR_SITES = {
    0x06326F68: 0x200,
    0x0632755E: 0x100,
    0x063276DD: 0x1C0,
    0x06327757: 0x120,
    0x063277CE: 0x120,
    0x06328A13: 0x140,
    0x06328A88: 0x140,
    0x06328AF4: 0x140,
    0x06328B56: 0x140,
    0x06328BB8: 0x140,
    0x06328C34: 0x140,
}


def caller_sites():
    for site in SR_SITES:
        yield SR_ENTRY, site
    for caller, site, _, _ in WINDOWS:
        yield caller, site
    yield 0x041FD000, COMPUTED_SITE
    yield 0x041FD000, 0x041FE8A3
    yield 0x0386E620, 0x0386E670
    yield 0x0386E620, 0x0386E6C9
    yield 0x040B98F0, 0x040B9A21
    yield 0x040B98F0, 0x040B9BD7
    yield 0x062C7830, 0x062C7AAC


def forwarded_keys(rb, rs):
    """Pinned direct caller sets and preserved arguments, see buffer-replay.md."""
    def matches(read, start, end, digest):
        return hashlib.sha256(read(start + SHIFT, end - start)).hexdigest() == digest

    # All four callers of 0386E620 load ESI before the call or tail jump.
    # The helper forwards RSI directly, then the saved R14 on the optional arm.
    if all(matches(read, 0x0386E5A0, 0x0386E6CE,
                   "6756b8dbc9f25c643848fbee30139a2d5247991eb0ea3d4d4ab946e8f446584e")
           for read in (rb, rs)):
        yield 0x0386E670
        yield 0x0386E6C9

    # Both hair keys have ECX as their low half. Include both installed
    # extent-bank wrappers because they can tail back into the original helper.
    if not all(matches(read, 0x040B98BC, 0x040B9CDE,
                       "b3dce43c67827d4ca7622250cf77e1c3191fe29407198e5fd18448db9f8fab05")
               for read in (rb, rs)):
        return
    for start, end, base, installed in (
        (0x0647E357, 0x0647E37B,
         "b44c3bf1d5baa6ece6a67b8bb8d8679f130850879a48691585e447389a5fdfcd",
         "d06f30db56be80f96dedf47b7f4d61d10b58b262bf13c774464d42be9c4218ad"),
        (0x0647E94B, 0x0647E968,
         "3d7fc5f50af836dc4cf085d88b640ee8c915350a84ae051b6c28782e1ed716e4",
         "afc6f46b19a6290bab7be614c2060c124f37057c721474ad14c643b172339297"),
    ):
        if not matches(rb, start, end, base) or not matches(rs, start, end, installed):
            return
    if matches(rs, 0x0FF5553D, 0x0FF55BD6,
               "edce7892e17b5717e60ae7cb671bab8a04b3a7476f5f2b29c20c7861fe1b1857"):
        yield 0x040B9A21
        yield 0x040B9BD7
