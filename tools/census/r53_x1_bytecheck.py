"""Read-only ELF/PE preflight for the integrated ordered UI declaration reader.

Run from the worktree with PYTHONPATH=tools/title-startup. Positive PE is a
full offline attach with the default native TXD owner, never a launched title.
"""

import argparse
import struct
from pathlib import Path

import pefile
from installers.prim import attach_ps5_reader_draws as draw
from installers.prim import attach_ps5_reader_pipelines as pipeline
from installers.ui import attach_ps5_sf_publish as sf
from installers.ui import attach_ps5_ui_texture as ui_texture
from r52_u4.elf import read as elf_read

SHIFT = 0x10000
ANCHORS = {
    0x01A20E4C: '488b8178250000',         # HAL's current vertex format
    0x01A20E72: '498986d0210100',         # CPU declaration address -> draw context
    0x01A211D8: '488b4b30498b50708b39',   # batch format +0 stride
    0x0252B25E: '48b800030000068e0160',   # im position and colour declaration words
    0x0252B276: 'c705e89fec0b07080270',   # im UV word (unused by this VS)
    0x0252B295: 'e8f6020000',             # same declaration interner
    0x0252B801: '488d0578a5d607',         # vtable load
    0x0252B84E: '49898d18010000',         # pointer to own +20F0 copy
    0x0252B863: '41884554',               # count publication
    0x0252BA9B: '41884555',               # stream/remap flags
    0x01A22E17: '4c8b6228',               # texture -> auxiliary, not descriptor payload
    0x01A22ECB: '4f8964fd40',             # auxiliary -> ctx table B
    0x01A1BE06: 'ff90b8000000',           # open RawImage virtual update
}
STATE_SITE = 0x00AC3A23
STATE_CALL = 'e878791001'
STATE_GUARD = bytes.fromhex('0f0b909090')


def pe_bytes(image, va, size):
    return image.get_data(va + SHIFT, size)


def expect(reader, va, raw):
    want = bytes.fromhex(raw) if isinstance(raw, str) else raw
    actual = reader(va, len(want))
    assert actual == want, f'{va:08X}: got {actual.hex()}, expected {want.hex()}'


def check(stock_path, staged_path):
    stock = pefile.PE(str(stock_path), fast_load=True)
    staged = pefile.PE(str(staged_path), fast_load=True)
    pristine = lambda va, n: pe_bytes(stock, va, n)
    installed = lambda va, n: pe_bytes(staged, va, n)
    retained = dict((*pipeline.ANCHORS, *sf.ANCHORS, *ANCHORS.items()))
    staged_parent = (0x00513FC3, dict(sf.ANCHORS)[0x00513FC3])
    del retained[staged_parent[0]]  # ui_context claims this parent later in attach
    for va, raw in retained.items():
        for reader in (elf_read, pristine, installed):
            expect(reader, va, raw)

    # The only patch windows added in this path by earlier packages are still
    # owned by their original installers. No new export/window in x1.
    mounted = (0x00AC428B, 'e8206b1001')
    txd_bind_guard = (0x0092A310, '554889e54157')
    windows = (staged_parent, mounted, txd_bind_guard, *sf.WINDOWS, *draw.WINDOWS, *ui_texture.WINDOWS)
    spans = sorted((va, va + len(raw) // 2) for va, raw in windows)
    assert all(end <= following for (_, end), (following, _) in zip(spans, spans[1:]))
    for va, raw in windows:
        expect(elf_read, va, raw)
        expect(pristine, va, raw)
        opcode, displacement = struct.unpack('<Bi', installed(va, 5))
        assert opcode == 0xE9, f'{va:08X}: staged entry is not a rel32 JMP'
        destination = va + SHIFT + 5 + displacement
        section = staged.get_section_by_rva(destination)
        assert section is not None and section.Characteristics & 0x20000000, f'{va:08X}: JMP target is not executable'
    expect(elf_read, STATE_SITE, STATE_CALL)
    expect(pristine, STATE_SITE, STATE_CALL)
    expect(installed, STATE_SITE, STATE_GUARD)
    assert pipeline.install_reader_pipelines(staged.get_data) == len(pipeline.ANCHORS)
    try:
        pipeline.install_reader_pipelines(stock.get_data)
    except ValueError as exc:
        assert 'install_reader_draws must run first' in str(exc), exc
    else:
        raise AssertionError('stock reader prologues accepted as patched')
    print(f'{len(retained)} retained anchors; {len(windows)} disjoint installed windows; stateful TXD remains guarded')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('staged', type=Path)
    args = parser.parse_args()
    check(args.stock, args.staged)
