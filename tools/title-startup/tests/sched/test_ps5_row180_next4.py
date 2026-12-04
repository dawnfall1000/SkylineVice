"""Retail ELF/r6 preflight, generated x64 execution and optional scratch attach."""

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
import ctypes as c
import json
from pathlib import Path
import struct
import subprocess
import sys

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_next4 import ANCHORS, CREATE, EXPORTS, OWNER_RETURN, RETIRE, WINDOWS, install_row180_next4
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-row180-next4'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
R6 = ROOT / 'target/ps5-boot-current/retail.exe'
EXPECTED = {a: bytes.fromhex(h) for a, h in (WINDOWS | ANCHORS).items()}


def install(data, apply=True, scene_rva=0x10000000, iat_base=0x0F100000):
    blob, patches = bytearray(), []
    install_row180_next4(blob, scene_rva, lambda n: iat_base + 8 * EXPORTS.index(n),
                         lambda *p: patches.append(p),
                         lambda rva, n: data[rva-0x10000][:n], enable=apply)
    return blob, patches


def preflight():
    for path in (ELF, BASELINE, R6):
        data = dict(zip(EXPECTED, observations(path, path == ELF,
                           [(a, len(b)) for a, b in EXPECTED.items()]), strict=True))
        assert data == EXPECTED, (path, [hex(a) for a, b in EXPECTED.items() if b != data[a]])
    assert install(EXPECTED, False) == (bytearray(), [])
    audit = json.loads((R6.parent / 'window-audit.json').read_text(encoding='utf-8'))
    for pos, length, *_ in audit['windows']:
        assert all(pos + length <= _pe(a) or _pe(a) + len(EXPECTED[a]) <= pos for a in WINDOWS)
    for a, old in EXPECTED.items():
        for idx in {0, len(old) - 1}:
            mutated = bytearray(old)
            mutated[idx] ^= 1
            try:
                install({**EXPECTED, a: mutated})
            except ValueError:
                pass
            else:
                raise AssertionError(f'accepted damaged byte {a:#x}+{idx}')
    assert struct.unpack_from('<i', EXPECTED[CREATE], 1)[0] + CREATE + 5 == 0x02F3FB60
    print(f'{len(WINDOWS)} ELF/baseline/r6 windows and {len(ANCHORS)} anchors; no r6 overlap; mutation rejection')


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
    scene_rva, iat, mock, state, entry = 0x10000000, 0x0F100000, 0x0F110000, 0x0F120000, 0x0F130000
    code, patches = install(EXPECTED)

    def emit(at, raw, prot=0x40):
        raw = bytes.fromhex(raw) if isinstance(raw, str) else bytes(raw)
        assert k32.VirtualAlloc(image+at, len(raw), 0x1000, prot)
        c.memmove(image+at, raw, len(raw))

    def rel(op, at, target):
        op = bytes.fromhex(op)
        return op + struct.pack('<i', target-at-len(op)-4)

    def asm(at, build):
        t = _Thunk(at, at, '', {})
        t.code.clear()
        build(t)
        raw = t.finish()[:t.labels['reject']-at]
        emit(at, raw)

    end = '4881c4800000005e5f5dc3'  # reached after real add rsp,0x20
    def restore_all(t, value):
        t.emit(b'\xb8' + struct.pack('<I', value) + bytes.fromhex('4881c4a00000005e5f5dc3'))

    emit(scene_rva, code)
    emit(iat, struct.pack('<QQ', image+mock, image+mock+0x100), 0x04)
    emit(state, bytes(96), 0x04)
    cells = (c.c_uint64 * 12).from_address(image+state)
    for site, _, dst, _ in patches:
        emit(site, rel('e9', site, dst))

    def native(t):
        t.rel('488d05', state)
        t.emit('488978084889701048895018488948204c8940284c8948308b00c3')

    def access(t):
        t.rel('488d05', state)
        t.emit('48897808488970108b00c3')

    def stock(t):
        t.rel('488d05', state)
        t.emit('4c8b14244c8950404c8b5424084c8950484c8b5424104c895050b801000000c3')

    asm(mock, native)
    asm(mock+0x100, access)
    asm(_pe(0x02F3FB60), stock)
    # Execute the original wrapper's stack adjust/test/conditional branch.
    # Its TLS diagnostic body is not run in the test process.
    emit(_pe(CREATE+5), EXPECTED[CREATE+5] + bytes.fromhex('b8f0000000'+end))
    emit(_pe(0x0394FFE3), 'b851000000'+end)

    def wrapper(owner, mode=0):
        def build(t):
            t.emit('5557564881eca0000000488d6c2440488d842490000000488945004c8d48b8')
            t.rel('488d05', _pe(OWNER_RETURN) if owner else entry)
            t.emit('4889450848bf1111222233334444')
            t.emit(b'\xbe'+struct.pack('<I', mode))
            t.emit('bac05d0000b94000000041b80100000048c704240801000048c74424082d00000048c744241000000000')
            t.rel('e9', _pe(CREATE))
        asm(entry, build)
        return c.WINFUNCTYPE(c.c_uint64)(image+entry)()

    create_dst = patches[0][2]
    # A unique UD2 in each emitted fragment; recovery only for those addresses.
    traps = {}
    for idx, (site, _, addr, _) in enumerate(patches):
        stop = patches[idx+1][2] if idx+1 < len(patches) else scene_rva+len(code)
        assert code[addr-scene_rva:stop-scene_rva].count(b'\x0f\x0b') == 1
        traps[image+stop-2] = image+entry+0x100+0x20*idx
        if addr == create_dst:
            asm(entry+0x100+0x20*idx, lambda t: restore_all(t, 0xDB))
        else:
            emit(entry+0x100+0x20*idx, '415e5f5bb8db000000c3')

    hit = []
    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def veh(info):
        rip = c.c_uint64.from_address(info[1]+0xF8)
        if c.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value not in traps:
            return 0
        hit.append(rip.value)
        rip.value = traps[rip.value]
        return -1
    cookie = k32.AddVectoredExceptionHandler(1, veh)
    assert cookie
    try:
        cells[0] = 1
        assert wrapper(True) == 0x51
        assert list(cells[1:7])[:4] == [image, 0x4444333322221111, 0x5dc0, 0x40], list(cells)
        assert cells[5] != 0 and cells[6] == 0x108, list(cells)
        assert wrapper(False) == 0x51
        assert list(cells[8:11]) == [image+_pe(CREATE+5), 0x108, 0x2d], list(cells)
        cells[0] = 3
        assert wrapper(True) == 0xF0
        cells[0] = 2
        assert wrapper(True) == 0xDB
        assert wrapper(True, 1) == 0xDB
        shell = 0x0C62BA98
        emit(_pe(shell), struct.pack('<Q', 0x1122334455667788), 0x04)
        result_regs = ('4c89f0', '4889f8', '4889d8', '4889d8', '4889d8')
        for idx, site in enumerate(tuple(WINDOWS)[1:]):
            emit(_pe(site+7), result_regs[idx]+'415e5f5bc3')
            at = entry+0x300
            p = bytes.fromhex('53574156')
            emit(at, p + rel('e9', at+len(p), _pe(site)))
            run = c.WINFUNCTYPE(c.c_uint64)(image+at)
            cells[0] = 0
            assert run() == 0x1122334455667788 and cells[1] == image
            assert cells[2] == (site == RETIRE)
            cells[0] = 1
            assert run() == 0xDB
        assert len(hit) == 7, hit
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: exact stock return and stack args; native bridge registers, success and false; 7 scoped traps')


def scratch_attach():
    output = OUT / 'next4-scratch.exe'
    output.unlink(missing_ok=True)
    p = OUT / 'snapshot/tools/title-startup/installers/abi/attach_ps5_arena.py'
    log = OUT / 'attach.log'
    with log.open('wb') as f:
        subprocess.run([sys.executable, str(p), str(BASELINE), str(output)], stdout=f, stderr=subprocess.STDOUT, check=True)
    assert observations(output, False, [(a, 1) for a in WINDOWS]) == [b'\xe9'] * len(WINDOWS)
    assert observations(output, False, [(CREATE+5, len(EXPECTED[CREATE+5]))])[0] == EXPECTED[CREATE+5]
    print(f'{output.name}: six JMPs read back, original failure dispatch unchanged')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--attach', action='store_true')
    args = parser.parse_args()
    preflight()
    fixture()
    if args.attach:
        scratch_attach()
