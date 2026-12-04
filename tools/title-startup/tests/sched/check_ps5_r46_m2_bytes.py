"""GPU-free r46 ColorPicker ELF/stock/staged PE checks; this never runs a PE."""
import argparse
import mmap
import struct
from pathlib import Path

from check_ps5_r22_p9_bytes import elf_loads, pe_loads

# (call site, target). The 0386A67B observation is an inner return, not the depth caller.
KEYED = {0x0386B3CB: 0x0386A690, 0x0386B3FF: 0x0386A650, 0x0386A676: 0x0386A690}
RELEASES = {0x0386B46E: (0x039CED50, 0x0BED19F0), 0x0386B480: (0x039CED50, 0x0BED19F8)}
RASTER = {
    0x01317DC1: 0x011EBD40, 0x01317DD3: 0x011EB9D0, 0x01317DFF: 0x01989580,
    0x0131810A: 0x013191B0, 0x01318E3A: 0x013191B0, 0x01318263: 0x01315AA0,
}
ANCHORS = {
    0x01317D4F: '8a81b83400000a81a83400000f84050a0000',  # both source counts gate the raster
    0x01319283: 'ff5048', 0x01319351: 'ff5030', 0x013194F8: 'ff5030', 0x0131964B: 'ff5030',
    0x013183F4: '488b4a08488b4928',  # sample the backing view, not wrapper body
    0x01318469: '488b4a08488b4928',
    0x01317628: '48c7458000000000895d88',  # source constant: count at byte 8
    0x013182FD: '48833dbb190d0900', 0x0131761D: '48833d9b260d0900',
}


def load(data, sections, va, size):
    for first, length, offset in sections:
        if first <= va and va + size <= first + length:
            pos = offset + va - first
            return data[pos:pos + size]
    raise ValueError(f'unmapped address {va:#x}')


def rel(raw, site):
    assert raw[0] in (0xE8, 0xE9)
    return site + 5 + struct.unpack_from('<i', raw, 1)[0]


def audit(elf, stock, staged):
    supplies = (elf, stock, staged)
    calls = KEYED | {site: callee for site, (callee, _) in RELEASES.items()} | RASTER
    for site, callee in calls.items():
        raw = elf(site, 5)
        assert raw[0] == 0xE8 and rel(raw, site) == callee, f'bad ELF call at {site:#x}'
        assert stock(site, 5) == raw, f'stock PE call differs at {site:#x}'
        if site in RASTER:
            assert staged(site, 5) == raw, f'expected stock call at {site:#x}'
            continue
        # G4 and the inner G5 detour must push this exact return
        # word and a jump to the original callee, not a CALL from the thunk.
        jmp = staged(site, 5)
        assert jmp[0] == 0xE9, f'missing staged JMP at {site:#x}'
        base = rel(jmp, site)
        thunk = staged(base, 0x340)
        prefix, suffix = b'\x50\x48\x8d\x05', b'\x48\x87\x04\x24\xe9'
        replay = []
        for p in range(len(thunk) - 16):
            if thunk[p:p+4] != prefix or thunk[p+8:p+13] != suffix:
                continue
            pushed = base + p + 8 + struct.unpack_from('<i', thunk, p+4)[0]
            jumped = rel(thunk[p+12:p+17], base+p+12)
            if pushed == site + 5:
                replay.append(jumped)
        assert replay == [callee], (hex(site), hex(base), replay)
    for site, (_, cell) in RELEASES.items():
        pc = site + 5
        raw = elf(pc, 11)
        assert raw[:3] == b'\x48\xc7\x05' and raw[7:] == b'\0' * 4
        assert pc + len(raw) + struct.unpack_from('<i', raw, 3)[0] == cell
        assert all(read(pc, len(raw)) == raw for read in supplies)
    for site, encoded in ANCHORS.items():
        raw = bytes.fromhex(encoded)
        assert elf(site, len(raw)) == stock(site, len(raw)) == raw, hex(site)
    for cut in (0x013182FD, 0x0131761D):
        assert staged(cut, 1) == b'\xe9', f'missing staged compute cut {cut:#x}'
    print(f'{len(calls)} calls, {len(RELEASES)} releases and {len(ANCHORS)} anchors verified; staged replay pushes exact ELF continuations')


def main():
    from contextlib import ExitStack
    args = argparse.ArgumentParser(description=__doc__)
    for flag in ('elf', 'stock', 'staged'):
        args.add_argument(f'--{flag}', type=Path, required=True)
    paths = args.parse_args()
    with ExitStack() as stack:
        readers = []
        for path, loads in ((paths.elf, elf_loads), (paths.stock, pe_loads), (paths.staged, pe_loads)):
            f = stack.enter_context(path.open('rb'))
            data = stack.enter_context(mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ))
            mapping = tuple(loads(data))
            readers.append(lambda va, size, data=data, mapping=mapping: load(data, mapping, va, size))
        audit(*readers)


if __name__ == '__main__':
    main()
