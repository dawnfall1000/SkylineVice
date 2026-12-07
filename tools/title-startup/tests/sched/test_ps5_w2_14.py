"""w2-14: pin stock edges and the shared cuts that serve them, not caller detours.

Usage: py -3.12 -B test_ps5_w2_14.py <retail ELF> <composed retail PE>
Read-only checks; never maps or executes either image. This is a byte preflight,
not proof that the title took a branch or submitted work.
"""

import argparse
import mmap
from pathlib import Path
import struct

import pefile

SHIFT = 0x10000
# w2-14: sink, original return words (the CALL is at ret - 5), native route.
SERVED = (
    (0x011F7180, (0x0195AA97, 0x0195AB52), "rollover"),
    (0x0135DB40, (0x025D377C, 0x025D37A6, 0x025D37CD), "raw-ring"),
    (0x02C16D50, (0x02C17897,), "count-store"),
    (0x014C9990, (0x03305309,), "structured"),
    (0x01BC9780, (0x0386E355, 0x0394BE97), "keyed-sampled"),
    (0x01BC6540, (0x0394BCC3, 0x0394BD76), "color-root"),
    (0x01BC9780, (0x0394BD24, 0x0394BDD7), "color-sampled"),
    (0x0386A690, (0x040C3B71, 0x040C3BD2, 0x040C3C87, 0x040C3D3C,
                  0x040C3DF1, 0x040C3EA3), "a9-aa"),
    (0x01BC9780, (0x040C3C2C, 0x040C3CE1, 0x040C3D96, 0x040C3E4B,
                  0x040C3EF4), "a9-aa"),
    (0x01BCBAB0, (0x0629EF58,), "inline-retire"),
    (0x08521AA0, (0x0629EFA0,), "deferred-retire"),
)
# Each cut below must differ from the original ELF AND have the right transfer
# opcode. 0135DC79 is a replacement CALL, not an entry JMP.
CUTS = {
    "rollover": (0x011F7180,),
    "raw-ring": (0x025D58D0, 0x0135DB40, 0x0135DC79),
    "count-store": (0x02C1F56E, 0x002F2630),
    "structured": (0x014C9BB4, 0x002F272C),
    "keyed-sampled": (0x0386A690, 0x01BC9780, 0x0852FEF2),
    "color-root": (0x01BC6540,),
    "color-sampled": (0x01BC6540, 0x01BC9780),
    "a9-aa": (0x040C3EF8, 0x040C3770, 0x0852FEF2),
    "inline-retire": (0x01BCBAB0, 0x01BCBABA),
    "deferred-retire": (0x08521AA0, 0x0852FEF2),
}
# This proves where the original drain would branch, not closure of its
# alternate F18 rebuild: the native owner can still refuse that recipe.
DRAIN_ANCHORS = ((0x08517933, "488b0ddea5eb05"), (0x0852FE83, "0f844c0d0000"))


def preflight(elf: Path, staged: Path) -> None:
    pe = pefile.PE(str(staged), fast_load=True)
    with elf.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as data:
        assert data[:6] == b"\x7fELF\x02\x01"
        phoff = struct.unpack_from("<Q", data, 0x20)[0]
        entsize, phnum = struct.unpack_from("<HH", data, 0x36)
        loads = []
        for i in range(phnum):
            kind, _, offset, va, _, size = struct.unpack_from("<IIQQQQ", data, phoff + entsize * i)
            if kind == 1:
                loads.append((va, size, offset))

        def stock(va, size):
            for lo, extent, offset in loads:
                if lo <= va and va + size <= lo + extent:
                    start = offset + va - lo
                    return data[start:start + size]
            raise AssertionError(f"missing ELF VA {va:08X}")

        def installed(va, size):
            return pe.get_data(va + SHIFT, size)

        seen = set()
        for sink, returns, route in SERVED:
            for ret in returns:
                assert ret not in seen, f"duplicate {ret:08X}"
                seen.add(ret)
                original = b"\xe8" + struct.pack("<i", sink - ret)
                assert stock(ret - 5, 5) == original, (hex(ret), route)
                assert installed(ret - 5, 5) == original, (hex(ret), route, "unexpected caller cut")
        assert len(seen) == 26  # w2-14 served rows; alternate drain route is open
        # 02C18012 picks entry (0x0A - 1); 02C1801D converts bits to bytes.
        assert stock(0x09E8DC64, 4) == struct.pack("<I", 64)
        assert {route for _, _, route in SERVED} == CUTS.keys()
        for cut in {cut for cuts in CUTS.values() for cut in cuts}:
            raw = installed(cut, 5)
            assert raw[:1] == (b"\xe8" if cut == 0x0135DC79 else b"\xe9"), hex(cut)
            assert raw != stock(cut, 5), (hex(cut), "stock instead of shared owner")
        for site, raw in DRAIN_ANCHORS:
            assert stock(site, len(bytes.fromhex(raw))) == bytes.fromhex(raw), hex(site)
    pe.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("elf", type=Path)
    parser.add_argument("staged", type=Path)
    args = parser.parse_args()
    preflight(args.elf, args.staged)
    print("w2-14: original edges, shared cuts, and drain branch preflight passed")
