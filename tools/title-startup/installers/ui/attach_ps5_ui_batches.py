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
    0x01A21362: 'c7464802000000488b4840',  # Post-draw cache list class 2.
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
