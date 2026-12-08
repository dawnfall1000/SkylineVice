"""p2-arena: the arena-family sites that run stock again (GPU-free check of a staged PE).

Every listed ELF site must hold the stock bytes of the converted PE (ELF VA + 0x10000 = PE
RVA) for the full stock instruction (capstone length): fog/GPS map banks, LOD geometry and
distant-object stream, scene one-texel defaults, full-ready zero constant, BlurFilters
buffers and blob, TurbulentDisplace lookup buffer (producers, fences, retirements).

usage: py -3.12 tools/title-startup/tests/abi/test_ps5_arena_p2_stock_sites.py
           [--stage-pe <retail.exe>] [--stock-pe <retail.exe>]
"""

import argparse
import struct

import capstone

SITES = (
    # LOD geometry + distant-object stream
    0x0021CADB, 0x0021CCE1, 0x025335BB, 0x0253363F, 0x0253370A, 0x02C18C35,
    0x02C18C73, 0x036B467F, 0x036B4D3D, 0x036B776D, 0x06272DFC, 0x063C6366,
    0x063C7A76,
    # BlurFilters buffers + blob
    0x0093F135, 0x039457DD, 0x0400EB00, 0x04499417, 0x062A16DB, 0x06F66BCE,
    # scene one-texel defaults
    0x00C8A5C7, 0x00C8B0EE, 0x00C8B113, 0x00C8B4E9, 0x00C8B58F, 0x00C8B5C2,
    0x00C8B5CE, 0x00C8B6F2, 0x00C8B72C, 0x00C8B882, 0x00C8B9BD, 0x00C8B9D2,
    0x014AC667, 0x014AC810, 0x014AC83B, 0x014ACC6B, 0x014ACC96, 0x014AD086,
    0x014AD561, 0x014AD579, 0x018508CA, 0x018509D1, 0x01850C20, 0x01850DD3,
    0x01850E02, 0x01850E39, 0x021E1D65, 0x021E1DDE, 0x021E1E10, 0x04D40254,
    0x04D402E4, 0x04D4343A, 0x051D98DA, 0x063506FE, 0x06350756, 0x063507B1,
    0x0635080C, 0x06350867, 0x063508C2, 0x0635091D, 0x06350982, 0x0639171A,
    0x06391773, 0x063917DA, 0x06391839, 0x063918A4, 0x06391903, 0x06391975,
    0x063919DA, 0x06494149, 0x064A5711, 0x064A571C, 0x064A57FE, 0x064EF626,
    0x064EFA84, 0x064FB626, 0x064FB632, 0x06E3A0BB, 0x06E3A573, 0x06E3A57F,
    0x07D14178, 0x07D141D5, 0x07D1425F, 0x07D142C5, 0x07D1433A, 0x07D143A7,
    0x07D14423, 0x07D1448D,
    # zero constant
    0x011E11B8, 0x011F60B7, 0x0325A89D, 0x03EB6D72, 0x06454D2D, 0x06F67034,
    # fog/GPS banks
    0x0363C291, 0x0363C2F6, 0x052420BF,
    # TurbulentDisplace lookup buffer
    0x03945CEB,
)


def sections(data):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    first = pe + 24 + struct.unpack_from("<H", data, pe + 20)[0]
    return [struct.unpack_from("<IIII", data, first + 40 * i + 8) for i in range(count)]


def offset(data, rva):
    for size, va, raw_size, raw in sections(data):
        if va <= rva < va + raw_size:
            return raw + rva - va
    raise ValueError(f"RVA {rva:#x} is not file-backed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stage-pe", default="D:/SkylineVice/target/wk-p2-arena/stage/retail.exe")
    parser.add_argument("--stock-pe", default="D:/SkylineVice/target/ps5-boot-current/retail.exe")
    args = parser.parse_args()
    stock = open(args.stock_pe, "rb").read()
    stage = open(args.stage_pe, "rb").read()
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    assert len(SITES) == len(set(SITES)) == 97
    bad = []
    for elf in SITES:
        rva = elf + 0x10000
        a = offset(stock, rva)
        insn = next(md.disasm(stock[a:a + 16], elf), None)
        assert insn is not None, f"{elf:08X}: no stock instruction"
        b = offset(stage, rva)
        if stage[b:b + insn.size] != stock[a:a + insn.size]:
            bad.append(f"{elf:08X} {insn.mnemonic} {insn.op_str}: {stage[b:b + insn.size].hex()}")
    assert not bad, "patched again:\n" + "\n".join(bad)
    print(f"p2-arena: {len(SITES)} family sites run stock")


if __name__ == "__main__":
    main()
