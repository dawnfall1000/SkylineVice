"""Byte preflight, actual x64 entry thunks and extracted pure retail hash."""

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
import os
import struct
import subprocess

from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_intern_alt import ANCHORS, EXPORTS, IM_BIND, INTERN, WINDOWS, install_row180_intern_alt
from installers.sched.attach_ps5_row180_late_im import CALLS, LOADS
from installers.sched.attach_ps5_row180_recipe_effects import _rel32
from tests.sched.test_ps5_row180_passtables import BASELINE, ELF, ROOT, SOURCE, observations

OUT = ROOT / 'target/wk-internalt'
ALL = {**WINDOWS, **ANCHORS}
SCENE, IAT, MOCK, STATE, SHIM = range(0xEE00000, 0xEE50000, 0x10000)


def synth(raw=ALL):
    code, patches = bytearray(), []
    iats = {name: IAT + i*8 for i, name in enumerate(EXPORTS)}
    install_row180_intern_alt(code, SCENE, iats.__getitem__, lambda *p: patches.append(p),
                            lambda rva, n: raw[rva - 0x10000][:n])
    return code, patches


def preflight():
    for path, is_elf in ((ELF, True), (BASELINE, False)):
        got = observations(path, is_elf, [(va, len(raw)) for va, raw in ALL.items()])
        assert got == list(ALL.values()), [(hex(v), a.hex(), b.hex()) for v, a, b in zip(ALL, got, ALL.values()) if a != b]
    for va, raw in ALL.items():
        bad = bytes([raw[0] ^ 1]) + raw[1:]
        try:
            synth({**ALL, va: bad})
        except ValueError:
            continue
        raise AssertionError(hex(va))
    print(f'ELF and PE: {len(ALL)} byte anchors, mutation rejection passed', flush=True)


u64 = lambda n: struct.pack('<Q', n)
q = c.c_uint64.from_address


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    callback = c.WINFUNCTYPE(c.c_long, c.c_void_p)
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, callback]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    base = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 4)
    assert base
    allowed, traps = {}, []

    @callback
    def catch(info):
        exc, ctx = q(info).value, q(info + 8).value
        rip = q(ctx + 248)
        ip = q(exc + 16).value
        if ip not in allowed:
            return 0
        traps.append(allowed[ip])
        rsp = q(ctx + 152)
        rip.value = q(rsp.value).value
        rsp.value += 8
        q(ctx + 120).value = 0xBAD
        return -1

    def emit(at, raw, prot=0x40):
        assert k32.VirtualAlloc(base + at, len(raw), 0x1000, prot), hex(at)
        c.memmove(base + at, bytes(raw), len(raw))

    def invoke(elf, value, arg2=0x54321):
        src = (bytes.fromhex('57564883ec08') + b'\x48\xbf' + u64(value) + b'\x48\xbe' + u64(arg2)
               + bytes.fromhex('31d231c94531c04531c9'))
        ret = base + SHIM + len(src) + 5
        emit(SHIM, src + _rel32(b'\xe8', SHIM + len(src), _pe(elf)) + bytes.fromhex('4883c4085e5fc3'))
        return c.WINFUNCTYPE(c.c_uint64)(base + SHIM)(), ret

    handler = k32.AddVectoredExceptionHandler(1, catch)
    assert handler
    try:
        code, patches = synth()
        emit(SCENE, code)
        emit(IAT, u64(base + MOCK) * 2, 4)
        emit(STATE, bytes(32), 4)
        emit(MOCK, b'\x48\xb8' + u64(base + STATE) + bytes.fromhex('48893848897008488b4010c3'))
        for n, (rva, orig, target, opcode) in enumerate(patches):
            width = len(bytes.fromhex(orig))
            emit(rva, _rel32(opcode, rva, target).ljust(width, b'\x90'))
            elf = rva - 0x10000
            begin = target - SCENE
            end = patches[n + 1][2] - SCENE if n + 1 < len(patches) else len(code)
            allowed[base + SCENE + end - 2] = (elf, 'reject')
            if elf in INTERN:
                assertion = code.index(b'\xcd\x41\x0f\x0b', begin, end)
                allowed[base + SCENE + assertion] = (elf, 'assert')
            # Unwind the stock prologue, or return the original stack word at
            # the reader entry. Supply an actual writable context for CMP.
            emit(rva + width, (bytes.fromhex('415f5d') if elf in INTERN else b'') + bytes.fromhex('488b0424c3'))
            arg = (c.c_uint64 * (0x121f0 // 8))()
            result = q(base + STATE + 16)
            result.value = 0
            actual, expected = invoke(elf, c.addressof(arg))
            assert actual == expected
            assert q(base + STATE).value == base
            assert q(base + STATE + 8).value == (c.addressof(arg) if elf in INTERN else 0x54321)
            result.value = 1
            assert invoke(elf, c.addressof(arg))[0] == 0xBAD and traps[-1] == (elf, 'reject')
            if elf in INTERN:
                result.value = 2
                assert invoke(elf, c.addressof(arg))[0] == 0xBAD and traps[-1] == (elf, 'assert')
                result.value = 0x1234567887654321
                assert invoke(elf, c.addressof(arg))[0] == result.value
        assert len(traps) == len(allowed)

        stock_hash = 0x0252EB20
        code, = observations(ELF, True, [(stock_hash, 0x38D)])
        emit(_pe(stock_hash), code)
        pair, stage, layout, key = [(c.c_uint8*n)() for n in (0x80, 0x90, 0x68, 0x20)]
        q(c.addressof(pair) + 0x68).value = 0x123456789ABCDEF0
        q(c.addressof(pair) + 8).value = c.addressof(stage)
        q(c.addressof(key)).value = c.addressof(pair)
        entries = [(c.c_uint64*2)(0, n) for n in (0x87654321, 0x99997777, 0x12344321)]
        for table, entry in zip((0xE3877F0, 0xE3851E0, 0xE384990), entries):
            emit(_pe(table) + 16, u64(c.addressof(entry)), 4)
        emit(_pe(0x0E7BB7C0), b'\0\0', 4)
        emit(_pe(0x0E384190), u64(0x36873) + u64(0x9ABCDEF), 4)
        emit(_pe(0x09E806C0), struct.pack('<I', 69), 4)
        key[21:32] = bytes.fromhex('8001013659ac33ffbb9812')
        vectors = [invoke(stock_hash, c.addressof(key))[0]]
        q(c.addressof(key) + 8).value = c.addressof(layout)
        q(c.addressof(layout) + 0x60).value = 0xCAFED00D12343333
        vectors.append(invoke(stock_hash, c.addressof(key))[0])
        layout[0x55] = 0x80
        stage[0x40] = 7
        vectors.append(invoke(stock_hash, c.addressof(key))[0])
        assert vectors == [0xd9aba66f984cc34b, 0x51ca79858c39e7f8, 0xec399d09272458b6]
        print('retail x64 hash vectors:', [f'{v:016x}' for v in vectors], flush=True)

        # Run the stage fold only. Cut before the first stock cache lock and
        # return the unmodified R15 hash after undoing the original frame.
        pair_function, cut = 0x08514DC0, 0x085150AC
        code, = observations(ELF, True, [(pair_function, cut - pair_function)])
        emit(STATE + 32, u64(0x9898), 4)
        emit(_pe(0x0A3E9FA8), u64(base + STATE + 32), 4)
        restore = bytes.fromhex('4c89f8488d65d85b415c415d415e415f5dc3')
        emit(_pe(pair_function), code + restore)
        fragment = (c.c_uint8 * 0x48)()
        q(c.addressof(stage) + 0x18).value = 0xfedcb12355667799
        q(c.addressof(fragment) + 0x18).value = 0x112233aabb445566
        witness, _ = invoke(pair_function, c.addressof(stage), c.addressof(fragment))
        mask, mix_constant, salt = (1 << 64) - 1, 0x9ddfea08eb382d69, 0x651e95c4d06fbfb1
        expected = 4
        for stage_key in (0xfedcb12355667799, 0x112233aabb445566):
            x = ((((expected + salt) & mask) ^ stage_key) * mix_constant) & mask
            y = ((stage_key ^ x ^ (x >> 47)) * mix_constant) & mask
            expected = ((y ^ (y >> 47)) * mix_constant) & mask
        assert witness == expected == 0x099f62ccc5b16bdf
        print(f'retail x64 pair fold: {witness:016x}', flush=True)
    finally:
        k32.RemoveVectoredExceptionHandler(handler)
        k32.VirtualFree(base, 0, 0x8000)
    print('x64: both entries replay, return the native identity, and take distinct failure traps; im bind guarded', flush=True)


def scratch_attach():
    text = SOURCE.read_text(encoding='utf-8')

    def one(a, b):
        nonlocal text
        assert text.count(a) == 1, a
        text = text.replace(a, b)

    anchor = 'from installers.sched.attach_ps5_row180_late_im import EXPORTS as ROW180_LATE_IM, install_row180_late_im'
    one(anchor, anchor + '\nfrom attach_ps5_row180_intern_alt import EXPORTS as ROW180_INTERN_ALT, install_row180_intern_alt, intern_alt_passtables_iat, loads_only_retarget, readers_only_retarget')
    one('+ ROW180_LATE_IM', '+ ROW180_LATE_IM + ROW180_INTERN_ALT')
    anchor = 'install_row180_late_im(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    one(anchor, anchor.replace('app_retarget', 'loads_only_retarget(app_retarget)'))
    anchor = 'install_row180_passtables(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    one(anchor, anchor.replace('export_iat_rva, app_retarget', 'intern_alt_passtables_iat(export_iat_rva), readers_only_retarget(app_retarget)')
        + '\n    install_row180_intern_alt(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    OUT.mkdir(exist_ok=True)
    script = OUT / 'attach_ps5_arena_intern_alt.py'
    script.write_text(text, encoding='utf-8')
    output = OUT / 'retail-intern-alt-preflight.exe'
    output.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', '-B', str(script), str(BASELINE), str(output)], cwd=ROOT, check=True,
                   env={**os.environ, 'PYTHONPATH': str(_SV_START)})
    windows = {**WINDOWS, **{site: ANCHORS[site] for site in CALLS}, **{site: b'\0'*7 for site, _ in LOADS}}
    got = observations(output, False, [(v, len(b)) for v, b in windows.items()])
    for (va, old), new in zip(windows.items(), got, strict=True):
        assert (new == old if va in CALLS else new[0] == 0xE9 and new[5:] == b'\x90'*(len(old)-5)), hex(va)
    print(f'Scratch attached: verified {len(got)} windows including seven stock calls: {output}', flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach', action='store_true')
    args = parser.parse_args()
    preflight()
    fixture()
    if args.attach:
        scratch_attach()
