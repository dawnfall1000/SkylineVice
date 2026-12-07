"""Four C11 alias calls: original bytes, checked attach, emitted x64."""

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
import os
from pathlib import Path
import struct
import sys

from installers.sched.attach_ps5_row188_189 import _pe
from tests.prim.test_ps5_prim_agcdirect import observations

ROOT = Path(os.environ.get("SKYLINEVICE_FIXTURE_REPO", _SV_ROOT))

OUT = ROOT / 'target/wk-postweather'


def test_four_c11_aliases():
    from installers.sched.attach_ps5_row180_post_weather import ANCHORS, CUTS, EXPORTS, READS, RETIRES, install_row180_post_weather
    expected = {a: bytes.fromhex(h) for a, h in (ANCHORS | CUTS | READS | RETIRES).items()}
    for path, is_elf in ((ROOT/'_decomp/ps5-retail/eboot.elf', True),
                         (ROOT/'target/ps5-boot-current/retail.exe', False),
                         (ROOT/'target/ps5-boot-current/retail.exe', False)):
        windows = list(expected.items())
        got = observations(path, is_elf, [(a, len(b)) for a, b in windows])
        assert got == [b for _, b in windows], (path, [hex(a) for (a,b), g in zip(windows, got) if b != g])
    srva, iat, mock, state, entry = 0x10000000, 0x0F100000, 0x0F110000, 0x0F120000, 0x0F130000
    def run(data, active=True):
        blob, patches = bytearray(), []
        try:
            install_row180_post_weather(blob, srva, lambda n: iat if n == EXPORTS[0] else None,
                lambda *p: patches.append(p), lambda rva, n: data[rva-0x10000][:n], enable=active)
        except ValueError:
            assert not blob and not patches
            raise
        return blob, patches
    assert run(expected, False) == (bytearray(), [])
    for addr, old in expected.items():
        for idx in {0, len(old)-1}:
            b = bytearray(old); b[idx] ^= 1
            try:
                run({**expected, addr: b})
            except ValueError:
                continue
            raise AssertionError(f'mutated {addr:x}+{idx} accepted')
    code, patches = run(expected)
    assert len(patches) == len(CUTS) + len(READS) + len(RETIRES)
    k = c.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = c.c_void_p, c.c_size_t, c.c_ulong
    k.AddVectoredExceptionHandler.argtypes = c.c_ulong, c.c_void_p
    k.AddVectoredExceptionHandler.restype = c.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = (c.c_void_p,)
    image = k.VirtualAlloc(None, 0x10100000, 0x2000, 0x04)
    assert image
    def emit(at, raw, prot=0x40):
        raw = bytes.fromhex(raw) if isinstance(raw, str) else bytes(raw)
        assert k.VirtualAlloc(image+at, len(raw), 0x1000, prot)
        c.memmove(image+at, raw, len(raw))
    def rel(op, at, target):
        op = bytes.fromhex(op)
        return op+struct.pack('<i',target-at-len(op)-4)
    def imm(op, value): return bytes.fromhex(op)+struct.pack('<Q', value)
    emit(srva, code); emit(iat, struct.pack('<Q', image+mock), 4)
    emit(state, bytes(80), 4)
    cells = (c.c_uint64*10).from_address(image+state)
    # Record bridge arguments, then return the requested status.
    emit(mock, rel('488d05',mock,state)+bytes.fromhex('488978084889701048895018488948204c8940288b00c3'))
    stock = '4c8b14244c895030488978384889704048895048b813000000c3'
    for a in (0x01BC9700, 0x01BC9780):
        emit(_pe(a), rel('488d05',_pe(a),state)+bytes.fromhex(stock))
    epilogue = '4889ec5d5e5fc3'
    trap_resume = entry+0x800
    emit(trap_resume, 'b8db000000'+epilogue)
    traps = set()
    for idx, (site, _, dst, opcode) in enumerate(patches):
        assert opcode == b'\xe9'
        emit(site, rel('e9', site, dst)); emit(site+len(bytes.fromhex(patches[idx][1])), epilogue)
        end = patches[idx+1][2] if idx+1 < len(patches) else srva+len(code)
        assert code[end-srva-2:end-srva] == b'\x0f\x0b'
        traps.add(image+end-2)
    hits = []
    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def veh(info):
        rip = c.c_uint64.from_address(info[1]+0xF8)
        if c.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value not in traps: return 0
        hits.append(rip.value); rip.value = image+trap_resume; return -1
    cookie = k.AddVectoredExceptionHandler(1, veh)
    assert cookie
    try:
        for idx, (site, *_rest) in enumerate(patches[:len(CUTS)]):
            at = entry+idx*0x80
            def invoke(matched):
                b = bytes.fromhex('5756554889e54883ec10')
                b += imm('48b8', image+(_pe(0x064D69D5) if matched else 0x1234))
                # Preserve actual Win64 return word: save a synthetic frame above this frame.
                b += bytes.fromhex('504883ec084889e5')  # [rbp+8] is exact outer return
                b += imm('48bf', 0x1122330444332211)+imm('48be', 0x6733445566778899)+imm('48ba', 0x3533223344556688)
                b += rel('e9', at+len(b), site)
                emit(at,b)
                return c.WINFUNCTYPE(c.c_uint64)(image+at)()
            # Undo our synthetic frame first in every return path.
            tail = '488d65205d5e5fc3'
            emit(site+5, tail); emit(trap_resume, 'b8db000000'+tail)
            cells[0] = 1
            assert invoke(True) == 0
            assert list(cells[1:6]) == [image, site-0x10000, 0x1122330444332211,
                                              0x6733445566778899, 0x3533223344556688]
            cells[0] = 0
            assert invoke(True) == 0x13
            assert list(cells[6:10]) == [image+site+5, 0x1122330444332211,
                                                  0x6733445566778899, 0x3533223344556688]
            cells[0] = 1; cells[1] = 0
            assert invoke(False) == 0x13 and cells[1] == 0
            cells[0] = 2
            assert invoke(True) == 0xdb
        reg_to_rax = {13: "4c89e8", 12: "4c89e0", 8: "4c89c0", 9: "4c89c8", 15: "4c89f8"}
        epilogue = '415f415e415d415cc3'
        emit(trap_resume, 'b8db000000'+epilogue)
        root = 0x1122330444332211
        for idx, (site, original, dst, _) in enumerate(patches[len(CUTS):], start=len(CUTS)):
            raw = bytes.fromhex(original)
            assert raw[:2] == b"\x4c\x8b" and raw[2] & 0xC7 == 5
            reg = 8 + ((raw[2] >> 3) & 7)
            emit(site, rel("e9", site, dst))
            cell = site + 7 + struct.unpack_from('<i', raw, 3)[0]
            at = entry+idx*0x80
            b = bytes.fromhex('4154415541564157') + imm('49be', root)
            emit(at, b + rel('e9', at+len(b), site))
            emit(site+7, reg_to_rax[reg]+epilogue)
            invoke = c.WINFUNCTYPE(c.c_uint64)(image+at)
            emit(cell, struct.pack('<Q', 0x0123456789ABCDEF), 4)
            cells[0] = 0
            assert invoke() == 0x0123456789ABCDEF
            assert list(cells[1:6]) == [image, site-0x10000,
                                       root if site-0x10000 in RETIRES else 0, 0, 0]
            emit(cell, bytes(8), 4)
            cells[0] = 1
            assert invoke() == 0
            cells[0] = 2
            assert invoke() == 0xdb
        assert set(hits) == traps
    finally:
        k.RemoveVectoredExceptionHandler(cookie)
        k.VirtualFree(image, 0, 0x8000)
    print('ELF/baseline/r13 and mutation checks; 12 emitted x64 producer/access/teardown paths')


if __name__ == '__main__':
    test_four_c11_aliases()
    if len(sys.argv) == 2:
        pe = Path(sys.argv[1])
        from installers.sched.attach_ps5_row180_post_weather import CUTS, READS, RETIRES
        sites = CUTS | READS | RETIRES
        assert observations(pe, False, [(a, 1) for a in sites]) == [b'\xe9'] * len(sites)
        print(f'{pe.name}: {len(sites)} attached JMPs read back')
