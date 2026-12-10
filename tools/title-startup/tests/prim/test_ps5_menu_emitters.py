"""Validate byte windows and exercise the emitted x64 entry thunks (no title boot)."""

import argparse
import ctypes as C
import mmap
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.prim import attach_ps5_menu_emitters as cut
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes


def preflight(root):
    windows = cut.WINDOWS + cut.ANCHORS
    for path, reader in [(root / '_decomp/ps5-retail/eboot.elf', lambda buf, r, n: elf_bytes(buf, r - 0x10000, n)),
                         (root / 'target/ps5-boot-current/retail.exe', pe_bytes)]:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
            read = lambda r, n: reader(data, r, n)
            scene, patches = bytearray(), []
            args = (0x0A000000, lambda _: 0x0A001000)
            assert cut.install_menu_emitters(scene, *args, lambda *p: patches.append(p), read) == len(cut.ALL_ENTRIES)
            assert [p[0] for p in patches] == [cut._pe(x) for x in cut.ALL_ENTRIES]
            for va, _ in windows:
                spot = cut._pe(va)
                def corrupt(r, n):
                    value = read(r, n)
                    return bytes([value[0] ^ 1]) + value[1:] if spot == r else value
                code, writes = bytearray(), []
                try:
                    cut.install_menu_emitters(code, *args, lambda *p: writes.append(p), corrupt)
                except ValueError:
                    assert not code and not writes
                else:
                    raise AssertionError(f'accepted corrupt window {va:#x}')
        print(f'{path.name}: {len(cut.ALL_ENTRIES)} entry windows and {len(cut.ANCHORS)} anchors checked')


def block_entries():
    """te3ff: the seven block-scope cuts are the E14 indirect emitters, disjoint from the four
    existing entry cuts, and share the verified 8-byte prologue."""
    assert cut.BLOCK_ENTRIES == (0x000115B0, 0x00014620, 0x00071980, 0x001279C0, 0x002C73E0, 0x00923CB0, 0x08535A00)
    assert not set(cut.BLOCK_ENTRIES) & set(cut.ENTRIES)
    assert cut.DIRECT_AUTO in cut.ENTRIES and len(set(cut.ALL_ENTRIES)) == 11
    print('block-scope entries: 7 indirect emitters, distinct from the 4 existing cuts')


def run_x64():
    api = C.WinDLL('kernel32', use_last_error=True)
    api.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_uint32, C.c_uint32]
    api.VirtualAlloc.restype = C.c_void_p
    api.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_uint32]
    api.AddVectoredExceptionHandler.argtypes = [C.c_uint32, C.c_void_p]
    api.AddVectoredExceptionHandler.restype = C.c_void_p
    api.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    # Reserve up to the highest entry (08535A00 lies far above the scratch pages) and commit the
    # scratch window plus each entry's page only.
    span = (max(cut._pe(x) for x in cut.ALL_ENTRIES) + 0x2000 + 0xFFFF) & ~0xFFFF
    base = api.VirtualAlloc(None, max(span, 0xA00000), 0x2000, 0x40)
    assert base
    assert api.VirtualAlloc(base, 0xA00000, 0x1000, 0x40)
    for entry in cut.ALL_ENTRIES:
        assert api.VirtualAlloc(base + (cut._pe(entry) & ~0xFFF), 0x2000, 0x1000, 0x40)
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
        for entry in cut.ALL_ENTRIES:
            site = cut._pe(entry)
            put(SCENE, cut.entry_thunk(SCENE, entry, IAT))
            put(site, b'\xe9' + rel(SCENE, site + 5))
            # Replayed stock body saves the original four GPR arguments, then
            # undoes the original 8-byte prologue before the caller return.
            stock = bytearray()
            for i, op in enumerate(('48893d', '488935', '488915', '48890d', '4c8905')):
                stock += bytes.fromhex(op) + rel(CELL + 0x40 + i * 8, site + 8 + len(stock) + 7)
            put(site + 8, stock + bytes.fromhex('415e415f5db8a0000000c3'))
            ctx, a, b, c, d = 0x1234567887654321, 21, 32, 43, 54
            stub = bytearray.fromhex('5355565741544155415641574881ec58010000')
            for mov, value in zip(('48bf', '48be', '48ba', '48b9', '49b8', '48b8'), (ctx, a, b, c, d, 0x91)):
                stub += bytes.fromhex(mov) + q(value)
            stub += b'\xe8' + rel(site, WRAP + len(stub) + 5)
            put(WRAP, stub + bytes.fromhex('4881c458010000415f415e415d415c5f5e5d5bc3'))
            bridge = bytearray()
            for i, op in enumerate(('48893d', '488935', '488915', '48890d', '4c8905', '4c890d')):
                bridge += bytes.fromhex(op) + rel(CELL + i * 8, BRIDGE + len(bridge) + 7)
            bridge += bytes.fromhex("488b442408488905") + rel(CELL + 48, BRIDGE + len(bridge) + 12)
            for status, expected in ((0, 0xa0), (1, 0x91), (2, 0xd2)):
                put(CELL, bytes(0x80))
                put(BRIDGE, bridge + b'\xb8' + struct.pack('<I', status) + b'\xc3')
                assert C.CFUNCTYPE(C.c_uint64)(base + WRAP)() == expected
                assert struct.unpack('<7Q', C.string_at(base + CELL, 56)) == (base, entry, ctx, a, b, c, d)
                assert struct.unpack('<5Q', C.string_at(base + CELL + 0x40, 40)) == ((ctx, a, b, c, d) if status == 0 else (0,) * 5)
        assert len(traps) == len(cut.ALL_ENTRIES)
    finally:
        api.RemoveVectoredExceptionHandler(token)
        api.VirtualFree(base, 0, 0x8000)
    print('All x64 cuts: exact bridge args, stock replay, native return, focused UD2')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--assets-root', type=Path, default=Path('D:/SkylineVice'))
    parser.add_argument('--offline-only', action='store_true', help='check ELF/PE bytes without executing emitted x64')
    args = parser.parse_args()
    block_entries()
    preflight(args.assets_root)
    if not args.offline_only:
        run_x64()
