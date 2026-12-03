"""Retail RT producer ABI preflight; intentionally emits no detours.

A matching instruction window proves the build, not the recovered guest ABI.
Do not replace either console vtable call: it already consumes prepared state.
"""

VA_TO_RVA = 0x10000
# ELF VAs. The scratch owner already owns the last three windows in the staged PE.
STOCK = {
    0x03235DA5: "e8d6e61b034883c410",
    0x0323677C: "e8ffdc1b034883c410",
    0x063F4480: "554889e54157415641554154534883e4e0",
    0x064060F0: "554889e54157415641554154534883e4e0",
    0x01366FC0: "554889e54157415641554154534881ec98000000",
    0x063F02D2: "48833d06a79d0500",
    0x063F5859: "4c8b0d80519d05",
    0x063F589E: "4c8b0d3b519d05",
}
SCRATCH_OWNER = frozenset((0x063F02D2, 0x063F5859, 0x063F589E))


def preflight(read, *, staged=False):
    """Check stock windows, or report verified earlier scratch detours."""
    owned = set()
    for va, expected in STOCK.items():
        expected = bytes.fromhex(expected)
        actual = read(va + VA_TO_RVA, len(expected))
        if actual == expected:
            continue
        if (staged and va in SCRATCH_OWNER and len(actual) == len(expected)
                and actual[0] == 0xE9 and actual[5:] == b"\x90" * (len(expected) - 5)):
            owned.add(va)
            continue
        raise ValueError(f"RT preflight: ELF {va:08X}: {actual.hex()} != {expected.hex()}")
    return owned
