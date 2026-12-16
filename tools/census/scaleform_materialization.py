"""Pinned native-only materialization routes. See F16 section 1.4."""
import struct

if __package__:
    from .terrain_indirection import BASE, STAGE, SHIFT
else:
    from terrain_indirection import BASE, STAGE, SHIFT

# ELF VA -> original first five bytes and audited PE thunk RVA.
CUTS = {
    0x01A1B2B7: ("e8b4dd5407", 0x10069C6C),
    0x01BC7E10: ("554889e541", 0x100048B5),
    0x01BCBCD8: ("4155415453", 0x10004592),
    0x01BC71C0: ("554889e541", 0x10004273),
    0x01A1A0F0: ("554889e541", 0x1000BCC7),
    0x01A1BE06: ("ff90b80000", 0x1000AE9F),
    0x01A1C5B2: ("e8790c92ff", 0x1000A498),
    0x01A1C7D4: ("488b15cdd7", 0x1000A897),
    0x01A1C4AC: ("663d00040f", 0x1000AADE),
    0x0050A590: ("554889e553", 0x1000BA6D),
    0x01A1C6FB: ("48894c1010", 0x1000B1C5),
}


def reviewed(base_hash, stage_hash, rb, rs, section_at):
    # Pin the complete graph including IAT, TLS conversion and cold branches.
    if (base_hash, stage_hash) != (BASE, STAGE):
        return False
    for site, (original, target) in CUTS.items():
        at = site + SHIFT
        if (rb(at, 5) != bytes.fromhex(original)
                or rs(at, 5) != b"\xe9" + struct.pack("<i", target - at - 5)
                or section_at(target) != b".svtext" or not rs(target, 1)):
            return False
    # The sole stock device initializer call is replaced. Its GPU-label
    # publication would enable packet replay in the shared sync bridge.
    device = 0x0854399C + SHIFT
    return (rb(device, 5) == bytes.fromhex("e8ff42fdff")
            and rs(device, 5) == bytes.fromhex("e86287c3fb")
            and rs(0x0417C103 + SHIFT, 17) == bytes.fromhex("488d3d66f8630a488b75d8ff25645ed70b")
            and rs(0x10069D35, 26) == bytes.fromhex(
                "488d3dc462f9efba01000000b9b7b2a101c5f877ff155999e9ff"))
