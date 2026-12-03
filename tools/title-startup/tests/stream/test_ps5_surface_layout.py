"""Offline retail selector parity and Rust CPU/GPU fixture runner; no title launch."""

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
import ctypes as C
import mmap
from pathlib import Path
import struct
import subprocess

import installers.stream.attach_ps5_surface_layout as edge
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
PE = ROOT / 'target/ps5-boot-current/retail.exe'


def preflight():
    with ELF.open('rb') as fe, PE.open('rb') as fp, \
            mmap.mmap(fe.fileno(), 0, access=mmap.ACCESS_READ) as ei, \
            mmap.mmap(fp.fileno(), 0, access=mmap.ACCESS_READ) as pi:
        readelf, readpe = readers(ei, pi)
        for va, stock in (edge.ENTRY, *edge.ANCHORS):
            expected = bytes.fromhex(stock)
            if readelf(edge._pe(va), len(expected)) != expected or readpe(edge._pe(va), len(expected)) != expected:
                raise AssertionError(f'preflight mismatch at {va:#x}')
    print('ELF and PE: five selector windows match')


def x64(dll):
    module = C.WinDLL(str(dll.resolve()))
    export = C.cast(module.skylinevice_surface_select_mode, C.c_void_p).value
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = C.c_void_p, C.c_size_t, C.c_ulong
    k.FlushInstructionCache.argtypes = C.c_void_p, C.c_void_p, C.c_size_t
    base = k.VirtualAlloc(None, 0x3000, 0x3000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())
    site = edge._pe(edge.ENTRY[0]); low = site - 0x100
    scene_rva, iat_rva = low+0x1000, low+0x2100
    def put(rva, data):
        C.memmove(base+rva-low, data, len(data))
    def jmp(at, to):
        return b'\xe9' + struct.pack('<i', to-at-5)
    anchors = dict((edge.ENTRY,*edge.ANCHORS))
    def exact_bytes(rva, n):
        return bytes.fromhex(anchors[rva-0x10000])[:n]
    try:
        for va in (edge.ENTRY[0],0x2198cb,0x21992e):
            put(edge._pe(va), bytes.fromhex(anchors[va]))
        # Win64 synthetic entry: stock R15 holds the engine record and R14B
        # holds usage. EAX is the kind preloaded by the original jump table.
        prefix = bytes.fromhex('415641574989cf4189d6410fb64706')
        put(low,prefix+jmp(low+len(prefix),site))
        put(edge._pe(edge.CONTINUE),bytes.fromhex('89c8415f415ec3'))
        put(iat_rva, struct.pack('<Q',export))
        call = C.WINFUNCTYPE(C.c_uint32,C.c_void_p,C.c_uint32)(base)
        record = (C.c_uint8*14)()
        cases = [(kind, explicit, flags, usage) for kind in range(6)
                 for explicit in (0,1,2,5,9,24,27,254,255)
                 for flags in (0,0x800,0x1000,0x1800,0xffff)
                 for usage in range(0,256,7)]
        def run(case):
            kind, explicit, flags, usage = case
            record[6],record[8],record[11],record[12] = kind,explicit,flags&255,flags>>8
            return call(record,usage)
        k.FlushInstructionCache(C.c_void_p(-1),base,0x3000)
        expected = [run(case) for case in cases]
        code = bytearray()
        edge.install_surface_layout(code,scene_rva,lambda _: iat_rva,
            lambda at,stock,target,_op: put(at,jmp(at,target).ljust(len(stock)//2,b'\x90')),exact_bytes)
        put(scene_rva,bytes(code))
        k.FlushInstructionCache(C.c_void_p(-1),base,0x3000)
        for c, value in zip(cases,expected):
            assert run(c)==value,(c,value)
        print(f'{len(cases)} x64 retail-versus-detour cases')
    finally:
        k.VirtualFree(base,0,0x8000)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--dll', type=Path)
    p.add_argument('--fixture', type=Path, help='Rust test executable built from startup_surface_layout_fixture.rs')
    args = p.parse_args()
    preflight()
    if args.dll:
        x64(args.dll)
    if args.fixture:
        subprocess.run([args.fixture.resolve(), '--nocapture'], check=True)
