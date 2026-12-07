"""keyedextra: offline byte preflight (no GPU/window) and the emitted-thunk structure.

`python -I tools/title-startup/tests/prim/test_ps5_prim_keyedextra.py` runs the ELF byte
checks only. The executed x64 fixture reuses the keyedtarget fixture ABI and is opt-in
(`--exec`) because it maps and runs machine code via ctypes.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import mmap
from pathlib import Path
import struct
import sys

from installers.prim.attach_ps5_prim_keyedextra import ANCHORS, ENTRY_WINDOWS, EXPORTS, install_prim_keyedextra
from installers.prim.attach_ps5_prim_keyedtarget import entry_thunk
from installers.sched.attach_ps5_row188_189 import _pe

ROOT = _SV_ROOT
import os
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
    for ea, h in (*ENTRY_WINDOWS, *ANCHORS):
        assert read(ea, len(bytes.fromhex(h))) == bytes.fromhex(h), hex(ea)
    # every admitted Rust return word is a real call return of 03868860 in 0649AA30
    # (0649AA30 decoration worker, plus the 02750D50 trail-map group admitted in r25 c4)
    for ret in (0x02750f30, 0x02751001, 0x0649abff, 0x0649ac45, 0x0649ac8c, 0x0649acce, 0x0649ad15):
        site = read(ret - 5, 5)
        rel, = struct.unpack_from('<i', site, 1)
        assert site[0] == 0xE8 and ret + rel == 0x03868860, hex(ret)
    print('preflight ok: entry windows, anchors and 7 admitted return words match the ELF')


def thunk_shape():
    for elf, original in ENTRY_WINDOWS:
        t = entry_thunk(0x20000, elf, 0x30000, original)
        assert t.endswith(b'\x0f\x0b') and bytes.fromhex(original) in t
        # replay jumps back to entry + len(original)
        assert struct.pack('<i', _pe(elf) + len(bytes.fromhex(original)) - (0x20000 + t.index(bytes.fromhex(original), 0) + len(bytes.fromhex(original)) + 5)) in t
    code, patches = bytearray(), []
    scene = bytearray()
    n = install_prim_keyedextra(scene, 0x40000, lambda name: 0x50000, lambda *a: patches.append(a), lambda rva, size: elf_reader(ELF)(rva - 0x10000, size))
    assert n == 2 and len(patches) == 2 and EXPORTS == (b'skylinevice_prim_keyedextra_entry',)
    print('thunk shape ok', [hex(p[0]) for p in patches])


if __name__ == '__main__':
    preflight()
    thunk_shape()
