"""Preflight the agcdirect windows and execute both emitted AMD64 thunks."""

import ctypes as c
import csv
import mmap
import struct
from pathlib import Path

from attach_ps5_prim_agcdirect import CLEANUP, WEAK, WINDOWS, emit_guard
from attach_ps5_row188_189 import _pe

ROOT = Path(__file__).resolve().parents[2]


def observations(path, elf, addresses):
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        if elf:
            phoff, = struct.unpack_from('<Q', data, 32)
            step, n = struct.unpack_from('<HH', data, 54)
            maps = []
            for i in range(n):
                typ, _, off, va, _, size, _, _ = struct.unpack_from('<II6Q', data, phoff + i*step)
                if typ == 1:
                    maps.append((va, size, off))
        else:
            pe, = struct.unpack_from('<I', data, 60)
            n, = struct.unpack_from('<H', data, pe+6)
            opt, = struct.unpack_from('<H', data, pe+20)
            maps = []
            for i in range(n):
                _, va, size, off = struct.unpack_from('<IIII', data, pe+24+opt+i*40+8)
                maps.append((va, size, off))
        result = []
        for ea, size in addresses:
            key = ea if elf else _pe(ea)
            off = next(off+key-va for va, avail, off in maps if va <= key and key+size <= va+avail)
            result.append(bytes(data[off:off+size]))
        return result


def preflight():
    stock = [bytes.fromhex(h) for _, h in WINDOWS]
    ranges = [(va, len(expected)) for (va, _), expected in zip(WINDOWS, stock)]
    paths = [('_decomp/ps5-retail/eboot.elf', True), ('target/ps5-boot-current/retail.exe', False),
             ('target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe', False)]
    for path, is_elf in paths:
        actual = observations(ROOT/path, is_elf, ranges)
        assert actual == stock, (path, actual, stock)
        print(path, [x.hex() for x in actual])
    def tsv(name):
        with (ROOT / 'target/census' / name).open(encoding='utf-8-sig', newline='') as f:
            return list(csv.DictReader(f, delimiter='\t'))
    rows = [r for r in tsv('census.tsv') if r['coverage'] == 'uncovered']
    agc = [r for r in rows if r['sink'].startswith('AGC')]
    frame = [r for r in rows if r['shard'] == 'frame']
    boundary = {int(r['title_import_stub_elf_va'], 16) for r in tsv('boundary.tsv')
                if r['title_import_stub_elf_va'].startswith('0x')}
    def target(r):
        op = bytes.fromhex(r['stock_bytes'])
        assert op[0] == 0xe8
        return int(r['producer_va'], 16)+5+int.from_bytes(op[1:5], 'little', signed=True)
    classified = [(int(r['producer_va'], 16), target(r)) for r in agc]
    assert (len(agc), len(frame)) == (34, 28)
    assert len({r['producer_va'] for r in agc+frame}) == 62
    assert sum(dst in boundary for _, dst in classified) == 7
    assert sum(dst == 0x03948FC0 for _, dst in classified) == 27
    print('census: 62 distinct specified rows; AGC label = 7 actual imports + 27 CPU effect calls')


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    image = k32.VirtualAlloc(None, 0x0afa0000, 0x2000, 0x04)
    assert image
    def emit(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image+rva, len(data), 0x1000, prot)
        c.memmove(image+rva, bytes(data), len(data))
    def run(rva):
        return c.WINFUNCTYPE(c.c_uint64)(image+rva)()
    entry, weak, cleanup, iat, mock = 0x10000, 0x12000, 0x14000, 0x16000, 0x18000
    weak_code, clean_code = emit_guard(weak, WEAK, iat), emit_guard(cleanup, CLEANUP, iat)
    assert weak_code.endswith(b'\x0f\x0b') and clean_code.endswith(b'\x0f\x0b')
    emit(weak, weak_code)
    emit(cleanup, clean_code)
    emit(iat, struct.pack('<Q', image+mock), 0x04)
    emit(_pe(0x01A1E53C), bytes.fromhex('b8001100000f94c0c3'))  # preserve/observe ZF
    emit(_pe(0x01A1E5C9), bytes.fromhex('b8002200000f95c0c3'))
    emit(_pe(0x01A1E581), bytes.fromhex('4889f85fc3'))  # observe replayed RDI, restore Windows ABI
    emit(_pe(0x0AF8D9F0), struct.pack('<Q', 0x76543210), 0x04)
    emit(entry, bytes.fromhex('57e9') + struct.pack('<i', cleanup-entry-6))
    emit(entry+0x100, bytes.fromhex('b844000000c3'))
    emit(entry+0x200, bytes.fromhex('5fb855000000c3'))
    traps = {image+weak+len(weak_code)-2: entry+0x100,
             image+cleanup+len(clean_code)-2: entry+0x200}
    hits = []

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def handle(info):
        exception, context = info[0], info[1]
        code = c.c_uint32.from_address(exception).value
        rip = c.c_uint64.from_address(context+0xF8)  # x64 CONTEXT.Rip
        if code != 0xc000001d or rip.value not in traps:
            return 0
        hits.append(rip.value)
        rip.value = image+traps[rip.value]
        return -1

    cookie = k32.AddVectoredExceptionHandler(1, handle)
    assert cookie
    try:
        emit(mock, b'\x31\xc0\xc3')  # reject, also clobber flags
        emit(_pe(0x0a3e9cc0), bytes(8), 0x04)
        assert run(weak) == 0x1101 and not hits
        emit(_pe(0x0a3e9cc0), b'\x01', 0x04)
        assert run(weak) == 0x44 and run(entry) == 0x55 and len(hits) == 2
        emit(mock, bytes.fromhex('31c0b001c3'))
        assert run(weak) == 0x2201 and run(entry) == 0x76543210 and len(hits) == 2
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: dormant weak arm, live and cleanup stock replay, and exact native UD2s verified')


if __name__ == '__main__':
    preflight()
    fixture()
