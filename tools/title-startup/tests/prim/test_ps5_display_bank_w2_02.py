"""Static row-179 display-bank regression for the already-served w2-02 sites.

Usage: py -3.12 -B test_ps5_display_bank_w2_02.py <eboot.elf> <staged retail.exe>
No guest execution or Vulkan device. These are stock CPU calls: the native cut
is a bank publication, the deferred placement drain, or a release entry.
"""

import argparse
import struct

from test_ps5_texfamily_placed_targets import PE_SHIFT, call_target, elf_reader, pe_reader


# w2-02: (stock call, original return). The outer 03FCFED0 caller is
# 03FCFE96 in cold init; the rebuild caller 064B0B68 is also admitted.
# Group by (stock sink, existing native cut), NOT by return-admission arms.
SERVED = {
    (0x0386A690, 0x03FD0CFE): (  # initial display roots (stage 0)
        (0x03FD0046, 0x03FD004B),
        (0x03FD00B6, 0x03FD00BB),
        (0x03FD0122, 0x03FD0127),
        (0x03FD01AF, 0x03FD01B4),
        (0x03FD02F4, 0x03FD02F9),
        (0x03FD0439, 0x03FD043E),
        (0x03FD05A9, 0x03FD05AE),
        (0x03FD06FF, 0x03FD0704),
        (0x03FD0855, 0x03FD085A),
        (0x03FD09AB, 0x03FD09B0),
        (0x03FD0B00, 0x03FD0B05),
        (0x03FD0C46, 0x03FD0C4B),
        (0x03FD0C8C, 0x03FD0C91),
        (0x03FD0CE2, 0x03FD0CE7),
    ),
    (0x0386A690, 0x03FD1271): (  # four five-element chains and five singleton roots
        (0x03FD0DB2, 0x03FD0DB7),
        (0x03FD0E6D, 0x03FD0E72),
        (0x03FD0F23, 0x03FD0F28),
        (0x03FD0FD9, 0x03FD0FDE),
        (0x03FD10CC, 0x03FD10D1),
        (0x03FD110E, 0x03FD1113),
        (0x03FD119D, 0x03FD11A2),
        (0x03FD120C, 0x03FD1211),
        (0x03FD124A, 0x03FD124F),
    ),
    (0x0386A690, 0x03FD1707): (  # direct suffix: attachments, not depth-storage aliases
        (0x03FD13A3, 0x03FD13A8),
        (0x03FD14A6, 0x03FD14AB),
        (0x03FD1643, 0x03FD1648),
        (0x03FD167C, 0x03FD1681),
        (0x03FD16F1, 0x03FD16F6),
    ),
    (0x0386A690, 0x03FD17E0): (  # final direct display roots (stage 1)
        (0x03FD12C3, 0x03FD12C8),
        (0x03FD1778, 0x03FD177D),
    ),
    (0x01BC9780, 0x0852FEF2): (  # color-only F10 queue records -> native row-252 drain
        (0x03FD021A, 0x03FD021F),
        (0x03FD035E, 0x03FD0363),
        (0x03FD04A3, 0x03FD04A8),
        (0x03FD0614, 0x03FD0619),
        (0x03FD076A, 0x03FD076F),
        (0x03FD08C0, 0x03FD08C5),
        (0x03FD0A16, 0x03FD0A1B),
        (0x03FD0B6B, 0x03FD0B70),
        (0x03FD0E26, 0x03FD0E2B),
        (0x03FD0ECF, 0x03FD0ED4),
        (0x03FD0F81, 0x03FD0F86),
        (0x03FD1030, 0x03FD1035),
        (0x03FD131F, 0x03FD1324),
        (0x03FD1400, 0x03FD1405),
        (0x03FD17CD, 0x03FD17D2),
    ),
    (0x01BCBAB0, 0x01BCBABA): (  # release entry and texfamily native-token guard
        (0x03FD025B, 0x03FD0260),
        (0x03FD03C3, 0x03FD03C8),
        (0x03FD0508, 0x03FD050D),
        (0x03FD0679, 0x03FD067E),
        (0x03FD07CF, 0x03FD07D4),
        (0x03FD0925, 0x03FD092A),
        (0x03FD0A7B, 0x03FD0A80),
        (0x03FD0BAC, 0x03FD0BB1),
        (0x03FD1546, 0x03FD154B),
    ),
    (0x08521AA0, 0x08521AA0): (  # identity-based retire, stock unlink and free
        (0x03FD1878, 0x03FD187D),
        (0x03FD188F, 0x03FD1894),
        (0x03FD18A6, 0x03FD18AB),
        (0x03FD18BD, 0x03FD18C2),
        (0x03FD18D4, 0x03FD18D9),
        (0x03FD18EB, 0x03FD18F0),
        (0x03FD1902, 0x03FD1907),
        (0x03FD1919, 0x03FD191E),
        (0x03FD1930, 0x03FD1935),
    ),
}
# end w2-02. The unequal-extent depth-storage companion (03FD15B5) is not served.


def main(elf_path, pe_path):
    elf, pe = elf_reader(elf_path), pe_reader(pe_path)
    sites = set()
    for (sink, cut), callers in SERVED.items():
        assert pe(cut + PE_SHIFT, 1) == b"\xe9", f"missing native cut {cut:08X}"
        assert pe(sink + PE_SHIFT, 1) == b"\xe9", f"missing sink detour {sink:08X}"
        for site, ret in callers:
            assert site not in sites and ret == site + 5, f"bad call row {site:08X}"
            sites.add(site)
            stock = elf(site, 5)
            assert call_target(site, stock) == sink, f"bad sink at {site:08X}"
            assert pe(site + PE_SHIFT, 5) == stock, f"call changed at {site:08X}"
    assert len(sites) == 63  # w2-02: 30 roots, 15 color views, 18 retirements

    for call in (0x03FCFE96, 0x064B0B68):
        stock = elf(call, 5)
        assert call_target(call, stock) == 0x03FCFED0, f"bad outer call {call:08X}"
        assert pe(call + PE_SHIFT, 5) == stock, f"changed outer call {call:08X}"
    for cut in (0x062B4570, 0x062B4A32, 0x0852FAC6):
        assert pe(cut + PE_SHIFT, 1) == b"\xe9", f"missing retirement cut {cut:08X}"
    # The pool release stays behind the stock null-token test. A queued
    # view has no console descriptor to free on this arm.
    assert elf(0x01BCBABA, 10) == bytes.fromhex("4c8b77184889fb4d85f6")
    assert elf(0x01BCBAC4, 2) == b"\x0f\x84"
    delta = struct.unpack("<i", elf(0x01BCBAC6, 4))[0]
    assert 0x01BCBACA + delta == 0x01BCBB6B
    print(f"w2-02: checked {len(sites)} stock calls and their existing native cuts")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("elf")
    parser.add_argument("pe")
    args = parser.parse_args()
    main(args.elf, args.pe)
