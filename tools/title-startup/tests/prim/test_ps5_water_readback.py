"""water readback: offline byte preflight (no GPU/window) and emitted-thunk structure.

`py -3.12 -I tools/title-startup/tests/prim/test_ps5_water_readback.py` byte-checks every
window against the retail ELF, then builds all ten thunks and checks that a corrupt last
window leaves the scene and retarget callback untouched (preflight before any write).
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import mmap
import os
import struct
from pathlib import Path

from installers.prim import attach_ps5_water_readback as water
from installers.sched.attach_ps5_row188_189 import _pe

ELF = Path(os.environ.get('SKYLINEVICE_ELF', 'D:/SkylineVice/_decomp/ps5-retail/eboot.elf'))


def elf_reader(path):
    f = open(path, 'rb')
    data = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
    phoff, = struct.unpack_from('<Q', data, 32)
    step, n = struct.unpack_from('<HH', data, 54)
    maps = []
    for i in range(n):
        typ, _, off, va, _, size, _, _ = struct.unpack_from('<II6Q', data, phoff + i * step)
        if typ == 1:
            maps.append((va, size, off))

    def read(ea, size):
        for va, avail, off in maps:
            if va <= ea and ea + size <= va + avail:
                return bytes(data[off + ea - va:off + ea - va + size])
        raise KeyError(hex(ea))
    return read


def preflight():
    read = elf_reader(ELF)
    for ea, raw in water.windows():
        assert read(ea, len(bytes.fromhex(raw))) == bytes.fromhex(raw), hex(ea)
    # Each bind site is a 6-byte `call [rax+disp32]`, and its semantic load precedes it.
    for site, call, load, _ in water.BIND_SITES:
        assert call[:4] in ('ff90',) and len(bytes.fromhex(call)) == 6 and load < site, hex(site)
    print(f'preflight ok: {len(water.windows())} windows match the ELF')


def thunk_shape():
    read = elf_reader(ELF)
    iats = {name: 0x50000 + 8 * i for i, name in enumerate(water.EXPORTS)}
    scene, patches = bytearray(b'x'), []
    n = water.install_water_readback(scene, 0x40000, iats.__getitem__,
                                     lambda *a: patches.append(a), lambda rva, size: read(rva - 0x10000, size))
    assert n == 10 == len(patches)
    assert [p[0] for p in patches] == [_pe(water.SITE), _pe(water.PRODUCER)] + [_pe(s) for s, *_ in water.BIND_SITES]
    for rva, original, base, opcode in patches:
        assert opcode == b'\xe9' and 0x40001 <= base < 0x40000 + len(scene)
        # every displaced window is at least the 5-byte jmp
        assert len(bytes.fromhex(original)) >= 5
    # Preflight: a corrupt last window must leave everything untouched.
    last = water.windows()[-1][0]
    untouched, errors = bytearray(b'untouched'), []
    try:
        water.install_water_readback(untouched, 0x40000, iats.__getitem__, lambda *a: errors.append(a),
                                     lambda rva, size: b'\0' * size if rva == _pe(last) else read(rva - 0x10000, size))
    except ValueError as exc:
        assert f'{last:#010x}' in str(exc)
    else:
        raise AssertionError('corrupt window accepted')
    assert not errors and untouched == b'untouched'
    print('thunk shape ok', [hex(p[0]) for p in patches])


if __name__ == '__main__':
    preflight()
    thunk_shape()
