"""Stop r22 (row 180, INT 41 at ELF 01BCB387): GPU-free byte checks for the texfamily placed-target arm.

Chain (survey return words are ELF + 0x400000): 04168F23 <- 01BC7D16 <- 01BC8259 -> 01BCB387.
The light shadow-cache tier builder 04168BE0 (and its twin 0642DBC0) allocates one block and calls the
placed-target wrapper 01BC7C10 with cfg {0, 0, block, span, 0, 1}. The wrapper calls the colour-target
backing constructor 01BC7E10 (texfamily which 6) from 01BC7D11, then the per-subresource view builder
01BC9F70, whose 01BCA0EC call reaches 01BCA250 (texfamily which 2) for colour backings too.

    py -3.12 -B test_ps5_texfamily_placed_targets.py <eboot.elf> <staged retail.exe>

Checks: the stock ELF bytes the Rust admission keys on (return words 01BC7D16 and 01BCA0F1, the six
wrapper callers and their cfg record shape), that the staged PE keeps those call sites stock, and that
the texfamily entry JMPs at 01BC7E10 / 01BCA250 / 01BCA490 are installed.
"""

import struct
import sys

PE_SHIFT = 0x10000


def elf_reader(path):
    data = open(path, "rb").read()
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    phnum = struct.unpack_from("<H", data, 0x38)[0]
    segs = []
    for i in range(phnum):
        p_type, _, off, va, _, filesz, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + i * 56)
        if p_type == 1:
            segs.append((va, off, filesz))

    def read(va, n):
        for v, o, fs in segs:
            if v <= va and va + n <= v + fs:
                return data[o + va - v:o + va - v + n]
        raise KeyError(hex(va))
    return read


def pe_reader(path):
    data = open(path, "rb").read()
    e_lfanew = struct.unpack_from("<I", data, 0x3C)[0]
    nsec = struct.unpack_from("<H", data, e_lfanew + 6)[0]
    opt = struct.unpack_from("<H", data, e_lfanew + 20)[0]
    base = e_lfanew + 24 + opt
    secs = []
    for i in range(nsec):
        vsize, va, rawsz, rawptr = struct.unpack_from("<IIII", data, base + i * 40 + 8)
        secs.append((va, max(vsize, rawsz), rawptr, rawsz))

    def read(rva, n):
        for va, size, ptr, rawsz in secs:
            if va <= rva and rva + n <= va + size:
                off = rva - va
                return data[ptr + off:ptr + off + n] if off + n <= rawsz else None
        raise KeyError(hex(rva))
    return read


def call_target(site, raw):
    assert raw[0] == 0xE8, f"{site:#x} is not a CALL"
    return site + 5 + struct.unpack_from("<i", raw, 1)[0]


def main(elf_path, pe_path):
    elf, pe = elf_reader(elf_path), pe_reader(pe_path)

    # 01BC7C10: the backing call and its return word (PLACED_TARGET_RETURN).
    assert call_target(0x01BC7D11, elf(0x01BC7D11, 5)) == 0x01BC7E10
    # 01BC7C10 gates the backing on desc+0xA == 1 and binds it through 01BC9F70.
    assert call_target(0x01BC7D27 + 5, elf(0x01BC7D27 + 5, 5)) == 0x01BC9F70
    # 01BC9F70: target view and sampled view per subresource (MULTI_VIEW_TARGET_RETURN = 01BCA0F1).
    assert call_target(0x01BCA0EC, elf(0x01BCA0EC, 5)) == 0x01BCA250
    assert call_target(0x01BCA126, elf(0x01BCA126, 5)) == 0x01BCA490

    # Six wrapper callers; each passes RDI=RSI=0 (no key, no existing) and R8 = the cfg record whose
    # +0x10/+0x18 are the allocated block and span (rbp-0x70: {xmm0 = 0, block, span, 0, byte 1}).
    record = bytes.fromhex("c5f9efc0c5fa7f4590")  # vpxor xmm0; vmovdqu [rbp-0x70], xmm0
    callers = (0x04168F1E, 0x04168FBF, 0x0416908B, 0x0642DF2E, 0x0642DFD4, 0x0642E0A5)
    for site in callers:
        assert call_target(site, elf(site, 5)) == 0x01BC7C10, hex(site)
    for start, call in ((0x04168ED8, 0x04168F1E), (0x0642DEE8, 0x0642DF2E)):
        window = elf(start, call - start)
        assert window.startswith(record), hex(start)
        assert bytes.fromhex("4c8d4590") in window and bytes.fromhex("31ff31f6") in window, hex(start)

    # Staged PE: wrapper call sites stock, texfamily entries hooked (E9 rel32 + NOP).
    for site in (0x01BC7D11, 0x01BCA0EC, 0x01BCA126) + callers:
        assert pe(site + PE_SHIFT, 5) == elf(site, 5), f"call site {site:#x} is patched in the PE"
    for entry in (0x01BC7E10, 0x01BCA250, 0x01BCA490):
        assert elf(entry, 6) == bytes.fromhex("554889e54157"), hex(entry)
        raw = pe(entry + PE_SHIFT, 6)
        assert raw[0] == 0xE9 and raw[5] == 0x90, f"texfamily entry {entry:#x} not hooked: {raw.hex()}"
    print("texfamily placed-target arm: anchors 01BC7D16 / 01BCA0F1, six 01BC7C10 callers, hooks present")


if __name__ == "__main__":
    main(*sys.argv[1:3])
