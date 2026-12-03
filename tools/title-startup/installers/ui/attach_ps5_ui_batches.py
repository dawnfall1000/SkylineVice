"""Byte-checked package 11 windows; deliberately installs no live branches.

The stock cache publication and the post-draw CPU continuation must both be
closed before a JMP can replace any of these CALLs. A native record made by
an isolated fixture is not authorization to skip either continuation.
"""

import struct

SHIFT = 0x10000
# ELF VA, original instruction, original destination, immediate successor prefix.
CALLS = (
    (0x00513E8B, 'e810150000', 0x005153A0, '4c89e685c074a6'),
    (0x0051563F, 'e8fccdac02', 0x02FE2440, '84c00f84ad000000'),
    (0x00513FC3, 'e8d8bf5001', 0x01A1FFA0, '49833f00418b442414'),
    (0x01A2043B, 'e870340000', 0x01A238B0, '4c89ad18ffffff'),
    (0x01A204F2, 'e829280000', 0x01A22D20, '410fb6cf498b4628'),
    (0x01A21276, 'e8b5cc66fe', 0x0008DF30, '4d8bbe18210100'),
)
ANCHORS = {
    0x0008E4A0: '498b44f440',  # selected slot read, not the reader's patch window
    0x00513F65: '83bb0010000000755a',  # Enclosing ring suppression.
    0x00513FA8: '488bbbd00f0000',  # Load HAL from enclosing ring receiver.
    0x00515675: '498b47204885c0',  # Cache publication read after success.
    0x01A2007E: '488b4b204885c9',  # Draw also requires the cache publication.
    0x01A21239: '498b908000000048d1ea837b2802418b705c',
    0x005169C3: '48894e204885c9741b4c8b4128',  # Cache hit store before intrusive link.
    0x02FE2714: '498950204885d2741b488b7a28',  # Successful miss, before conversion.
    0x0008E063: '41c684242421010001',  # CPU draw-issued byte inside the reader.
    0x01A213E1: '8b05412c1809418b0f0fb6cdd1e839c17729',  # Watermarks, not cache state.
    0x01A21E4C: '4c89ffe81c3a8fffe9c8f5ffff',  # Wait and retry phase predicate.
    0x02978D5C: 'e88f060000',  # Reserve vertex range from owner +178.
    0x02978DBC: 'e82f060000',  # Reserve R16 index range from owner +1C0.
    0x0297905E: '4c8930b803000000',  # Fresh entry result 3, not payload-ready.
    0x02979DE0: '554889e54157415641554154',  # Unlink/retire cache entry.
    0x0297A2F5: 'e8e6faffff',  # Range retirement calls the shared unlink.
    0x02FE26CB: 'e8206699ff4883c42083f803',  # Allocation result gate.
    0x02FE2734: '48894228488dbdb0feffff',  # Last association link before payload.
    0x02FE28F3: 'e8f87d24ff',  # CPU vertex conversion.
    0x02FE2A72: '488bbdb8feffff8b4f084885c9',  # Release source accounting.
    0x01A2396D: '4d89b730130000',  # Store the selected material argument.
    0x01A23A3B: '410fb65708488bb8680c0000',  # Resolve stock pass selection.
    0x01A204E5: '6641898c5e9800000041c1ef08',  # Publish the texture slot word.
    0x01A22ECB: '4f8964fd40',  # Sampled record publication into ctx B.
    0x01A21282: '418b07a90000000c0f8451010000',  # Phase bits before watermark reads.
    0x01A21439: 'e8425d7dff488b9de0feffffe946feffff',  # Legacy rollover rejoins CPU tail.
    0x01A2131E: '498b466048894618',  # Publish exchanged cache reference.
    0x01A21362: 'c7464802000000488b4840',  # Post-draw cache list class 2.
    0x01A21394: '488b5b08483b9dc0feffff',  # Advance only after CPU promotion.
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
