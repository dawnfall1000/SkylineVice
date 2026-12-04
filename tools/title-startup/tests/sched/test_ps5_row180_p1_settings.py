"""Offline PE preflight and emitted Windows x64 tests; no title execution."""

import csv
import ctypes as c
import os
from pathlib import Path
import struct

from tests.prim.test_ps5_prim_agcdirect import observations

ROOT = Path(os.environ.get('SKYLINEVICE_FIXTURE_REPO', 'D:/SkylineVice'))
BIAS = 0x10000


def test_guard():
    from installers.sched.attach_ps5_row180_p1_settings import ANCHORS, CUTS, install_row180_p1_settings

    windows = {va: bytes.fromhex(h) for va, h in (ANCHORS | CUTS).items()}
    for path, is_elf in ((ROOT/'_decomp/ps5-retail/eboot.elf', True),
                         (ROOT/'target/ps5-boot-current/retail.exe', False),
                         (ROOT/'target/ps5-boot-current/retail.exe', False)):
        got = observations(path, is_elf, [(va, len(raw)) for va, raw in windows.items()])
        assert got == list(windows.values()), (path, [hex(a) for (a,b),g in zip(windows.items(),got) if b != g])
    with (ROOT/'target/wk-integ-r17/r17-app-windows.tsv').open(newline='') as f:
        for row in csv.DictReader(f, delimiter='\t'):
            lo = int(row['pe_rva'], 16)
            hi = lo + int(row['bytes'])
            for va, raw in windows.items():
                assert not (lo < va+BIAS+len(raw) and va+BIAS < hi), (row, hex(va))

    scene = 0x10000000
    def generate(source, *, enable=True):
        code, sites = bytearray(), []
        def read(at, n):
            return source[at-BIAS][:n]
        try:
            install_row180_p1_settings(code, scene, lambda *args: sites.append(args), read, enable=enable)
        except ValueError:
            assert not code and not sites
            raise
        return code, sites
    assert generate(windows, enable=False) == (bytearray(), [])
    for a, raw in windows.items():
        for i in {0, len(raw)-1}:
            changed = raw[:i]+bytes([raw[i]^1])+raw[i+1:]
            try:
                generate({**windows, a: changed})
            except ValueError:
                continue
            raise AssertionError(f'mutated {a:#x}+{i} accepted')
    code, sites = generate(windows)
    assert [a-BIAS for a, *_ in sites] == list(CUTS)
    assert all(op == b'\xe9' for _, _, _, op in sites)

    k = c.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = c.c_void_p, c.c_size_t, c.c_ulong
    k.AddVectoredExceptionHandler.argtypes = c.c_ulong, c.c_void_p
    k.AddVectoredExceptionHandler.restype = c.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = (c.c_void_p,)
    image = k.VirtualAlloc(None, scene+0x1000, 0x2000, 4)
    assert image
    def write(at, raw):
        assert k.VirtualAlloc(image+at, len(raw), 0x1000, 0x40)
        c.memmove(image+at, bytes(raw), len(raw))
    def rel(op, at, target):
        return op+struct.pack('<i', target-at-len(op)-4)
    entry, handler, leaf = 0x01000000, 0x01000100, 0x01000200
    epilogue = bytes.fromhex('4883c4085f415ec3')
    hits = []
    traps = {image+scene+i for i in range(len(code)-1) if code[i:i+2] == b'\x0f\x0b'}
    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def veh(info):
        rip = c.c_uint64.from_address(info[1]+0xF8)
        if c.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value not in traps:
            return 0
        hits.append(rip.value)
        rip.value = image+handler
        return -1
    cookie = k.AddVectoredExceptionHandler(1, veh)
    assert cookie
    try:
        write(scene, code)
        for at, orig, target, op in sites:
            write(at, rel(op, at, target).ljust(len(bytes.fromhex(orig)), b'\x90'))
        # Real comparison, either dispatch arm, and add of the inner settings offset.
        write(0x064D6971+BIAS, windows[0x064D6971])
        write(0x064D6981+BIAS, bytes.fromhex('4981c6100400004c89f0')+epilogue)
        write(0x064D92C2+BIAS, windows[0x064D92C2])
        p = bytes.fromhex('4156574883ec084889c8')  # Win64 RCX -> stock holder RAX
        p += rel(b'\x48\x8d\x0d', entry+len(p), 0x01D2B6B0+BIAS)
        write(entry, p+rel(b'\xe9', entry+len(p), sites[0][0]))
        write(handler, bytes.fromhex('b8d7000000')+epilogue)
        invoke = c.WINFUNCTYPE(c.c_uint64, c.c_uint64)(image+entry)
        holder, receiver, table = (c.c_uint64*2)(), (c.c_uint64*1)(), (c.c_uint64*11)()
        assert invoke(0) == 0xd7
        assert invoke(c.addressof(holder)) == 0xd7
        holder[1] = c.addressof(receiver)
        assert invoke(c.addressof(holder)) == 0xd7
        receiver[0] = c.addressof(table)
        assert invoke(c.addressof(holder)) == 0xd7
        table[10] = image+0x01D2B6B0+BIAS
        assert invoke(c.addressof(holder)) == c.addressof(receiver)+0x808+0x410
        table[10] = image+leaf
        # Foreign vtable target returns the original receiver only if it receives
        # both the SysV argument and the exact stock CALL return word.
        p = rel(b'\x48\x8d\x05', leaf, 0x064D92C7+BIAS)
        p += bytes.fromhex('4839042475054889f8c39031c0c3')
        write(leaf, p)
        assert invoke(c.addressof(holder)) == c.addressof(receiver)+0x410
        write(leaf, bytes.fromhex('31c0c3'))
        assert invoke(c.addressof(holder)) == 0xd7
        assert len(hits) == 5 and set(hits) == traps
    finally:
        k.RemoveVectoredExceptionHandler(cookie)
        assert k.VirtualFree(image, 0, 0x8000)


if __name__ == '__main__':
    test_guard()
    print('P1: 5 null traps, 2 stock rejoins, mutation preflight and r17 inventory passed')
