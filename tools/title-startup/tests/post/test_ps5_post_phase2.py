"""Cut rework phase 2, post family: producer arms gone, class-4 reader fences kept.

GPU-free check of a staged PE against the stock PE:
  1. every site the phase-2 change returned to stock (callsite arms on 01BC6540 / 025D58D0 /
     0135DB40 / 014C9990 / 02C1F370 / 0386A690, publication and retire hooks, fences without
     render-context reach) holds the stock bytes again (the 5 bytes a retarget jmp writes);
  2. every kept class-4 reader fence (luminance, indirect lighting, deferred lighting buffers,
     deferred frame targets, direct display) is still a jmp into scene code.

usage: py -3.12 tools/title-startup/tests/post/test_ps5_post_phase2.py
           [--stage-pe <retail.exe>] [--stock-pe <retail.exe>]
"""

import argparse
import struct

PE_BIAS = 0x10000

# ELF VAs of the cut-census rows removed by phase 2 (plus 03FD0CFE, the first display
# publication, merged into a neighbouring census row).
STOCK = {
    'deferred_frame_targets': (
        0x0386B19A, 0x064DD462, 0x064DD4DC, 0x064DD556, 0x064DD5D0, 0x064DD64A, 0x064DD6C4, 0x064DD7C3,
        0x064DD83D,
    ),
    'deferred_lighting_buffers': (
        0x0021F937, 0x0021FE20, 0x00228A9F, 0x02522979, 0x062CA593, 0x062F6DDF, 0x064DCE14,
    ),
    'display_direct': (
        0x03FD0CFE, 0x03FD1271, 0x03FD17E0, 0x062B4570,
    ),
    'indirect_lighting_resources': (
        0x00928FF0, 0x0092AFB9, 0x029983F2, 0x0299844A, 0x062FE732, 0x06301DF5, 0x0630C78A, 0x0630E985,
        0x0630E9B3, 0x06314547, 0x063183D5, 0x0631A53C, 0x0631DBF6, 0x0631E787, 0x0632562A, 0x063296D5,
        0x0632D2B0,
    ),
    'luminance_resources': (
        0x012DE435, 0x0299374F, 0x029937F0, 0x02993842, 0x0299389F, 0x02993B09, 0x02993B8E, 0x02993EFD,
        0x02993F5C, 0x03865E46,
    ),
    'taa_resources': (
        0x029A0526, 0x029A0587, 0x029A0674, 0x029A06CD, 0x029A22F8, 0x029A2374, 0x029A23FB, 0x029A24B8,
        0x029A250F, 0x029A256A, 0x029A25EE, 0x029A2642, 0x062B51F7, 0x062C5D56, 0x062E92DE, 0x062E93F7,
        0x062E9F2A,
    ),
}

# Reader fences kept as recipe class 4 (stock continuation reaches fs:[0]-0x28 or sceAgc*);
# 011E1F8B (deferred frame Anchor18) is merged into a neighbouring census row.
FENCES = {
    'deferred_frame_targets': (
        0x0092A484, 0x0092A4CD, 0x0092A509, 0x011E1F8B, 0x011E9A88, 0x011EB513, 0x0120C174, 0x036B46B8,
        0x03839CAD, 0x03842134, 0x0633B2E8, 0x0642B1AB,
    ),
    'deferred_lighting_buffers': (
        0x009293F0, 0x011FA071, 0x01201FF9, 0x036A080D, 0x036A2313, 0x036ACDCE, 0x036AE496, 0x036B0377,
        0x036B03DB, 0x036B04FE, 0x036BB7E2, 0x036BBF0C, 0x062F838F, 0x06318A30, 0x0631F8FD, 0x06336343,
        0x063C491E, 0x063C4999, 0x063D2CEE, 0x06477592,
    ),
    'display_direct': (
        0x018E5508, 0x038389C5, 0x03840918, 0x038462E5, 0x03847733, 0x03848042, 0x0384DA20, 0x0384FB07,
        0x038526CB, 0x03852722, 0x038527A0, 0x03853104, 0x03856358, 0x062B3542, 0x062B3627, 0x062B3773,
        0x062B37CD, 0x062B3823, 0x062B387D, 0x062B38CF, 0x062B3912, 0x062B3992, 0x062B3A01, 0x062B3A70,
        0x062B3ADF, 0x062B3BB8, 0x062B3BFC, 0x062B3C51, 0x062B3C95, 0x062B3CE6, 0x062B3D27,
    ),
    'indirect_lighting_resources': (
        0x0092D777, 0x0092DAEE, 0x0315D3AB, 0x0315D3DB, 0x0315D44F, 0x036A0F4D, 0x036A0F91, 0x036A1389,
        0x036A2880, 0x036A3399, 0x036A8DD4, 0x036A9801, 0x036AD8AA, 0x036AE7AE, 0x036AF1E3, 0x036AF827,
        0x06304D45, 0x06304DA8, 0x06304E1A, 0x0630534F, 0x06308CF7, 0x0630D244, 0x06313892, 0x063196F4,
        0x06321F3B, 0x0632D1D8, 0x0632D23E, 0x06338C3C,
    ),
    'luminance_resources': (
        0x000F61B6, 0x000F61E0, 0x000F6568, 0x000F74AE, 0x000F74E0, 0x000F7543, 0x000F7634, 0x000F768D,
        0x000F7B18, 0x000F7B7C, 0x000F7F63, 0x000F7FE2, 0x000F80B5, 0x000F810E, 0x000F8165, 0x000F81CD,
        0x000F8470, 0x000F84F3, 0x0091E352, 0x012DE07F, 0x012DE0BE, 0x0322A68A, 0x038477DC, 0x0384782C,
        0x038479BA, 0x0384833A, 0x03848477, 0x038490FF, 0x038496C4, 0x0384A987, 0x03856AA0, 0x03856B9D,
        0x03856C14, 0x03856C92, 0x03857108, 0x062E6EAF, 0x0649107F, 0x064914CC,
    ),
}


def sections(data):
    pe = struct.unpack_from('<I', data, 0x3c)[0]
    count = struct.unpack_from('<H', data, pe + 6)[0]
    first = pe + 24 + struct.unpack_from('<H', data, pe + 20)[0]
    return [struct.unpack_from('<IIII', data, first + 40 * i + 8) for i in range(count)]


def reader(path):
    data = open(path, 'rb').read()
    table = sections(data)

    def read(elf, size):
        rva = elf + PE_BIAS
        for vsize, va, rsize, raw in table:
            if va <= rva and rva + size <= va + max(vsize, rsize):
                return data[raw + rva - va:raw + rva - va + size]
        raise KeyError(f'ELF {elf:#x} not mapped')
    return read


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--stage-pe', default='D:/SkylineVice/target/wk-p2-post/stage/retail.exe')
    parser.add_argument('--stock-pe', default='D:/SkylineVice/target/ps5-boot-current/retail.exe')
    args = parser.parse_args()
    stage, stock = reader(args.stage_pe), reader(args.stock_pe)
    bad = []
    for module, sites in STOCK.items():
        for site in sites:
            if stage(site, 5) != stock(site, 5):
                bad.append(f'{module}: {site:08X} is still patched')
    for module, sites in FENCES.items():
        for site in sites:
            if stage(site, 1) != b'\xe9' or stock(site, 1) == b'\xe9':
                bad.append(f'{module}: fence {site:08X} is not installed')
    for line in bad:
        print(line)
    if bad:
        raise SystemExit(1)
    print(f'post phase 2: {sum(map(len, STOCK.values()))} sites stock, '
          f'{sum(map(len, FENCES.values()))} class-4 fences installed')


if __name__ == '__main__':
    main()
