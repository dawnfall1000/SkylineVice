"""Refuse remaining stock AGC-cell readers at the exact legacy branch.

The native worker constructor, frame begin, and draw state owner run upstream.
Do not fabricate legacy address payloads for a stock reader outside those
owners. On genuine stock backing (nonzero) replay the original load exactly.
"""

import struct

# ELF VAs. Each window is exactly one RIP-relative qword load. The fault at
# the UD2 identifies the reader via the plan's original site -> thunk map.
READERS = (
    (0x03B2A192, 0x0E3BF120, "488b0d874f890a", ""),       # child lane: RCX
    (0x08513E62, 0x0E3BF120, "488b0db7b2ea05", ""),       # context: RCX
    (0x0012A5B4, 0x0E3BF138, "488b357d4b290e", "4887f1"), # 17 indirect CX pairs: RSI
    (0x044A429E, 0x0E3BEE18, "488b1573abf109", "4887d1"), # report A: RDX
    (0x04F51311, 0x0E3BEE18, "488b0d00db4609", ""),       # report B: RCX
)


def emit_reader(base, site, cell, original, swap):
    start = site + 0x10000
    operand = cell + 0x10000
    load = bytes.fromhex(original)
    if struct.unpack_from("<i", load, 3)[0] + start + len(load) != operand:
        raise ValueError(f"AGC-cell reader {site:#x} does not resolve to {cell:#x}")
    code = bytearray(load[:3])
    code.extend(struct.pack("<i", operand - (base + len(load))))
    # Use JRCXZ, with an XCHG on either edge for non-RCX loads. Preserve
    # RFLAGS without touching the SysV red zone or the stack.
    swap = bytes.fromhex(swap)
    code.extend(swap + bytes((0xE3, len(swap) + 5)) + swap)
    code.extend(b"\xe9" + struct.pack("<i", start + len(load) - (base + len(code) + 5)))
    code.extend(swap + b"\x0f\x0b")
    return code


def install_agc_cells(scene_code, scene_rva, app_retarget, read_bytes):
    for site, _, original, _ in READERS:
        expected = bytes.fromhex(original)
        if read_bytes(site + 0x10000, len(expected)) != expected:
            raise ValueError(f"Unexpected AGC-cell reader at ELF {site:#x}")
    for site, cell, original, test in READERS:
        base = scene_rva + len(scene_code)
        scene_code.extend(emit_reader(base, site, cell, original, test))
        app_retarget(site + 0x10000, original, base, b"\xe9")
