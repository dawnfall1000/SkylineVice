"""Cut rework phase 2: the row-179 nested display grid (globals 0B3CF000) runs stock.

GPU-free check of a staged PE:
  1. the 16 root calls (025D58D0), the 16 full-view calls (0135DB40), the 32 stores of their results
     into the engine cells and the 32 teardown loads in 038656C0 are stock bytes (ELF literals,
     cross-checked against the ELF and the stock PE);
  2. the 58 reader loads in 062AA570 / 062AAAC0 are still retargeted (phase-3 reader fences:
     they bind the cells into the console context through 0023B620 / 0023F890);
  3. no other row of the cut census (stock PE vs staged PE) loads or stores a grid cell.

usage: py -3.12 tools/title-startup/tests/frame/test_ps5_nested_display_grid_cells.py
           [--stage-pe <retail.exe>] [--stock-pe <retail.exe>] [--elf <eboot.elf>]
"""

import argparse
import os
import re
import struct
import sys

import capstone

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'prim'))
from test_ps5_default_cells import census_rows, elf_reader, pe_reader  # noqa: E402

GRID_ROOT = 0x025D58D0  # CreateRetailTypedDisplayGridBuffer
RAW_VIEW = 0x0135DB40  # CreateOrReplaceRetailRawBufferView
CELLS = frozenset(0x0B3CF678 + 8 * i for i in range(32))

# Call sites in stock construction order. Root calls are followed by `add rsp, 0x20` and the store
# at +9; view calls store at +5.
ROOT_CALLS = (0x025D4DAC, 0x025D4DE4, 0x025D4E1C, 0x025D4E54, 0x025D4E8C, 0x025D4EC4, 0x025D4EFC,
              0x025D4F34, 0x025D4F6C, 0x025D4FA8, 0x025D4FDE, 0x025D5013, 0x025D5048, 0x025D507D,
              0x025D50B2, 0x025D50E7)
VIEW_CALLS = (0x025D5150, 0x025D5174, 0x025D5198, 0x025D51BC, 0x025D51E0, 0x025D5204, 0x025D5228,
              0x025D524C, 0x025D5270, 0x025D5294, 0x025D52B8, 0x025D52DC, 0x025D5300, 0x025D5324,
              0x025D5348, 0x025D536D)
TEARDOWN_LOADS = tuple(0x038656C4 + 0x1B * k for k in range(32))  # mov rdi, [cell]
READ_FENCES = frozenset((
    0x062AA78C, 0x062ABA82, 0x062ABAE6, 0x062ABB4A, 0x062ABBAE, 0x062ABC12, 0x062ABC76, 0x062ABCDA,
    0x062ABD3E, 0x062ABDA2, 0x062ABF14, 0x062AC237, 0x062AC29B, 0x062AC489, 0x062AC63B, 0x062AC69F,
    0x062AC703, 0x062AC767, 0x062AC93F, 0x062AC952, 0x062ACB0B, 0x062ACB6F, 0x062ACBD3, 0x062ACC37,
    0x062ACE05, 0x062ACE18, 0x062ACFCA, 0x062AD02E, 0x062AD092, 0x062AD0F6, 0x062AD2C9, 0x062AD2DC,
    0x062AD49C, 0x062AD500, 0x062AD564, 0x062AD732, 0x062AD79A, 0x062AD7FE, 0x062AD920, 0x062AD9AF,
    0x062ADA13, 0x062ADA77, 0x062ADADB, 0x062ADB36, 0x062ADC5B, 0x062ADCBF, 0x062ADD23, 0x062ADD87,
    0x062ADDEB, 0x062ADE4F, 0x062ADEB3, 0x062ADF17, 0x062ADF7B, 0x062ADFDF, 0x062AE5BA, 0x062AE69B,
    0x062AED24, 0x062AF93F,
))


def rip_target(elf, site, length):
    return site + length + struct.unpack_from('<i', elf(site + length - 4, 4))[0]


def stock_windows(elf):
    """(site, bytes) windows that must be stock, derived from the ELF and checked for shape."""
    windows, cells = [], set()
    for calls, target, store_at in ((ROOT_CALLS, GRID_ROOT, 9), (VIEW_CALLS, RAW_VIEW, 5)):
        for call in calls:
            code = elf(call, 5)
            assert code[0] == 0xE8 and rip_target(elf, call, 5) == target, f'{call:08X} is not call {target:08X}'
            store = call + store_at
            assert elf(store, 3) == b'\x48\x89\x05', f'{store:08X} is not mov [rip], rax'
            cell = rip_target(elf, store, 7)
            assert cell in CELLS and cell not in cells, f'{store:08X} stores {cell:08X}'
            cells.add(cell)
            windows += [(call, code), (store, elf(store, 7))]
    for load in TEARDOWN_LOADS:
        assert elf(load, 3) == b'\x48\x8b\x3d', f'{load:08X} is not mov rdi, [rip]'
        assert rip_target(elf, load, 7) in CELLS, f'{load:08X} loads outside the grid'
        windows.append((load, elf(load, 7)))
    assert cells == CELLS, 'root and view stores cover the 32 cells'
    return windows


def check_stock(windows, reader, label):
    for site, expected in windows:
        got = reader(site, len(expected))
        assert got == expected, f'{label} {site:08X}: {got.hex()} != stock {expected.hex()}'


def check_census(stock, staged):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    hits = {}
    for elf, original in census_rows(stock, staged):
        ins = next(md.disasm(original, elf), None)
        m = ins and re.search(r'rip ([+-]) 0x([0-9a-f]+)', ins.op_str)
        if not m:
            continue
        disp = int(m.group(2), 16)
        target = elf + ins.size + (disp if m.group(1) == '+' else -disp)
        if target in CELLS:
            hits[elf] = target
    unexpected = sorted(set(hits) - READ_FENCES)
    missing = sorted(READ_FENCES - set(hits))
    assert not unexpected, f'patched grid-cell loads outside the reader fences: {[hex(s) for s in unexpected]}'
    assert not missing, f'reader fences not retargeted: {[hex(s) for s in missing]}'
    staged_pe = pe_reader(staged)
    assert all(staged_pe(site, 1) == b'\xe9' for site in READ_FENCES), 'reader fences are jmp thunks'
    print(f'cut census: {len(hits)} grid-cell rows, all of them the {len(READ_FENCES)} reader fences')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--stage-pe', default='D:/SkylineVice/target/stage/retail.exe')
    parser.add_argument('--stock-pe', default='D:/SkylineVice/target/ps5-boot-current/retail.exe')
    parser.add_argument('--elf', default='D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
    args = parser.parse_args()
    staged = open(args.stage_pe, 'rb').read()
    stock = open(args.stock_pe, 'rb').read()
    windows = stock_windows(elf_reader(args.elf))
    check_stock(windows, pe_reader(stock), 'stock PE')
    check_stock(windows, pe_reader(staged), 'staged PE')
    print(f'{len(ROOT_CALLS)} root calls, {len(VIEW_CALLS)} view calls, 32 stores and '
          f'{len(TEARDOWN_LOADS)} teardown loads are stock in the staged PE')
    check_census(stock, staged)


if __name__ == '__main__':
    main()
