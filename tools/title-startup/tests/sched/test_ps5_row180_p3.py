"""Offline exact-window and Win64/x64 execution checks for the C15 bind guard."""
import argparse
import ctypes as c
import os
import re
import struct
import subprocess
import tempfile
import sys
from pathlib import Path

START = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(START))
from tests.prim.test_ps5_prim_agcdirect import observations
from installers.sched.attach_ps5_row180_p3 import CUT, WINDOWS, install_row180_p3

ROOT = Path('D:/SkylineVice')
SHIFT = 0x10000

def install(stock, code, patches, scene=0x10000000, iat=0x10010000):
    install_row180_p3(code, scene, lambda _: iat, lambda *x: patches.append(x),
                      lambda rva, n: stock[rva-SHIFT][:n])


def preflight():
    spans = [(va, len(raw)) for va, raw in WINDOWS.items()]
    for path, is_elf in ((ROOT/'_decomp/ps5-retail/eboot.elf', True),
                         (ROOT/'target/ps5-boot-current/retail.exe', False),
                         (ROOT/'target/ps5-boot-current/retail.exe', False)):
        got = observations(path, is_elf, spans)
        assert got == list(WINDOWS.values()), (path, [(hex(va), actual.hex()) for (va, _), actual in zip(spans, got) if actual != WINDOWS[va]])
    for va, raw in WINDOWS.items():
        for i in {0, len(raw)-1}:
            damaged = dict(WINDOWS, **{})
            damaged[va] = raw[:i] + bytes([raw[i]^1]) + raw[i+1:]
            code, patches = bytearray(), []
            try:
                install(damaged, code, patches)
            except ValueError:
                assert not code and not patches
            else:
                raise AssertionError(f'accepted damaged original {va:x}+{i:x}')
    with (ROOT/'target/wk-integ-r17/r17-app-windows.tsv').open() as f:
        rows = list(f)
    headers = rows[0].strip().split('\t')
    assert headers[:3] == ['pe_rva', 'bytes', 'stock'], headers
    assert len(rows) == 3388
    for row in rows[1:]:
        start_hex, size, *_ = row.split('\t')
        start = int(start_hex, 16)
        end = start + int(size)
        assert not (CUT+SHIFT < end and start < CUT+SHIFT+len(WINDOWS[CUT])), row
    print(f'{len(WINDOWS)} byte windows match ELF / baseline / r17; mutations rejected; no r17 retarget overlap')


def x64(dll=None):
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    image = k32.VirtualAlloc(None, 0x10040000, 0x2000, 0x01)
    assert image
    scene, iat, runner, mock, state = 0x10000000, 0x10010000, 0x10020000, 0x10030000, 0x10031000
    site = CUT + SHIFT
    def put(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image+rva, len(data), 0x1000, prot)
        c.memmove(image+rva, bytes(data), len(data))
    def rel(op, frm, dst): return op + struct.pack('<i', dst-frm-5)
    def q(v): return struct.pack('<Q', v)
    code, patches = bytearray(), []
    install(WINDOWS, code, patches, scene, iat)
    assert patches == [(site, WINDOWS[CUT].hex(), scene, b'\xe9')]
    put(site, rel(b'\xe9', site, scene) + b'\x90'*(len(WINDOWS[CUT])-5))
    cell = 0x0DDB0438 + SHIFT
    put(cell, q(0x12345678), 4)
    # Resume in stock past the RIP load: expose its RAX and unmodified RBX.
    put(site+len(WINDOWS[CUT]), bytes.fromhex('483303c3'))
    put(scene, code)
    put(iat, q(image+mock), 4)
    put(state, bytes(48), 4)
    data = (c.c_uint64*6).from_address(image+state)
    # SysV bridge records its actual image and effect, returns synthetic claim.
    put(mock, bytes.fromhex('48b8')+q(image+state)+bytes.fromhex('48897810488970188b4020c3'))
    # Synthetic guest RBP is supplied by the harness. RSP remains the real
    # Win64 stack; save RBX and RBP, align before calling the guest cut.
    prolog = bytes.fromhex('53554883ec084889cd4889d3')
    put(runner, prolog+rel(b'\xe8',runner+len(prolog),site)+bytes.fromhex('4883c4085d5bc3'))
    invoke = c.WINFUNCTYPE(c.c_uint64, c.c_void_p, c.c_void_p)(image+runner)
    outer = (c.c_uint64*2)(0, image+SHIFT+0x0637E44B)
    frame = (c.c_uint64*2)(c.addressof(outer), image+SHIFT+0x03948EDA)
    wrapper = (c.c_uint64*1)(0x9ABCDEF)
    expected = 0x12345678 ^ wrapper[0]
    trap = image+scene+len(code)-2
    put(runner+128, bytes.fromhex('b8dec00000c3'))
    callback = c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    seen = []
    @callback
    def handler(p):
        if c.c_uint32.from_address(p[0]).value != 0xc000001d or c.c_uint64.from_address(p[0]+16).value != trap:
            return 0
        seen.append(trap)
        c.c_uint64.from_address(p[1]+248).value = image+runner+128
        return -1
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, callback]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    cookie = k32.AddVectoredExceptionHandler(1, handler)
    assert cookie
    try:
        assert invoke(frame, wrapper) == expected and list(data[2:4]) == [image, wrapper[0]]
        data[4] = 1
        assert invoke(frame, wrapper) == 0xc0de and len(seen) == 1
        for f, i in ((outer, 1), (frame, 1)):
            f[i] ^= 1
            data[2] = 0
            assert invoke(frame, wrapper) == expected and data[2] == 0 and len(seen) == 1
            f[i] ^= 1
        if dll is not None:
            real = c.WinDLL(str(dll.resolve())).skylinevice_row180_p3_trailmap_bind_guard
            c.c_void_p.from_address(image+iat).value = c.cast(real, c.c_void_p).value
            # Unreadable identity is compared by value only. If the bridge
            # dereferences it, this executed full thunk cannot replay.
            wrapper[0] = 1
            assert invoke(frame, wrapper) == (0x12345678 ^ 1) and len(seen) == 1
    finally:
        assert k32.RemoveVectoredExceptionHandler(cookie)
        assert k32.VirtualFree(image,0,0x8000)
    print('x64: exact caller, foreign caller, foreign effect, stock RIP relocation and focused UD2')


def scratch_attach(dll):
    src = (START/'installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    imp = 'from installers.effects.attach_ps5_effect_params import EXPORTS as EFFECT_PARAMS, install_effect_params'
    tail = '    install_effect_params(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    assert src.count(imp) == src.count(tail) == src.count('+ EFFECT_PARAMS') == 1
    src = src.replace(imp, imp+'\nfrom installers.sched.attach_ps5_row180_p3 import EXPORTS as ROW180_P3, install_row180_p3')
    src = src.replace('+ EFFECT_PARAMS', '+ EFFECT_PARAMS + ROW180_P3')
    src = src.replace(tail, tail+'\n    install_row180_p3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    baseline = ROOT/'target/ps5-boot-current/retail.exe'
    with tempfile.TemporaryDirectory(prefix='p3-attach-', dir=Path(os.environ['LOCALAPPDATA'])/'hermes/cache/scratch') as tmp:
        scratch = Path(tmp)
        script, out = scratch/'attach.py', scratch/'retail.exe'
        script.write_text(src, encoding='utf-8')
        run = subprocess.run([sys.executable, '-B', str(script), str(baseline), str(out)],
                             env={**os.environ,'PYTHONPATH':str(START)}, capture_output=True, text=True)
        assert run.returncode == 0, (run.stdout, run.stderr)
        (raw,) = observations(out, False, [(CUT, len(WINDOWS[CUT]))])
        assert raw[0] == 0xe9 and raw[5:] == b'\x90\x90', raw.hex()
        imports = subprocess.check_output(['llvm-readobj','--coff-imports',str(out)], text=True)
        exports = subprocess.check_output(['llvm-readobj','--coff-exports',str(dll)], text=True)
        req = set(re.findall(r'Symbol: (skylinevice_\w+)', imports))
        have = set(re.findall(r'Name: (skylinevice_\w+)', exports))
        assert 'skylinevice_row180_p3_trailmap_bind_guard' in req
        assert not req - have, sorted(req - have)
        print(f'scratch attach: guard JMP verified; {len(req)} arena imports, {len(have)} named arena exports, zero unresolved')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--dll', type=Path)
    parser.add_argument('--attach', action='store_true')
    args = parser.parse_args()
    if args.attach and not args.dll:
        parser.error('--attach requires --dll')
    preflight()
    x64(args.dll)
    if args.attach:
        scratch_attach(args.dll)
