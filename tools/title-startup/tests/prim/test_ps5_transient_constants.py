"""Validate the 00090520 entry window and exercise the emitted x64 thunk (no title boot)."""

import argparse
import ctypes as C
import mmap
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.prim import attach_ps5_transient_constants as cut
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes


def preflight(root):
    for path, reader in [(root / '_decomp/ps5-retail/eboot.elf', lambda buf, r, n: elf_bytes(buf, r - 0x10000, n)),
                         (root / 'target/ps5-boot-current/retail.exe', pe_bytes)]:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
            read = lambda r, n: reader(data, r, n)
            scene, patches = bytearray(), []
            args = (0x0A000000, lambda _: 0x0A001000)
            assert cut.install_transient_constants(scene, *args, lambda *p: patches.append(p), read) == 1
            assert patches == [(cut._pe(cut.ENTRY), cut.PROLOGUE, 0x0A000000, b'\xe9')]
            window = bytes.fromhex(cut.PROLOGUE + cut.ANCHOR)
            for k in range(len(window)):
                spot = cut._pe(cut.ENTRY) + k
                def corrupt(r, n):
                    value = bytearray(read(r, n))
                    if r <= spot < r + n:
                        value[spot - r] ^= 1
                    return bytes(value)
                code, writes = bytearray(), []
                try:
                    cut.install_transient_constants(code, *args, lambda *p: writes.append(p), corrupt)
                except ValueError:
                    assert not code and not writes
                else:
                    raise AssertionError(f'accepted corrupt byte {k}')
        print(f'{path.name}: 00090520 entry window checked')


def run_x64():
    api = C.WinDLL('kernel32', use_last_error=True)
    api.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_uint32, C.c_uint32]
    api.VirtualAlloc.restype = C.c_void_p
    api.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_uint32]
    api.AddVectoredExceptionHandler.argtypes = [C.c_uint32, C.c_void_p]
    api.AddVectoredExceptionHandler.restype = C.c_void_p
    api.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    base = api.VirtualAlloc(None, 0xA00000, 0x3000, 0x40)
    assert base
    SCENE, WRAP, BRIDGE, IAT, CELL, LAND = range(0x980000, 0x986000, 0x1000)
    q = lambda x: struct.pack('<Q', x)
    rel = lambda dst, end: struct.pack('<i', dst - end)
    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))
    put(IAT, q(base + BRIDGE))
    put(LAND, bytes.fromhex('b8d2000000c3'))
    traps = []
    VEH = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))
    @VEH
    def handler(info):
        if C.c_uint32.from_address(info[0]).value != 0xc000001d:
            return 0
        rip = C.c_uint64.from_address(info[1] + 0xf8)
        if not (base + SCENE <= rip.value < base + SCENE + 0x1000):
            return 0
        traps.append(rip.value)
        rip.value = base + LAND
        return -1
    token = api.AddVectoredExceptionHandler(1, handler)
    assert token
    try:
        site = cut._pe(cut.ENTRY)
        put(SCENE, cut.entry_thunk(SCENE, IAT))
        put(site, b'\xe9' + rel(SCENE, site + 5))
        # Replayed stock body records the four guest arguments, undoes the 8-byte prologue and
        # returns 0xa0 (the stock pointer stand-in).
        stock = bytearray()
        for i, op in enumerate(('48893d', '488935', '488915', '48890d')):
            stock += bytes.fromhex(op) + rel(CELL + 0x40 + i * 8, site + 8 + len(stock) + 7)
        put(site + 8, stock + bytes.fromhex('415e415f5db8a0000000c3'))
        ctx, slot, src, size = 0x1234567887654321, 0x16, 0x7700_0000_1000, 0x40
        stub = bytearray.fromhex('5355565741544155415641574881ec58010000')
        for mov, value in zip(('48bf', '48be', '48ba', '48b9', '48b8'), (ctx, slot, src, size, 0x91)):
            stub += bytes.fromhex(mov) + q(value)
        stub += b'\xe8' + rel(site, WRAP + len(stub) + 5)
        put(WRAP, stub + bytes.fromhex('4881c458010000415f415e415d415c5f5e5d5bc3'))
        bridge = bytearray()
        for i, op in enumerate(('48893d', '488935', '488915', '48890d', '4c8905', '4c890d')):
            bridge += bytes.fromhex(op) + rel(CELL + i * 8, BRIDGE + len(bridge) + 7)
        # status 0 = stock replay (0xa0), 1 = native (caller sees 0), 2 = focused UD2 (0xd2).
        for status, expected in ((0, 0xa0), (1, 0), (2, 0xd2)):
            put(CELL, bytes(0x80))
            put(BRIDGE, bridge + b'\xb8' + struct.pack('<I', status) + b'\xc3')
            assert C.CFUNCTYPE(C.c_uint64)(base + WRAP)() == expected, status
            assert struct.unpack('<6Q', C.string_at(base + CELL, 48)) == (base, ctx, slot, src, size, base + WRAP + len(stub))
            assert struct.unpack('<4Q', C.string_at(base + CELL + 0x40, 32)) == ((ctx, slot, src, size) if status == 0 else (0,) * 4)
        assert len(traps) == 1
    finally:
        api.RemoveVectoredExceptionHandler(token)
        api.VirtualFree(base, 0, 0x8000)
    print('00090520 cut: exact bridge args, stock replay, native return 0, focused UD2')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--assets-root', type=Path, default=Path('D:/SkylineVice'))
    parser.add_argument('--offline-only', action='store_true', help='check ELF/PE bytes without executing emitted x64')
    args = parser.parse_args()
    preflight(args.assets_root)
    if not args.offline_only:
        run_x64()
