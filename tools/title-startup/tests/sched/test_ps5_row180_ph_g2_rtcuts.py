"""r218: row-180 G2 console acceleration-structure cuts, GPU-free site check.

The three RT producer sites are patched (E9 into the shim) in the staged PE,
and the two 01358C10 vertex-declaration calls (CPU-only, class 2) are stock.
Expected original bytes are literals read independently from the ELF here,
not taken from the installer or the symbols table.

    py -3.12 -B tools/title-startup/tests/sched/test_ps5_row180_ph_g2_rtcuts.py \
        --stage-pe <stage/retail.exe> [--elf <eboot.elf>]
"""

import argparse
import struct
from pathlib import Path

_PE = 0x10000
_ROOT = next(p for p in Path(__file__).resolve().parents
             if (p / 'tools/title-startup/installers').is_dir())

# ELF VA -> original bytes (llvm-objdump of eboot.elf).
PATCHED = {
    0x02C22A52: 'e829000000',        # call 02C22A80 WriteRetailTriangleGeometryBuildRow
    0x063EF5BA: 'e8c13483fc',        # call 02C22A80 (InitUnitQuadGeometry)
    0x06401496: '488b4a08488b5210',  # ReadBillboard32BlasGeometryChildren
}
STOCK = {
    0x035095D4: 'e837f6e4fd',  # call 01358C10 BuildVertexDeclarationRecordFromRenderInput
    0x035095E0: 'e82bf6e4fd',  # call 01358C10
}


def elf_reader(elf):
    phoff, = struct.unpack_from('<Q', elf, 32)
    entsize, count = struct.unpack_from('<HH', elf, 54)
    loads = [struct.unpack_from('<IIQQQQ', elf, phoff + entsize * i) for i in range(count)]

    def read(va, size):
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return bytes(elf[offset + va - start:offset + va - start + size])
        raise ValueError(f'not file-backed: {va:#x}')
    return read


def pe_reader(data):
    pe, = struct.unpack_from('<I', data, 0x3c)
    count, = struct.unpack_from('<H', data, pe + 6)
    optional, = struct.unpack_from('<H', data, pe + 20)
    start = pe + 24 + optional
    sections = [struct.unpack_from('<IIII', data, start + i * 40 + 8) for i in range(count)]

    def read(rva, size):
        for virtual, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + max(virtual, raw_size):
                return data[raw + rva - va:raw + rva - va + size]
        raise ValueError(f'not file-backed: RVA {rva:08x}')
    return read


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--elf', type=Path, default=_ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--stage-pe', type=Path, required=True)
    args = parser.parse_args()
    elf = elf_reader(args.elf.read_bytes())
    stage = pe_reader(args.stage_pe.read_bytes())
    for va, raw in {**PATCHED, **STOCK}.items():
        assert elf(va, len(raw) // 2).hex() == raw, f'ELF {va:08X} is not {raw}'
    for va, raw in PATCHED.items():
        got = stage(va + _PE, len(raw) // 2)
        assert got[:1] == b'\xe9' and got.hex() != raw, f'{va:08X} not patched in the stage ({got.hex()})'
    for va, raw in STOCK.items():
        got = stage(va + _PE, len(raw) // 2)
        assert got.hex() == raw, f'{va:08X} is patched in the stage ({got.hex()}), expected stock {raw}'
    print(f'staged PE {args.stage_pe}: {len(PATCHED)} RT producer sites patched, {len(STOCK)} 01358C10 sites stock')


if __name__ == '__main__':
    main()
