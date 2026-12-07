"""Byte-checked package 11 windows; deliberately installs no live branches.

The stock cache publication and the post-draw CPU continuation must both be
closed before a JMP can replace any of these CALLs. A native record made by
an isolated fixture is not authorization to skip either continuation.
"""

from installers.symbols import sym
import struct

SHIFT = 0x10000
# ELF VA, original instruction, original destination, immediate successor prefix.
CALLS = (
    (sym("UiBatchesCallsAnchor30"), 'e810150000', sym("PrepareRetailUiPrimitiveMeshBatches"), '4c89e685c074a6'),
    (sym("BuildRetailUiMeshBatchOnCacheMiss"), 'e8fccdac02', sym("PackRetailUiMeshBatchIntoCache"), '84c00f84ad000000'),
    (sym("DispatchRetailUiPreparedPrimitiveDraw"), 'e8d8bf5001', sym("DrawRetailUiPreparedPrimitiveBatches"), '49833f00418b442414'),
    (sym("BindRetailUiMaterialFromOrdinarySelector"), 'e870340000', sym("ApplyRetailUiMaterialSelection"), '4c89ad18ffffff'),
    (sym("PrepareRetailUiTextureBinding"), 'e829280000', sym("SfPublishSitesSite8"), '410fb6cf498b4628'),
    # r78: 01A21276 SubmitRetailUiIndexedBatch is owned (and byte-checked) by attach_ps5_sf_hal_draw.
)
ANCHORS = {
    sym("ReaderDrawsAnchorsAnchor15"): '498b44f440',  # selected slot read, not the reader's patch window
    sym("UiBatchesAnchorsSite2"): '83bb0010000000755a',  # Enclosing ring suppression.
    sym("UiContextOrderedDrawEmptyAnchorsAnchor51"): '488bbbd00f0000',  # Load HAL from enclosing ring receiver.
    sym("UiBatchesAnchorsSite4"): '498b47204885c0',  # Cache publication read after success.
    sym("UiContextOrderedDrawEmptyAnchorsAnchor58"): '488b4b204885c9',  # Draw also requires the cache publication.
    sym("UiBatchesAnchorsSite6"): '498b908000000048d1ea837b2802418b705c',
    sym("UiBatchesAnchorsSite7"): '48894e204885c9741b4c8b4128',  # Cache hit store before intrusive link.
    sym("UiBatchesAnchorsSite8"): '498950204885d2741b488b7a28',  # Successful miss, before conversion.
    sym("ReaderDrawsAnchorsAnchor9"): '41c684242421010001',  # CPU draw-issued byte inside the reader.
    sym("UiBatchesAnchorsSite10"): '8b05412c1809418b0f0fb6cdd1e839c17729',  # Watermarks, not cache state.
    sym("UiBatchesAnchorsSite11"): '4c89ffe81c3a8fffe9c8f5ffff',  # Wait and retry phase predicate.
    sym("ui_cache_reserve_vertex_range"): 'e88f060000',  # Reserve vertex range from owner +178.
    sym("UiBatchesAnchorsSite13"): 'e82f060000',  # Reserve R16 index range from owner +1C0.
    sym("UiBatchesAnchorsSite14"): '4c8930b803000000',  # Fresh entry result 3, not payload-ready.
    sym("UnlinkRetireRetailUiMeshCacheEntry"): '554889e54157415641554154',  # Unlink/retire cache entry.
    sym("UiBatchesAnchorsSite16"): 'e8e6faffff',  # Range retirement calls the shared unlink.
    sym("UiBatchesAnchorsSite17"): 'e8206699ff4883c42083f803',  # Allocation result gate.
    sym("UiBatchesAnchorsSite18"): '48894228488dbdb0feffff',  # Last association link before payload.
    sym("ConvertRetailUiBatchVertexSpan"): 'e8f87d24ff',  # CPU vertex conversion.
    sym("ReleaseRetailUiMeshConversionSourceAccounting"): '488bbdb8feffff8b4f084885c9',  # Release source accounting.
    sym("UiBatchesAnchorsSite21"): '4d89b730130000',  # Store the selected material argument.
    sym("SelectRetailUiMaterialLinkedPass"): '410fb65708488bb8680c0000',  # Resolve stock pass selection.
    sym("PublishRetailUiTextureBindingSlotWord"): '6641898c5e9800000041c1ef08',  # Publish the texture slot word.
    sym("PublishRetailUiSampledPlaneToContext"): '4f8964fd40',  # Sampled record publication into ctx B.
    sym("UiBatchesAnchorsSite25"): '418b07a90000000c0f8451010000',  # Phase bits before watermark reads.
    sym("RollScaleformRendererCommandContextCall"): 'e8425d7dff488b9de0feffffe946feffff',  # Legacy rollover rejoins CPU tail.
    sym("UiBatchesAnchorsSite27"): '498b466048894618',  # Publish exchanged cache reference.
    sym("UiBatchesAnchorsSite28"): 'c7464802000000488b4840',  # Post-draw cache list class 2.
    sym("UiContextOrderedDrawEmptyAnchorsAnchor59"): '488b5b08483b9dc0feffff',  # Advance only after CPU promotion.
}


def verify_ui_batch_windows(read_rva):
    """Use before/after private staging; callback reads image-relative RVA bytes."""
    def check(va, expected):
        wanted = bytes.fromhex(expected)
        got = read_rva(va + SHIFT, len(wanted))
        if got != wanted:
            raise ValueError(f'UI batch ELF {va:08X}: expected {expected}, got {got.hex()}')

    for va, call, callee, continuation in CALLS:
        raw = bytes.fromhex(call)
        if raw[0] != 0xe8 or va + 5 + struct.unpack_from('<i', raw, 1)[0] != callee:
            raise ValueError(f'bad package 11 call receipt: {va:08X}')
        check(va, call + continuation)
    for va, sig in ANCHORS.items():
        check(va, sig)
