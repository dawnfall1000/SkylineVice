"""Read-only ELF/PE byte audit for the round-22 p9 producer frontiers."""

import argparse
import mmap
import struct
from pathlib import Path


# ELF VAs. The four fuse calls are anchors, not installed replacements.
STOCK = {
    0x085154BB: 'e8303aa500',
    0x0851551A: 'e8e139a500',
    0x0851556F: 'e87c39a500',
    0x085155CE: 'e82d39a500',
    0x0851FC70: 'e84b51ffff',
    0x08515FC0: '554889e541574156',
    0x01317DFF: 'e87c176700',
    0x0131810A: 'e8a1100000',
    0x01319283: 'ff5048',
    0x01319351: 'ff5030',
    0x013194F8: 'ff5030',
    0x0131964B: 'ff5030',
    0x0654DF02: 'bfe42bc2fa',
}
HOOKS = {
    0x08514DC0: '554889e54157',  # keyedextra observation, not fusion
    0x013182FD: '48833dbb190d0900',  # reduction dispatch
    0x013394FE: '488b051b85b90a',  # C17 binding, not first draw consumer
}


def elf_loads(data):
    assert data[:6] == b'\x7fELF\x02\x01'
    table = struct.unpack_from('<Q', data, 32)[0]
    stride, count = struct.unpack_from('<HH', data, 54)
    for i in range(count):
        kind, _, offset, va, _, size, _, _ = struct.unpack_from('<II6Q', data, table + i * stride)
        if kind == 1:
            yield va, size, offset


def pe_loads(data):
    assert data[:2] == b'MZ'
    pe = struct.unpack_from('<I', data, 0x3c)[0]
    assert data[pe:pe + 4] == b'PE\x00\x00'
    count = struct.unpack_from('<H', data, pe + 6)[0]
    optional = struct.unpack_from('<H', data, pe + 20)[0]
    for i in range(count):
        _, rva, size, offset = struct.unpack_from('<4I', data, pe + 24 + optional + i * 40 + 8)
        yield rva - 0x10000, size, offset


def check(path, loads, anchors, jumps=()):
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        maps = list(loads(data))
        for site, hex_bytes in anchors.items():
            want = bytes.fromhex(hex_bytes)
            if site in jumps:
                want = b'\xe9'
            for va, size, offset in maps:
                if va <= site and site + len(want) <= va + size:
                    p = offset + site - va
                    got = data[p:p + len(want)]
                    assert got == want, (str(path), hex(site), got.hex(), want.hex())
                    break
            else:
                raise ValueError(f'{path}: unmapped {site:#x}')
        print(f'{path}: {len(anchors)} byte windows match ({len(jumps)} installed hooks)')


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for flag in ('elf', 'baseline', 'r21-pe'):
        ap.add_argument(f'--{flag}', type=Path, required=True)
    args = ap.parse_args()
    anchors = STOCK | HOOKS
    check(args.elf, elf_loads, anchors)
    check(args.baseline, pe_loads, anchors)
    check(args.r21_pe, pe_loads, anchors, HOOKS)


if __name__ == '__main__':
    main()
