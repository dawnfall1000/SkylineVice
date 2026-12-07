"""Offline ELF/PE preflight for verified w2-18 owners; never runs the title.

Usage: py -3.12 -B test_ps5_w2_18_boundaries.py <eboot.elf> <staged retail.exe>
"""

import argparse
import mmap
import re
import struct
from pathlib import Path

import pefile

SHIFT = 0x10000

# w2-18. Each row is (site, instruction end, original bytes, owner cut).
# For a tail JMP, instruction end is a census token, not a local return PC.
SERVED = (
    (0x01357EE9, 0x01357EF0, "4c8b2d906d060d", 0x01357E72),  # raw-view placement
    (0x02F38DB0, 0x02F38DB5, "e90b000000", 0x02F38E5A),      # graph shell tail
    (0x033126E8, 0x033126ED, "e8a3721bfe", 0x014C9BB4),      # CRenderer key buffer
    (0x0386890D, 0x03868912, "e86eb88600", 0x03868860),      # trail-map reuse
    (0x0386894B, 0x03868950, "e830b88600", 0x03868860),      # trail-map fresh
    (0x0394ADA4, 0x0394ADA9, "e8e7ebb7fd", 0x014C9BB4),      # water main buffer
    (0x0394ADEB, 0x0394ADF0, "e8a0ebb7fd", 0x014C9BB4),      # water small buffer
    (0x0650D3B0, 0x0650D3B5, "e80bbaa2fc", 0x02F38E5A),      # water scope 1
    (0x0650D3CB, 0x0650D3D0, "e8f0b9a2fc", 0x02F38E5A),      # water scope 2
    (0x0650D3E6, 0x0650D3EB, "e8d5b9a2fc", 0x02F38E5A),      # water scope 3
    (0x0650D401, 0x0650D406, "e8bab9a2fc", 0x02F38E5A),      # water scope 4
    (0x0852FF48, 0x0852FF4F, "488b1509bd2806", 0x0852FEF2),  # registry republish
    (0x08530137, 0x0853013E, "4c8b35ca1dea05", 0x0852FEF2),  # F08 list
    (0x0853036C, 0x08530373, "4c8b250de9e805", 0x0852FEF2),  # F08 first alias context
    (0x0853043D, 0x08530444, "4c8b253ce8e805", 0x0852FEF2),  # F08 second alias context
    (0x08530747, 0x0853074E, "4c8b35c217ea05", 0x0852FEF2),  # F10 list
    (0x08530B3C, 0x08530B43, "4c8b3dd513ea05", 0x0852FEF2),  # F18 list
    (0x085318CE, 0x085318D3, "e8dda169f9", 0x01BCBABA),      # inline descriptor release
)

# (cut, max thunk prefix, required arena exports, successful rejoin if direct)
OWNERS = {
    0x01357E72: (0x330, (b"skylinevice_rawview_pool_place",), 0x013582B5),
    0x02F38E5A: (0x640, (b"skylinevice_prepare_row180_graph_scope",
                         b"skylinevice_prepare_row180_generic_scope"), 0x02F38EC5),
    0x014C9BB4: (0x2A0, (b"skylinevice_prim_misc_bind_structured_factory",), 0x014C9BB9),
    0x03868860: (0x240, (b"skylinevice_prim_keyedextra_entry",), None),
    0x0852FEF2: (0x280, (b"skylinevice_place_transient_slot",), 0x08530BC3),
    0x01BCBABA: (0x240, (b"skylinevice_prim_texfamily_free",), 0x01BCBB6B),
}

# These calls/arms must still reach the shared cut; do not replace them with
# per-site fixes. The first graph constructor is a CALL, the second is a JMP.
INPUT_EDGES = (
    (0x064D3DAC, "e83fc439fd"),  # enclosing graph return 064D3DB1
    (0x03871602, "e859776cff"),  # wrapper call, real second-shell return 03871607
    (0x02F38D98, "e823000000"),  # first-shell return 02F38D9D
    (0x02750F2B, "e830791101"),  # admitted trail-map return 02750F30
    (0x02750FFC, "e85f781101"),  # admitted trail-map return 02751001
)


def elf_reader(data):
    offset = struct.unpack_from("<Q", data, 0x20)[0]
    nr_phdr = struct.unpack_from("<H", data, 0x38)[0]
    assert struct.unpack_from("<H", data, 0x36)[0] == 56
    loads = []
    for i in range(nr_phdr):
        kind, _, pos, va, _, size, _, _ = struct.unpack_from("<IIQQQQQQ", data, offset + 56 * i)
        if kind == 1:
            loads.append((pos, va, size))

    def read(va, length):
        for pos, start, size in loads:
            if start <= va and va + length <= start + size:
                where = pos + va - start
                return data[where:where + length]
        raise ValueError(f"Not ELF file-backed: {va:08X}")

    return read


def rel_targets(code, rva, opcode):
    for match in re.finditer(re.escape(opcode), code):
        end = match.end()
        if end + 4 <= len(code):
            yield rva + end + 4 + struct.unpack_from("<i", code, end)[0]


def preflight(elf_path, pe_path):
    pe = pefile.PE(str(pe_path), fast_load=True)
    pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]])
    iats = {x.name: x.address - pe.OPTIONAL_HEADER.ImageBase
            for module in pe.DIRECTORY_ENTRY_IMPORT for x in module.imports if x.name}
    read_pe = lambda va, n: pe.get_data(va + SHIFT, n)
    assert len(SERVED) == len({row[0] for row in SERVED}) == 18
    assert {row[3] for row in SERVED} == OWNERS.keys()
    with elf_path.open("rb") as source, mmap.mmap(source.fileno(), 0, access=mmap.ACCESS_READ) as data:
        read_elf = elf_reader(data)
        for site, end, raw, owner in SERVED:
            expected = bytes.fromhex(raw)
            assert site + len(expected) == end, f"{site:08X} bad instruction end"
            assert read_elf(site, len(expected)) == expected, f"{site:08X} not stock ELF"
            assert read_pe(site, len(expected)) == expected, f"{site:08X} no longer reaches {owner:08X} in stock"
        for site, raw in INPUT_EDGES:
            expected = bytes.fromhex(raw)
            assert read_elf(site, len(expected)) == read_pe(site, len(expected)) == expected, f"{site:08X}"
        for cut, (bound, exports, rejoin) in OWNERS.items():
            window = read_pe(cut, 5)
            assert window[:1] == b"\xe9" and window != read_elf(cut, 5), f"{cut:08X} not installed"
            thunk_rva, = rel_targets(window, cut + SHIFT, b"\xe9")
            assert pe.get_section_by_rva(thunk_rva).Name.rstrip(b"\0") == b".svtext"
            code = pe.get_data(thunk_rva, bound)
            call_iats = set(rel_targets(code, thunk_rva, b"\xff\x15"))
            for export in exports:
                assert iats[export] in call_iats, (hex(cut), export)
            if rejoin is not None:
                assert rejoin + SHIFT in rel_targets(code, thunk_rva, b"\xe9"), hex(cut)
    print(f"w2-18: {len(SERVED)} stock edges pinned to {len(OWNERS)} installed native cuts")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("elf", type=Path)
    parser.add_argument("pe", type=Path)
    args = parser.parse_args()
    preflight(args.elf, args.pe)
