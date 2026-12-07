"""Retail RT producer ABI preflight; intentionally emits no detours.

A matching instruction window proves the build, not the recovered guest ABI.
Do not replace either console vtable call: it already consumes prepared state.
"""
from installers.symbols import sym

VA_TO_RVA = 0x10000
# ELF VAs. The scratch owner already owns the last three windows in the staged PE.
STOCK = {
    sym("RtSceneHooksEntriesSite42"): "e8d6e61b034883c410",
    sym("RtSceneHooksEntriesSite43"): "e8ffdc1b034883c410",
    sym("RtSceneHooksEntriesSite3"): "554889e54157415641554154534883e4e0",
    sym("BvhStreamStockSite1"): "554889e54157415641554154534883e4e0",
    sym("BvhStreamStockSite2"): "554889e54157415641554154534881ec98000000",
    sym("Row180GpuScratchProducer"): "48833d06a79d0500",
    sym("Row180GpuScratchWindowsAnchor11"): "4c8b0d80519d05",
    sym("Row180GpuScratchWindowsAnchor12"): "4c8b0d3b519d05",
}
SCRATCH_OWNER = frozenset((sym("Row180GpuScratchProducer"), sym("Row180GpuScratchWindowsAnchor11"), sym("Row180GpuScratchWindowsAnchor12")))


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
