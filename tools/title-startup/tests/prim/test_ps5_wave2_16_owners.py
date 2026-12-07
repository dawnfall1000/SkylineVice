"""w2-16: offline ELF/staged-PE anchors for existing primitive owners.

Usage: py -3.12 -B test_ps5_wave2_16_owners.py <eboot.elf> <staged retail.exe>
This only verifies control-flow windows. It does not launch the title, run
Vulkan, or claim that a data-dependent owner was seen at runtime.
"""

import sys

from test_ps5_texfamily_placed_targets import call_target, elf_reader, pe_reader


# w2-16: (site, return, logical sink, stock instruction, route, installed cuts).
# The raw-pool row is a stock MOV behind an earlier shared inline cut, not CALL.
COVERED = (
    (0x013571AB, 0x013571B2, 0x01356D80, "4c8b25ce7a060d", "array_pool", (0x0135712D,)),
    (0x03305EE4, 0x03305EE9, 0x014C9990, "e8a73a1cfe", "structured", (0x014C9BB4,)),
    (0x01BC8F96, 0x01BC8F9B, 0x01BC9780, "e8e5070000", "shadow_view", (0x01BC7E10, 0x01BC9780)),
    (0x01BC94FF, 0x01BC9504, 0x01BC9780, "e87c020000", "shadow_view", (0x01BC7E10, 0x01BC9780)),
    (0x01BC8FFB, 0x01BC9000, 0x01BCA490, "e890140000", "shadow_sampled", (0x01BC7E10, 0x01BCA490)),
    (0x01BC903D, 0x01BC9042, 0x01BCA490, "e84e140000", "shadow_sampled", (0x01BC7E10, 0x01BCA490)),
    (0x01BC9075, 0x01BC907A, 0x01BCA490, "e816140000", "shadow_sampled", (0x01BC7E10, 0x01BCA490)),
    (0x01BC90AD, 0x01BC90B2, 0x01BCA490, "e8de130000", "shadow_sampled", (0x01BC7E10, 0x01BCA490)),
    (0x01BC957C, 0x01BC9581, 0x01BCA490, "e80f0f0000", "shadow_sampled", (0x01BC7E10, 0x01BCA490)),
    (0x01BC95D8, 0x01BC95DD, 0x01BCA490, "e8b30e0000", "shadow_sampled", (0x01BC7E10, 0x01BCA490)),
    (0x01BC9634, 0x01BC9639, 0x01BCA490, "e8570e0000", "shadow_sampled", (0x01BC7E10, 0x01BCA490)),
    (0x01BC9687, 0x01BC968C, 0x01BCA490, "e8040e0000", "shadow_sampled", (0x01BC7E10, 0x01BCA490)),
    (0x0386E69C, 0x0386E6A1, 0x0135DB40, "e89ff4aefd", "water_raw_keyed", (0x0386BC10, 0x0135DB40, 0x0135DC79, 0x0852FEF2)),
    (0x0386E6EB, 0x0386E6F0, 0x0135DB40, "e850f4aefd", "water_raw_keyed", (0x0386BC10, 0x0135DB40, 0x0135DC79, 0x0852FEF2)),
    (0x0386E752, 0x0386E757, 0x0135DB40, "e8e9f3aefd", "water_raw_grid", (0x025D58D0, 0x0135DB40, 0x0135DC79)),
    (0x0386E79F, 0x0386E7A4, 0x0135DB40, "e89cf3aefd", "water_raw_grid", (0x025D58D0, 0x0135DB40, 0x0135DC79)),
    (0x039993C1, 0x039993C6, 0x01BC9780, "e8ba0323fe", "water_cpu_view", (0x01BC7E10, 0x01BC71C0, 0x01BC9780, 0x03999473)),
    (0x0472CCF1, 0x0472CCF6, 0x0852FE10, "e81a31e003", "placement", (0x0852FE10, 0x0852FEF2, 0x08530BEA)),
    (0x062E0EE9, 0x062E0EEE, 0x01BC9780, "e892888efb", "water_mipped_view", (0x01BC9780, 0x0852FEF2)),
    (0x062E0F7B, 0x062E0F80, 0x01BC6540, "e8c0558efb", "water_target", (0x01BC6540, 0x01BC6691, 0x0852FEF2)),
    (0x062E0FD5, 0x062E0FDA, 0x01BC9780, "e8a6878efb", "water_companion_view", (0x01BC6540, 0x01BC6691, 0x01BC9780, 0x0852FEF2)),
)


def verify(elf, staged):
    seen = set()
    for site, ret, sink, instruction, route, cuts in COVERED:
        raw = bytes.fromhex(instruction)
        assert site not in seen and site + len(raw) == ret, hex(site)
        seen.add(site)
        assert elf(site, len(raw)) == raw, (route, hex(site))
        if route == "array_pool":
            assert sink < cuts[0] < site < 0x0135723B
        else:
            assert call_target(site, raw) == sink, (route, hex(site))
        # Do not silently add caller-level detours over the shared owners.
        assert staged(site + 0x10000, len(raw)) == raw, (route, hex(site))
        for cut in cuts:
            patched = staged(cut + 0x10000, 5)
            assert patched and patched[0] in (0xE8, 0xE9), (route, hex(cut))
            assert patched != elf(cut, 5), (route, hex(cut), patched.hex())
    # w2-16: the separate native-default bookkeeping gate is not a native call.
    raw = bytes.fromhex("e84a13f6fe")
    assert elf(0x012DE541, len(raw)) == raw
    assert call_target(0x012DE541, raw) == 0x0023F890
    # Check-only CPU shell publication preceding the installed 03999473 owner.
    assert staged(0x03999415 + 0x10000, 7) == elf(0x03999415, 7)
    assert len(seen) == len(COVERED)


if __name__ == "__main__":
    verify(elf_reader(sys.argv[1]), pe_reader(sys.argv[2]))
    print(f"w2-16: verified {len(COVERED)} shared-owner rows and the bookkeeping anchor")
