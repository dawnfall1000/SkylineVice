"""w2-12: exact stock calls and composed owner entry/cut presence (no title execution).

Pass the original ELF and a composed retail PE as positional arguments.
The Rust owner tests check admission; bytes alone do not prove admission or a live draw.
"""

import argparse
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from tests.sched.test_ps5_row180_nested_subsurface import readers

# w2-12: site, return, original target, call bytes, composed cut or None,
# and owner/disposition. Open census rows are not part of this test table.
ROWS = (
    (0x0227409D, 0x022740A2, 0x00AC46D0, "e82e0685fe", None, "UnreachableZeroReloc"),
    (0x022EDCD6, 0x022EDCDB, 0x0023F890, "e8b51bf5fd", None, "UnreachableNoDepth"),
    (0x02BC008A, 0x02BC008F, 0x014C9990, "e8019990fe", 0x014C9BB4, "StructuredView"),
    (0x02F2E24F, 0x02F2E254, 0x01BC9780, "e82cb5c9fe", 0x01BC9780, "Alias"),
    (0x02F2E328, 0x02F2E32D, 0x01BC9780, "e853b4c9fe", 0x01BC9780, "Alias"),
    (0x02F2E3C9, 0x02F2E3CE, 0x01BC9780, "e8b2b3c9fe", 0x01BC9780, "Alias"),
    (0x02F2E4A3, 0x02F2E4A8, 0x01BC9780, "e8d8b2c9fe", 0x01BC9780, "Alias"),
    (0x02F2E5D8, 0x02F2E5DD, 0x01BC9780, "e8a3b1c9fe", 0x01BC9780, "KeyedDeferredAlias"),
    (0x02F2E67C, 0x02F2E681, 0x01BC9780, "e8ffb0c9fe", 0x01BC9780, "Alias"),
    (0x02F2E723, 0x02F2E728, 0x01BC9780, "e858b0c9fe", 0x01BC9780, "KeyedDeferredAlias"),
    (0x02F2E7CA, 0x02F2E7CF, 0x01BC9780, "e8b1afc9fe", 0x01BC9780, "KeyedDeferredAlias"),
    (0x02F2E871, 0x02F2E876, 0x01BC9780, "e80aafc9fe", 0x01BC9780, "KeyedDeferredAlias"),
    (0x02F2EA55, 0x02F2EA5A, 0x01BC9780, "e826adc9fe", 0x01BC9780, "KeyedDeferredAlias"),
    (0x02F2EB22, 0x02F2EB27, 0x01BC9780, "e859acc9fe", 0x01BC9780, "Alias"),
    (0x02F2EB84, 0x02F2EB89, 0x02C1F370, "e8e707cfff", 0x02C1F3B7, "CountStride"),
    (0x02F2EC53, 0x02F2EC58, 0x01BC9780, "e828abc9fe", 0x01BC9780, "Alias"),
    (0x02F2EE27, 0x02F2EE2C, 0x01BC9780, "e854a9c9fe", 0x01BC9780, "Alias"),
    (0x02F2EECB, 0x02F2EED0, 0x01BC9780, "e8b0a8c9fe", 0x01BC9780, "Alias"),
    (0x02F2F28E, 0x02F2F293, 0x01BC9780, "e8eda4c9fe", 0x01BC9780, "KeyedDeferredAlias"),
    (0x03869359, 0x0386935E, 0x01BC6540, "e8e2d135fe", 0x038692E8, "Grid"),
    (0x041BC142, 0x041BC147, 0x01BCBAB0, "e869f9a0fd", 0x01BCBABA, "InlineRetirement"),
    (0x041BC17B, 0x041BC180, 0x08521AA0, "e820593604", 0x08521AA0, "DeferredRetirement"),
    (0x041D9F8E, 0x041D9F93, 0x01BCBCD0, "e83d1d9ffd", 0x01BCBCD8, "TextureSeed"),
    (0x062BA6A2, 0x062BA6A7, 0x0023F890, "e8e951f8f9", None, "UnreachableNoOptionalBacking"),
    (0x08541F87, 0x08541F8C, 0x08516B20, "e8944bfdff", None, "UnreachableWrongClass"),
)

# w2-12: stock branch inputs for path-scoped exclusions, not global dead code.
EXCLUSION_INPUTS = (
    (0x0350954D, "c4c17c1106"),                  # zero the billboard-32 relocation cell
    (0x0350958F, "c4c17c1107"),                  # zero the billboard-4 relocation cell
    (0x051E2684, "beff00000031c94531c04531c9"),  # mask 255; depth/stencil flags zero
    (0x018E5BA0, "31d2"),                        # optional turbulent backing = null
    (0x01BCC432, "8d84108009000066894310"),      # color backing class 0x980, not 0x1600
)


def preflight(stock_elf, composed_pe):
    stock, composed = readers(stock_elf, composed_pe)
    shift = 0x10000
    assert len(ROWS) == len({row[0] for row in ROWS}) == 25
    for site, wire in EXCLUSION_INPUTS:
        raw = bytes.fromhex(wire)
        assert stock(shift + site, len(raw)) == raw, hex(site)
    for site, ret, callee, wire, cut, owner in ROWS:
        raw = bytes.fromhex(wire)
        assert raw == stock(shift + site, 5), (hex(site), owner)
        assert raw[0] == 0xE8 and ret == site + 5
        assert ret + struct.unpack_from("<i", raw, 1)[0] == callee
        # All rows deliberately keep the original caller bytes in place.
        assert composed(shift + site, 5) == raw, (hex(site), owner)
        if cut is not None:
            assert composed(shift + cut, 1) == b"\xe9", (hex(cut), owner)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("stock_elf", type=Path)
    parser.add_argument("composed_pe", type=Path)
    args = parser.parse_args()
    preflight(args.stock_elf.read_bytes(), args.composed_pe.read_bytes())
