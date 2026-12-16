"""Lifetime calls inside wider detours. The original CALL byte alone is padding."""
import hashlib
import struct

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE

# Each bridge includes its native return, the guest replay and refusal.
ROOTS = (
    (0x064DFEC6, "488b3d5bda1508e89e587bfa", 0x0FFD1CB8,
     "2f51923232ee765e72aa058d8d9bc172a097f0b3bd711e6fff0f20ffee3b9331"),
    (0x064DFF35, "488b3df4d91508e82f587bfa", 0x0FFD2246,
     "ddb93ff49fa8c2d85a9d6e4145e4256a4796ee72a2e6cb9576c1eba2bf57305d"),
)


WORKER = 0x100F2825
WORKER_SHA = "00e034bfd755b82dd291b959440e5d507189f4c501faa257cfc2156529ea100b"


def reviewed_blocks(base_hash, stage_hash, rb, rs, section_at, root_release):
    if (base_hash, stage_hash) != (BASE, STAGE):
        return {}

    def bridge(rva, size, digest):
        return (section_at(rva) == section_at(rva + size - 1) == b".svtext"
                and hashlib.sha256(rs(rva, size)).hexdigest() == digest)

    def cut(site, original, target):
        size = len(original) // 2
        jump = struct.pack("<Bi", 0xE9, target - site - SHIFT - 5)
        return (rb(site + SHIFT, size) == bytes.fromhex(original)
                and rs(site + SHIFT, size) == jump + bytes([0x90]) * (size - 5))

    blocks = {}
    if root_release:
        blocks[0x064DAA70] = {start + 7 for start, original, target, digest in ROOTS
                              if cut(start, original, target) and bridge(target, 0x330, digest)}

    # Unlink drops the lease first. Replay still calls 03E935A0 with the
    # original return address, so require its owned-storage arm independently.
    if (cut(0x03E93563, "4889dfe835000000", 0x100435B8)
            and bridge(0x100435B8, 0x257, "b79c6104ab03e153c2f5fda282e1a9d419be5f053ed93516a8812fe117fdc96f")
            and bridge(0x100EEE20, 17, "babdd42a41c7e31c023acb3ca38ca42fd47f5db282948636528e277176809b9c")
            and rb(0x03E935AF + SHIFT, 19) == rs(0x03E935AF + SHIFT, 19)
            == bytes.fromhex("488b77184885f674090fb74f10f6c1047501c3")
            and cut(0x03E935C2, "4889f0482b05c4b7520a", 0x100F24FB)
            and bridge(0x100F24FB, 810, "1b259619e177aa70eb9a1e733b1dac676b3560a4b9293068b29751af1f7f8218")):
        blocks[0x03E934C0] = {0x03E93566}
    # 08BBCA15 after join, before the optional companion and mandatory
    # primary destructor. The bridge restores R12/R13 and advances R14 to
    # the original paired zero store. There is no replay into either call.
    if (cut(0x08BBCA15, "498b7e304885ff", WORKER)
            and bridge(WORKER, 48, WORKER_SHA)
            and hashlib.sha256(rb(0x08BBC850 + SHIFT, 0x3F7)).hexdigest() ==
            "97e00f410f659d9f5972ca1b7f739c9ed5b584dca06c6644d5b1db1ad6b25a1e"
            and rb(0x08BBC850 + SHIFT, 0x1C5) == rs(0x08BBC850 + SHIFT, 0x1C5)
            and rb(0x08BBCA1C + SHIFT, 0x22B) == rs(0x08BBCA1C + SHIFT, 0x22B)):
        blocks[0x08BBC850] = {0x08BBCA1E}
    return blocks
