"""Retail BVH-blob streaming: observe-only preflight. Emits NO detours.

The request path is proven statically down to the engine objects (see
target/handoff-bvh-stream.md) but no entry ABI for a typed request hook has
been verified, so this module only byte-checks the windows a later hook would
sit on and lists the planned cuts. ELF VAs; PE RVA = VA + 0x10000.
"""
from installers.symbols import sym

VA_TO_RVA = 0x10000

# (va, stock bytes, role)
STOCK = {
    sym("BvhStreamStockSite1"): ("554889e54157415641554154534883e4",
                 "prepared-row builder; baked arm keyed by BVH object a24 / geometry slot a25"),
    sym("BvhStreamStockSite2"): ("554889e54157415641554154534881ec",
                 "EnqueueRendererPsrBuildRequest; PSR_BVHL admission, expansion allocation"),
    sym("BvhStreamStockSite3"): ("554889e54157415641554154534881ec",
                 "entity streaming-requirements walk; BVH store slot/kind, blob key check, format-vs-mode state"),
    sym("LoadRetailMetadataStoreStreamingRecord"): ("554889e54157415641554154534881ec",
                 "LoadRetailMetadataStoreStreamingRecord; generic store resource placement"),
    sym("BvhStreamStockSite5"): ("554889e55350488d3d3b370a0c488d35",
                 "BvhDrawableStore registration"),
    sym("BvhStreamStockSite6"): ("8b0512acad0585c00f84230200005548",
                 "BvhDrawableStore per-slot drain pass"),
    sym("BvhStreamStockSite7"): ("81e6ffff3f0081feffff3f00740d0faf",
                 "store GetPtr(slot) for drawable/dwd stores (slot 14)"),
    sym("BvhStreamStockSite8"): ("488b4e08448b8790000000488bb78800",
                 "store FindSlotByNameHash (slot 3)"),
    # movabs rax, 'PSR_BVHL' at the two 01366FC0 sites and one 064060F0 site
    sym("BvhStreamStockSite9"): ("48b85053525f4256484c", "PSR_BVHL admission compare"),
    sym("BvhStreamStockSite10"): ("48b85053525f4256484c", "PSR_BVHL compare in prepared-row builder"),
}

# Planned (not installed) cuts, in order of preference. See handoff.
PLANNED = (
    "A: LoadRetailMetadataStoreStreamingRecord 08C02790 for the three BVH stores (decoded blob placed in CPU object).",
    "B: 064060F0 baked arm (a24/a25) for the consumed blob pointer and geometry slot.",
    "C: provider read (AnyPS5 APR/AIO) keyed by mounted *_bvh4/_bvh8 child archive for byte-level receipts.",
)


def preflight(read, *, staged=False):
    """`read(rva, n)` returns bytes. Raises ValueError on any mismatch."""
    for va, (expected, _role) in STOCK.items():
        want = bytes.fromhex(expected)
        got = read(va + VA_TO_RVA, len(want))
        if got != want:
            raise ValueError(f"BVH stream preflight: ELF {va:08X}: {got.hex()} != {want.hex()}")
    return ()


def install(*_args, **_kwargs):
    """Observe-only: installs nothing until the entry ABI is proven."""
    return ()
