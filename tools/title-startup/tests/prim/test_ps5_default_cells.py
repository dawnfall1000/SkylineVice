"""r209: the 21 engine defaults of ConstructInitialAuxiliaryTargetViews (ELF 01BC4120) run stock.

GPU-free check of a staged PE:
  1. every default `call 01BC7E10` and every store of its result into the engine cell is stock
     (bytes recomputed from independent ELF literals, cross-checked against the ELF itself);
  2. no row of the cut census (stock PE vs staged PE, same diff as tools/census/cut_census.py)
     loads or stores a default cell any more, except the listed exceptions.

usage: py -3.12 tools/title-startup/tests/prim/test_ps5_default_cells.py
           [--stage-pe <retail.exe>] [--stock-pe <retail.exe>] [--elf <eboot.elf>]
"""

import argparse
import re
import struct

import capstone

CONSTRUCTOR = 0x01BC7E10  # 01BC7E10: texture backing constructor (shared texture-family primitive)

# (call site, store site, engine cell), ELF VAs in stock construction order. Cells are the
# rip-relative targets of the stock stores (store + 7 + disp32).
DEFAULTS = (
    (0x01BC4461, 0x01BC4487, 0x0E769EE8),  # White2d (RetailImOptionalContextImage)
    (0x01BC44A1, 0x01BC44CC, 0x0E769EF8),  # WhiteZeroAlpha2d
    (0x01BC44EB, 0x01BC4511, 0x0E769EF0),  # BlackOpaque2d
    (0x01BC452B, 0x01BC4553, 0x0E3D1C40),  # BlackOpaqueUint2d
    (0x01BC4572, 0x01BC459C, 0x0E77D1F8),  # TransparentBlack2d
    (0x01BC45B6, 0x01BC45E2, 0x0E3D1C58),  # GrayOpaque2d
    (0x01BC4601, 0x01BC462B, 0x0E3D1C30),  # ZeroScalar2d
    (0x01BC4645, 0x01BC4671, 0x0E3D1C38),  # OneScalar2d
    (0x01BC4690, 0x01BC46BA, 0x0E53FCD0),  # White3d
    (0x01BC46D4, 0x01BC46FA, 0x0E3D1C48),  # BlackOpaque3d
    (0x01BC4714, 0x01BC4742, 0x0E3D1C50),  # TransparentBlack3d
    (0x01BC475C, 0x01BC4786, 0x0E5401E0),  # MidRedGreenBlueOne2d
    (0x01BC47A0, 0x01BC47AC, 0x0E3D1CA8),  # AllOnesScalar2d
    (0x01BC4A6B, 0x01BC4A93, 0x0E3D1C60),  # BlackCube
    (0x01BC4AE7, 0x01BC4B0F, 0x0E3D1C68),  # BlackArray6
    (0x01BC4B32, 0x01BC4B5A, 0x0E3D1C70),  # WhiteCube
    (0x01BC4BAE, 0x01BC4BE0, 0x0E3D1C78),  # WhiteArray6
    (0x01BC4C21, 0x01BC4C4A, 0x0E3D1C80),  # WhiteCubeArray
    (0x01BC4C8B, 0x01BC4CB5, 0x0E3D1C88),  # BlackCubeArray
    (0x01BC4CF8, 0x01BC4D0A, 0x0E3D1C90),  # BlueArray2
    (0x01BC4D90, 0x01BC4D95, 0x0E3D1CB0),  # WhiteSrgb1d
)
CELLS = frozenset(cell for _, _, cell in DEFAULTS)

# Patched loads of default cells that stay, with the reason (see the r209 handoff).
EXCEPTION_SITES = {
    0x0092601E: 'legacy-renderer trap: [White2d] -> 0092A310 binds into the thread render context fs:[0]-0x28',
    0x00929A1D: 'legacy-renderer trap: [BlackOpaque3d] -> 0092A310 binds into the thread render context',
    0x035AEA92: 'legacy-renderer trap: [White2d] -> 08C827E0 reads the thread render context',
    0x0643DDB1: 'row181 terrain consumer window (separate owner: native atlas shell, no pool indices)',
    0x0643EE70: 'row181 terrain consumer restore-default window (same owner)',
}
# The native default tail (01BC4D9C..01BC4E60, skylinevice_publish_default_tail) stays: it writes the
# stock consumer cells from the registry records. Census rows inside it decode stock bytes mid-span.
EXCEPTION_RANGES = ((0x01BC4D9C, 0x01BC4E60, 'native default tail window'),)


def elf_reader(path):
    data = open(path, 'rb').read()
    phoff = struct.unpack_from('<Q', data, 0x20)[0]
    phentsize, phnum = struct.unpack_from('<HH', data, 0x36)
    segments = []
    for i in range(phnum):
        p_type, _, p_offset, p_vaddr, _, p_filesz = struct.unpack_from('<IIQQQQ', data, phoff + i * phentsize)
        if p_type == 1:
            segments.append((p_vaddr, p_offset, p_filesz))

    def read(va, size):
        for vaddr, offset, filesz in segments:
            if vaddr <= va and va + size <= vaddr + filesz:
                return data[offset + va - vaddr:offset + va - vaddr + size]
        raise KeyError(f'ELF VA {va:#x} not in a loaded segment')
    return read


def pe_sections(data):
    pe = struct.unpack_from('<I', data, 0x3c)[0]
    count = struct.unpack_from('<H', data, pe + 6)[0]
    first = pe + 24 + struct.unpack_from('<H', data, pe + 20)[0]
    sections = []
    for i in range(count):
        at = first + 40 * i
        vsize, va, rsize, raw = struct.unpack_from('<IIII', data, at + 8)
        sections.append((data[at:at + 8].rstrip(b'\0').decode(), va, vsize, raw, rsize))
    return sections


def pe_reader(data):
    sections = pe_sections(data)

    def read(elf_va, size):
        rva = elf_va + 0x10000
        for _, va, vsize, raw, rsize in sections:
            if va <= rva and rva + size <= va + min(vsize, rsize):
                return data[raw + rva - va:raw + rva - va + size]
        raise KeyError(f'PE RVA {rva:#x} not in raw section data')
    return read


def rel32(opcode, site, length, target):
    return opcode + struct.pack('<i', target - (site + length))


def check_stock_sites(elf, staged):
    for call, store, cell in DEFAULTS:
        for site, expected in ((call, rel32(b'\xe8', call, 5, CONSTRUCTOR)),
                               (store, rel32(b'\x48\x89\x05', store, 7, cell))):
            assert elf(site, len(expected)) == expected, f'ELF literal mismatch at {site:08X}'
            got = staged(site, len(expected))
            assert got == expected, f'staged PE {site:08X}: {got.hex()} != stock {expected.hex()}'
    print(f'{len(DEFAULTS)} default calls and {len(DEFAULTS)} default stores are stock in the staged PE')


def census_rows(stock, staged):
    """Same row split as tools/census/cut_census.py: (ELF VA, stock bytes) per patched run."""
    rows = []
    staged_sections = pe_sections(staged)
    for name, va, _, raw, rsize in pe_sections(stock):
        match = [s for s in staged_sections if s[0] == name and s[1] == va]
        if not match:
            continue
        length = min(rsize, match[0][4])
        a, b = stock[raw:raw + length], staged[match[0][3]:match[0][3] + length]
        if a == b:
            continue
        i = 0
        while i < length:
            if a[i] != b[i]:
                j = i
                while j < length and (a[j] != b[j] or a[j + 1:j + 4] != b[j + 1:j + 4]):
                    j += 1
                rows.append((va + i - 0x10000, a[i:i + 16]))
                i = max(j, i + 5)
            elif a[i:i + 4096] == b[i:i + 4096]:
                i += 4096  # identical block: no row can start in it
            else:
                i += 1
    return rows


def default_cell_rows(rows):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    hits = []
    for elf, original in rows:
        ins = next(md.disasm(original, elf), None)
        if ins is None or 'rip' not in ins.op_str:
            continue
        m = re.search(r'rip ([+-]) 0x([0-9a-f]+)', ins.op_str)
        if not m:
            continue
        disp = int(m.group(2), 16)
        target = elf + ins.size + (disp if m.group(1) == '+' else -disp)
        if target in CELLS:
            hits.append((elf, target, f'{ins.mnemonic} {ins.op_str}'))
    return hits


def excepted(site):
    if site in EXCEPTION_SITES:
        return EXCEPTION_SITES[site]
    return next((why for lo, hi, why in EXCEPTION_RANGES if lo <= site < hi), None)


def check_census(stock, staged):
    rows = census_rows(stock, staged)
    hits = default_cell_rows(rows)
    unexpected = [(site, cell, text) for site, cell, text in hits if excepted(site) is None]
    for site, cell, text in hits:
        print(f'  {site:08X} [{cell:08X}] {text}: {excepted(site) or "UNEXPECTED"}')
    assert not unexpected, f'patched loads of default cells outside the exceptions: {unexpected}'
    print(f'cut census: {len(rows)} patched sites, {len(hits)} default-cell rows, all listed exceptions')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--stage-pe', default='D:/SkylineVice/target/stage/retail.exe')
    parser.add_argument('--stock-pe', default='D:/SkylineVice/target/ps5-boot-current/retail.exe')
    parser.add_argument('--elf', default='D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
    args = parser.parse_args()
    staged = open(args.stage_pe, 'rb').read()
    stock = open(args.stock_pe, 'rb').read()
    elf = elf_reader(args.elf)
    # The stock PE itself must carry the ELF literals (sanity of the reader).
    check_stock_sites(elf, pe_reader(stock))
    check_stock_sites(elf, pe_reader(staged))
    check_census(stock, staged)


if __name__ == '__main__':
    main()
