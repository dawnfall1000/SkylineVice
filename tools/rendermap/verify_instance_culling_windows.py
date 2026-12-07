"""Read-only ELF/PE coverage receipt for the retail InstanceCulling batch.

Input --pe is the untouched relinked baseline; --staged is the r21/r22b
integration artifact. This checks exact bytes/windows, not title behavior.
"""

import argparse
from pathlib import Path

import pefile


# ELF VA, original bytes, staged kind, role. All windows are on the
# identified retail executable PT_LOAD; the loader's PE bias is separate.
WINDOWS = (
    (0x014A7DE5, '488d158482ff00', 'stock', 'queue callback address'),
    (0x024A01FE, 'e81d020000', 'stock', 'callback calls batch producer'),
    (0x024A0420, '554889e541574156', 'entry-guard', 'batch producer'),
    (0x024A16A8, '488b0f488b4168', 'stock', 'resource/arena input split'),
    (0x024A1815, '8b156d29ee0b', 'reader-guard', 'aggregate input reader'),
    (0x024A1C24, '4d8ba658010000', 'stock', 'batch state load'),
    (0x024A1E4D, '498b4c2458', 'stock', 'state+58 binding'),
    (0x024A1EDB, '498b4c2448', 'stock', 'state+48 binding'),
    (0x024A1F6B, '498b4c2450', 'stock', 'state+50 binding'),
    (0x024A2321, '480fb10d3f7b190c', 'stock', 'work-list reservation CAS'),
    (0x024A2463, '418b7424084103b094000000413b742440', 'stock', 'charge gate'),
    (0x024A24B0, '8b7740c4e1b22a', 'stock', 'source-count conversion'),
    (0x024A253E, 'c4c26d8e04be', 'stock', 'write work-list entries'),
    (0x024A2571, '4c89f14829d14889ce48c1ee0285f6', 'stock', 'groups from list length'),
    (0x024A25AA, 'ff90f8000000', 'stock', 'bind work list'),
    (0x024A2612, '488b54d65841', 'bb-arm', 'optional billboard bank'),
    (0x024A2624, '488b051dc6ac09', 'stock', 'resolve InstanceCulling pass'),
    (0x024A2685, 'ff5078', 'stock', 'set lane offset'),
    (0x024A26A3, 'ff9068010000', 'stock', 'dispatch'),
    (0x024A26A9, '488b042444897c2430', 'stock', 'original continuation'),
    (0x024A2881, '498b46504885c00f8456040000498b4e68', 'stock', 'later phase gate'),
    (0x024A2C95, 'e89662ac06', 'stock', 'later direct dispatch'),
    (0x02996EE2, 'e8d920fb00', 'stock', 'declares InstanceCulling'),
    (0x03948FC0, '554889e54157', 'decl-arm', 'shared declaration entry'),
    (0x0634EB5A, 'e8d1a3c102', 'stock', 'direct neighboring pass'),
    (0x0634EF6D, 'e84ea0c102', 'stock', 'indirect neighboring pass'),
    (0x09C7D530, '0000803c', 'stock', 'float exact 1/64'),
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify(elf, baseline, staged):
    print('elf_va\tpe_rva\toriginal\tstaged\tclassification\trole')
    for va, hex_original, kind, role in WINDOWS:
        original = bytes.fromhex(hex_original)
        pe_rva = va + 0x10000
        elf.seek(va + 0x4000)
        require(elf.read(len(original)) == original, f'ELF mismatch at {va:08X}')
        require(baseline.get_data(pe_rva, len(original)) == original,
                f'baseline mismatch at {pe_rva:08X}')
        live = staged.get_data(pe_rva, len(original))
        if kind == 'entry-guard':
            sync = live == b'\x0f\x0b\x90\x90' + original[4:]
        elif kind == 'reader-guard':
            sync = live == b'\x0f\x0b\x90\x90\x90\x90'
        elif kind in ('bb-arm', 'decl-arm'):
            trailer = original[5:] if kind == 'bb-arm' else b'\x90'
            sync = len(live) == len(original) and live[:1] == b'\xe9' and live[5:] == trailer
            if sync:
                jump = pe_rva + 5 + int.from_bytes(live[1:5], 'little', signed=True)
                section = staged.get_section_by_rva(jump)
                sync = section is not None and bool(section.Characteristics & 0x20000000)
        else:
            sync = live == original
        require(sync, f'staged {kind} mismatch at {pe_rva:08X}: {live.hex()}')
        print(f'{va:08X}\t{pe_rva:08X}\t{hex_original}\t{live.hex()}\t{kind}\t{role}')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--elf', type=Path, required=True)
    cli.add_argument('--pe', type=Path, required=True)
    cli.add_argument('--staged', type=Path, required=True)
    args = cli.parse_args()
    with args.elf.open('rb') as elf, pefile.PE(str(args.pe), fast_load=True) as baseline, \
            pefile.PE(str(args.staged), fast_load=True) as staged:
        verify(elf, baseline, staged)


if __name__ == '__main__':
    main()
