"""Preflight the agcdirect windows and execute both emitted AMD64 thunks."""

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


import ctypes as c
import csv
import mmap
import struct
from pathlib import Path

from installers.prim.attach_ps5_prim_agcdirect import CLEANUP, CLEANUP2, INSTALLED, WEAK, WINDOWS, emit_guard
from installers.sched.attach_ps5_row188_189 import _pe

ROOT = _SV_ROOT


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
    # Coverage changes as producers gain owners. Test the classification and
    # disjointness, not a stale uncovered-row total for one census revision.
    assert frame and classified
    assert len({r['producer_va'] for r in agc+frame}) == len(agc) + len(frame)
    imports = sum(dst in boundary for _, dst in classified)
    effect_calls = sum(dst == 0x03948FC0 for _, dst in classified)
    assert 0 < imports < len(agc) and imports + effect_calls == len(agc)
    print(f'census: {len(agc) + len(frame)} distinct uncovered rows; '
          f'AGC label = {imports} actual imports + {effect_calls} CPU effect calls')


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
    entry2, cleanup2, iat2, state = 0x1a000, 0x1c000, 0x1e000, 0x20000
    weak_code = emit_guard(weak, WEAK, iat)
    clean_code, clean2_code = emit_guard(cleanup, CLEANUP, iat), emit_guard(cleanup2, CLEANUP2, iat)
    assert all(x.endswith(b'\x0f\x0b') for x in (weak_code, clean_code, clean2_code))
    # Cleanup thunks pass `which` in ESI (0: AF8D9F0/01A1E581, 1: AF8D9F8/01A1E58D).
    assert b'\xbe\x00\x00\x00\x00' in clean_code and b'\xbe\x01\x00\x00\x00' in clean2_code
    emit(weak, weak_code)
    emit(cleanup, clean_code)
    emit(cleanup2, clean2_code)
    emit(iat, struct.pack('<Q', image+mock), 0x04)
    emit(_pe(0x01A1E53C), bytes.fromhex('b8001100000f94c0c3'))  # preserve/observe ZF
    emit(_pe(0x01A1E5C9), bytes.fromhex('b8002200000f95c0c3'))
    emit(_pe(0x01A1E581), bytes.fromhex('4889f85fc3'))  # observe replayed RDI, restore Windows ABI
    emit(_pe(0x01A1E58D), bytes.fromhex('4889f85fc3'))
    emit(_pe(0x0AF8D9F0), struct.pack('<Q', 0x76543210), 0x04)
    emit(_pe(0x0AF8D9F8), struct.pack('<Q', 0x00fedcba), 0x04)
    emit(entry, bytes.fromhex('57e9') + struct.pack('<i', cleanup-entry-6))
    emit(entry2, bytes.fromhex('57e9') + struct.pack('<i', cleanup2-entry2-6))
    emit(entry+0x100, bytes.fromhex('b844000000c3'))
    emit(entry+0x200, bytes.fromhex('5fb855000000c3'))
    emit(entry2+0x200, bytes.fromhex('5fb866000000c3'))
    traps = {image+weak+len(weak_code)-2: entry+0x100,
             image+cleanup+len(clean_code)-2: entry+0x200,
             image+cleanup2+len(clean2_code)-2: entry2+0x200}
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
        assert run(weak) == 0x44 and run(entry) == 0x55 and run(entry2) == 0x66 and len(hits) == 3
        emit(mock, bytes.fromhex('31c0b001c3'))
        assert run(weak) == 0x2201 and run(entry) == 0x76543210 and run(entry2) == 0x00fedcba and len(hits) == 3
        # `which` reaches the export in ESI and RDI carries the image base. The
        # mock records both, then accepts.
        emit(state, bytes(16), 0x04)
        # mov rax,imm64; mov [rax],rdi; mov [rax+8],esi; mov al,1; ret
        emit(mock, bytes.fromhex('48b8') + struct.pack('<Q', image+state) +
             bytes.fromhex('488938897008b001c3'))
        assert run(entry) == 0x76543210 and run(entry2) == 0x00fedcba
        assert c.c_uint64.from_address(image+state).value == image
        assert c.c_uint32.from_address(image+state+8).value == 1  # last call was entry2 (which=1)
        assert run(entry) == 0x76543210
        assert c.c_uint32.from_address(image+state+8).value == 0
        assert len(hits) == 3
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: weak arm, both cleanup loads (which=0/1) stock replay and exact native UD2s verified')


if __name__ == '__main__':
    assert INSTALLED == (WEAK, CLEANUP, CLEANUP2)
    preflight()
    fixture()
