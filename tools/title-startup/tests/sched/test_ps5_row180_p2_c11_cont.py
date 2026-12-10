"""P2 C11 continuation cut 0386980E: bytes, readerless proof, checked attach, emitted x64."""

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

import numpy as np

from installers.sched.attach_ps5_row188_189 import _pe
from tests.prim.test_ps5_prim_agcdirect import observations

ROOT = Path(os.environ.get("SKYLINEVICE_FIXTURE_REPO", _SV_ROOT))
MAIN = Path(os.environ.get("SKYLINEVICE_MAIN_REPO", "D:/SkylineVice"))
ELF = MAIN / '_decomp/ps5-retail/eboot.elf'
# Baseline and the r17 integration PE (G4 patched at 038697C1, none at 0386980E).
PES = tuple(p for p in (MAIN / 'target/ps5-boot-current/retail.exe',
                        MAIN / 'target/ps5-boot-current/retail.exe') if p.exists())


def elf_segments(elf):
    phoff, = struct.unpack_from('<Q', elf, 0x20)
    phn, = struct.unpack_from('<H', elf, 0x38)
    out = []
    for i in range(phn):
        t, _fl, off, va, _pa, fs, _ms, _al = struct.unpack_from('<IIQQQQQQ', elf, phoff + i * 56)
        if t == 1:
            out.append((va, off, fs))
    return out


def rip_refs(elf, cell):
    """Every (disp address, tail) whose rip-relative target is `cell` (0..4 imm bytes)."""
    hits = []
    for va, off, fs in elf_segments(elf):
        for phase in range(4):
            n = (fs - phase) // 4
            view = np.frombuffer(elf, dtype='<i4', offset=off + phase, count=n)
            pos = va + phase + 4 * np.arange(n, dtype=np.int64)
            tail = cell - (pos + 4 + view)  # imm bytes this disp would need to reach the cell
            for i in np.nonzero((tail >= 0) & (tail < 5))[0]:
                hits.append((int(pos[i]), int(tail[i])))
    return sorted(hits)


def test_bytes_and_readerless():
    from installers.sched.attach_ps5_row180_p2_c11_cont import ALIAS_REFS, ANCHORS, CUT, CUTS, DEPTH_SITE, EXPORTS, SITE, install_row180_p2_c11_cont
    expected = {a: bytes.fromhex(h) for a, h in (ANCHORS | {va: c[0] for va, c in CUTS.items()}).items()}
    windows = list(expected.items())
    paths = [(ELF, True)] + [(p, False) for p in PES]
    assert len(paths) >= 2, 'need the ELF and at least the baseline PE'
    for path, is_elf in paths:
        got = observations(path, is_elf, [(a, len(b)) for a, b in windows])
        assert got == [b for _, b in windows], (path, [hex(a) for (a, b), g in zip(windows, got) if b != g])
    # The call really is CALL 01BC9780 and 0BF1FB20 has exactly the four known
    # references (prior load, store, teardown load, teardown clear): no reader.
    for va, (_, call, _skip) in CUTS.items():
        assert va + 5 + struct.unpack('<i', expected[va][1:])[0] == call
    elf = ELF.read_bytes()
    refs = rip_refs(elf, 0x0BF1FB20)
    # disp address = instruction end - 4 - tail; instruction starts 3 bytes earlier (REX,op,modrm).
    assert sorted(a - 3 for a, _ in refs) == sorted(ALIAS_REFS), [hex(a - 3) for a, _ in refs]
    srva, iat, = 0x10000000, 0x0F100000
    def run(data, active=True):
        blob, patches = bytearray(), []
        try:
            install_row180_p2_c11_cont(blob, srva, lambda n: iat if n == EXPORTS[0] else None,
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
    assert [p[0] for p in patches] == [_pe(SITE), _pe(DEPTH_SITE)] and all(p[3] == b'\xe9' for p in patches)
    return code, patches, srva, iat


def test_emitted_x64():
    from installers.sched.attach_ps5_row180_p2_c11_cont import CUTS, DEPTH_SITE, EXPORTS, SITE
    code, patches, srva, iat = test_bytes_and_readerless()
    mock, state, entry = 0x0F110000, 0x0F120000, 0x0F130000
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
        return op+struct.pack('<i', target-at-len(op)-4)
    def imm(op, value): return bytes.fromhex(op)+struct.pack('<Q', value)
    emit(srva, code); emit(iat, struct.pack('<Q', image+mock), 4)
    emit(state, bytes(80), 4)
    cells = (c.c_uint64*10).from_address(image+state)
    # Record bridge arguments, then return the requested status.
    emit(mock, rel('488d05', mock, state)+bytes.fromhex('488978084889701048895018488948204c8940288b00c3'))
    stock = '4c8b14244c895030488978384889704048895048b813000000c3'
    for _, call, _skip in CUTS.values():
        emit(_pe(call), rel('488d05', _pe(call), state)+bytes.fromhex(stock))
    epilogue = '4889ec5d5e5fc3'
    trap_resume = entry+0x800
    emit(trap_resume, 'b8db000000'+epilogue)
    traps = set()
    for idx, (site, original, dst, opcode) in enumerate(patches):
        emit(site, rel('e9', site, dst)); emit(site+5, epilogue)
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
        for idx, (site, original, dst, opcode) in enumerate(patches):
            va = site - 0x10000
            at = entry + idx*0x80
            skip = CUTS[va][2]
            def invoke(matched):
                b = bytes.fromhex('5756554889e54883ec10')
                b += imm('48b8', image+(_pe(0x064D69D5) if matched else 0x1234))
                b += bytes.fromhex('504883ec084889e5')  # [rbp+8] is the exact outer return
                b += imm('48bf', 0x1122330444332211)+imm('48be', 0x6733445566778899)+imm('48ba', 0x3533223344556688)
                b += rel('e9', at+len(b), site)
                emit(at, b)
                return c.WINFUNCTYPE(c.c_uint64)(image+at)()
            tail = '488d65205d5e5fc3'
            emit(site+5, tail); emit(trap_resume, 'b8db000000'+tail)
            args = [image, va, 0x1122330444332211, 0x6733445566778899, 0x3533223344556688]
            cells[0] = 1
            if skip:  # native: continuation CALL+5 sees RAX == 0
                assert invoke(True) == 0
                assert list(cells[1:6]) == args
            else:  # the depth cut never returns "native": 1 is the stock replay too
                assert invoke(True) == 0x13
                assert list(cells[1:6]) == args
            cells[0] = 0  # stock: original call replayed with the original registers
            assert invoke(True) == 0x13
            assert list(cells[6:10]) == [image+site+5, 0x1122330444332211,
                                         0x6733445566778899, 0x3533223344556688]
            cells[0] = 1; cells[1] = 0
            assert invoke(False) == 0x13 and cells[1] == 0  # wrong enclosing caller: stock, no bridge
            cells[0] = 2  # reject: focused UD2
            assert invoke(True) == 0xdb
        assert set(hits) == traps
    finally:
        k.RemoveVectoredExceptionHandler(cookie)
        k.VirtualFree(image, 0, 0x8000)
    print('ELF/baseline/r17 bytes, 4 alias refs (no reader), mutation checks; emitted x64 native/stock/foreign/reject for both cuts')


if __name__ == '__main__':
    test_emitted_x64()
    if len(sys.argv) == 2:
        pe = Path(sys.argv[1])
        from installers.sched.attach_ps5_row180_p2_c11_cont import CUTS
        assert observations(pe, False, [(a, 1) for a in CUTS]) == [b'\xe9'] * len(CUTS)
        print(f'{pe.name}: {len(CUTS)} attached JMPs read back')
