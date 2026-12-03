"""Byte and executable x64 fixture for the opt-in row 180 shadowZCM guard."""

import argparse
import ctypes as c
import csv
from pathlib import Path
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_p5_shadowzcm import (
    ANCHORS, EXPORTS, LOOKUP, OWNER_RETURN, WINDOWS, install_row180_p5_shadowzcm,
)
from tests.prim.test_ps5_prim_agcdirect import observations

EXPECTED = {a: bytes.fromhex(h) for a, h in (WINDOWS | ANCHORS).items()}
SCENE, IAT, MOCK, STATE, ENTRY = 0x10000000, 0x0F100000, 0x0F110000, 0x0F120000, 0x0F130000


def install(data, *, enable=True, code=None, patches=None):
    if code is None:
        code = bytearray()
    if patches is None:
        patches = []
    install_row180_p5_shadowzcm(code, SCENE, {EXPORTS[0]: IAT}.__getitem__,
                               lambda *p: patches.append(p),
                               lambda rva, n: data[rva-0x10000][:n], enable=enable)
    return code, patches


def preflight(root):
    elf = root / '_decomp/ps5-retail/eboot.elf'
    r17 = root / 'target/wk-integ-r17'
    for path in (elf, root / 'target/ps5-boot-current/retail.exe', r17 / 'retail.exe'):
        actual = observations(path, path == elf, [(a, len(b)) for a, b in EXPECTED.items()])
        assert dict(zip(EXPECTED, actual, strict=True)) == EXPECTED, path
    assert install({}, enable=False) == (bytearray(), [])
    with (r17 / 'r17-app-windows.tsv').open(newline='', encoding='utf-8') as f:
        baseline = list(csv.DictReader(f, delimiter='\t'))
    assert baseline
    for row in baseline:
        pos, count = int(row['pe_rva'], 16), int(row['bytes'])
        assert all(pos+count <= _pe(a) or _pe(a)+len(EXPECTED[a]) <= pos for a in WINDOWS), row
    for a, original in EXPECTED.items():
        for i in range(len(original)):
            bad = bytearray(original)
            bad[i] ^= 1
            code, patches = bytearray(b'sentinel'), [None]
            try:
                install(EXPECTED | {a: bad}, code=code, patches=patches)
            except ValueError:
                assert code == b'sentinel' and patches == [None]
            else:
                raise AssertionError(f'accepted mismatch at {a:#x}+{i}')
    print(f'ELF, baseline, r17: {len(WINDOWS)} windows, {len(ANCHORS)} anchors, {len(baseline)} windows compared; every byte mutation rejected atomically')


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    image = k32.VirtualAlloc(None, 0x10100000, 0x2000, 0x04)
    assert image
    code, patches = install(EXPECTED)

    def emit(at, raw, prot=0x40):
        raw = bytes.fromhex(raw) if isinstance(raw, str) else bytes(raw)
        assert k32.VirtualAlloc(image+at, len(raw), 0x1000, prot)
        c.memmove(image+at, raw, len(raw))

    def asm(at, build):
        t = _Thunk(at, at, '', {})
        t.code.clear()
        build(t)
        emit(at, t.finish()[:t.labels['reject']-at])

    def bridge(t):
        t.rel('4c8d15', STATE)
        t.emit('49897a08498972104989521849894a2041ff4228418b02c3')

    def lookup(t):
        t.rel('4c8d15', STATE)
        t.emit('4c8b1c244d895a3049897a384d89724049894248410f924250b8aa000000c3')

    emit(SCENE, code)
    emit(IAT, struct.pack('<Q', image+MOCK), 0x04)
    emit(STATE, bytes(96), 0x04)
    asm(MOCK, bridge)
    asm(_pe(LOOKUP), lookup)
    cells = (c.c_uint64 * 12).from_address(image+STATE)
    wrapper = c.c_uint64(0x8877665544332211)
    addr = c.addressof(wrapper)
    cleanup = '415e5dc3'  # restore Win64 nonvolatiles
    trap_exit = ENTRY+0x800
    emit(trap_exit, 'b8db000000'+cleanup)
    traps = set()
    for idx, (site, raw, dst, _) in enumerate(patches):
        end = patches[idx+1][2] if idx+1 < len(patches) else SCENE+len(code)
        assert code[end-SCENE-2:end-SCENE] == b'\x0f\x0b'
        traps.add(image+end-2)
        emit(site, b'\xe9'+struct.pack('<i', dst-site-5)+b'\x90'*(len(raw)//2-5)+bytes.fromhex(cleanup))

    hit = []

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def veh(info):
        rip = c.c_uint64.from_address(info[1]+0xF8)
        if c.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value not in traps:
            return 0
        hit.append(rip.value)
        rip.value = image+trap_exit
        return -1

    def run(site, owner, ptr, draw_hash):
        def setup(t):
            t.emit('554156')
            t.rel('488d05', _pe(OWNER_RETURN) if owner else ENTRY)
            # Keep synthetic [rbp+8] above _SAVE, below the saved nonvolatiles.
            t.emit('4883ec10488d6c240048894508')
            t.emit(b'\x48\xb8'+struct.pack('<Q', ptr))
            t.emit(b'\xbf'+struct.pack('<I', draw_hash)+b'\xf9') # EDI and carry sentinel
            t.rel('e9', site)
        asm(ENTRY, setup)
        return c.WINFUNCTYPE(c.c_uint64)(image+ENTRY)()

    # Both continuations undo the local stack reservation as the original frame would.
    for site, raw, _, _ in patches:
        emit(site+len(raw)//2, '4883c410'+cleanup)
    emit(trap_exit, 'b8db0000004883c410'+cleanup)
    cookie = k32.AddVectoredExceptionHandler(1, veh)
    assert cookie
    try:
        for (site, raw, _, _), draw_hash in zip(patches, (0xf3136c1c, 0x090317e9), strict=True):
            cells[5] = 0
            cells[0] = 3  # would refuse if the bridge were incorrectly reached
            assert run(site, False, addr, draw_hash) == 0xAA and cells[5] == 0
            assert list(cells[6:11]) == [image+site+len(raw)//2, draw_hash, wrapper.value, addr, 1]
            cells[0] = 0
            assert run(site, True, addr, draw_hash) == 0xAA and cells[5] == 1
            assert list(cells[1:5]) == [image, image+_pe(OWNER_RETURN), addr, wrapper.value]
            assert list(cells[6:11]) == [image+site+len(raw)//2, draw_hash, wrapper.value, addr, 1]
            for status, ptr, value in ((1, 0, 0), (2, addr, 0), (3, addr, 0x88776655)):
                wrapper.value = value
                cells[0], cells[6] = status, 0
                assert run(site, True, ptr, draw_hash) == 0xDB and cells[6] == 0
                assert list(cells[1:5]) == [image, image+_pe(OWNER_RETURN), ptr, value]
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)
    assert len(hit) == 6 and set(hit) == traps
    print('x64: exact stock return, RAX/R14/hash/flags and foreign no-call; 6 owner-qualified traps across both draws')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', type=Path, default=Path('D:/SkylineVice'))
    preflight(parser.parse_args().root)
    fixture()
