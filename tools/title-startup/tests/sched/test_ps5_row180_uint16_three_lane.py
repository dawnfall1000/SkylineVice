"""Row-180 primary UINT16 root (cell 0E4B53C8): only the reader observation is patched.

GPU-free: reads the original ELF, installs into a synthetic scene and checks that the
factory, views, prewarm, map and retire sites stay stock and the reader thunk always
re-enters the original `call 0021EC00` with its original return word.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_uint16_three_lane.py <eboot.elf>
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import mmap
import struct
from pathlib import Path

import installers.sched.attach_ps5_row180_uint16_three_lane as lane

_PE = 0x10000


def elf_reader(elf):
    phoff, = struct.unpack_from('<Q', elf, 32)
    entsize, count = struct.unpack_from('<HH', elf, 54)
    loads = [struct.unpack_from('<IIQQQQ', elf, phoff + entsize * i) for i in range(count)]

    def read_pe(rva, size):
        va = rva - _PE
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return bytes(elf[offset + va - start:offset + va - start + size])
        raise ValueError(f'not file-backed: {va:#x}')

    return read_pe


def run(read_pe):
    scene, iats, patches = bytearray(), {}, {}
    scene_rva, iat_rva = 0x10100000, 0x10110000

    def iat(name):
        return iats.setdefault(name, iat_rva + len(iats) * 8)

    def patch(site, original, target, opcode):
        assert site not in patches and opcode == b'\xe9'
        assert read_pe(site, len(original) // 2).hex() == original
        patches[site] = target

    lane.install_row180_uint16_three_lane(scene, scene_rva, iat, patch, read_pe)
    assert set(patches) == {0x025DAED6 + _PE}, sorted(hex(p) for p in patches)
    assert set(iats) == set(lane.EXPORTS)
    for elf in (0x025D1E02, 0x025D1E59, 0x025D3E87, 0x025D3E97, 0x025D3EA7, 0x06AAD200, 0x064DFAAE):
        assert elf + _PE not in patches, f'{elf:#x} must stay stock'
        assert any(site == elf for site, _ in lane.STOCK_SITES), f'{elf:#x} not byte-checked'

    # The thunk ends with: push rax; lea rax,[ret]; xchg [rsp],rax; jmp 0021EC00; then the
    # unreachable reject ud2 that every _Thunk carries.
    code = bytes(scene)
    tail = code.rindex(bytes.fromhex('50488d05'))
    lea = struct.unpack_from('<i', code, tail + 4)[0]
    assert scene_rva + tail + 8 + lea == 0x025DAEDB + _PE, 'original return word'
    assert code[tail + 8:tail + 12] == bytes.fromhex('48870424') and code[tail + 12] == 0xe9
    jmp = struct.unpack_from('<i', code, tail + 13)[0]
    assert scene_rva + tail + 17 + jmp == 0x0021EC00 + _PE, 'stock lane selector'
    call = code.index(bytes.fromhex('ff15'))
    assert b'\x0f\x0b' not in code[call:tail], 'no trap on the observation path'
    assert code[call - 3 - 7 - 3:call - 3 - 7] == bytes.fromhex('4889fe'), 'RSI = shell before the image base'

    for site, original in (lane.READER, *lane.STOCK_SITES, *lane._ANCHORS):
        target = site + _PE

        def bad(rva, count, target=target):
            good = read_pe(rva, count)
            return bytes((good[0] ^ 1,)) + good[1:] if rva == target else good
        try:
            lane.install_row180_uint16_three_lane(bytearray(), scene_rva, iat,
                                                 lambda *_: (_ for _ in ()).throw(AssertionError()), bad)
        except ValueError:
            pass
        else:
            raise AssertionError(f'accepted corrupted site {site:#x}')
    print(f'row 180 primary UINT16: 1 observation thunk, {len(lane.STOCK_SITES)} stock sites checked')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path, nargs='?',
                        default=_SV_ROOT / '_decomp/ps5-retail/eboot.elf')
    args = parser.parse_args()
    with args.elf.open('rb') as handle, mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        run(elf_reader(elf))
