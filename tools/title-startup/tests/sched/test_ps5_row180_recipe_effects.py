"""Retail ELF/staged byte preflight and native x64 thunk fixture. No title launch."""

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
from installers.sched.attach_ps5_row180_recipe_effects import (
    ANCHORS, CELL, DECLARE, ENTRY, EXPORTS, INTERN, LOADS, RECIPES, WINDOWS,
    _rel32, install_row180_recipe_effects as install,
)
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-stop-r4-4a'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
SOURCE = ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py'
ALL = {**WINDOWS, **ANCHORS}


def synth(scene_rva, iat, raw=ALL):
    code, patches = bytearray(), []
    install(code, scene_rva, iat.__getitem__, lambda *p: patches.append(p),
            lambda rva, n: raw[rva - 0x10000][:n])
    assert len(patches) == len(WINDOWS)
    return code, patches


def preflight():
    for path, is_elf in ((ELF, True), (BASELINE, False),
                         (ROOT / 'target/wk-integ-r4/retail.exe', False)):
        got = observations(path, is_elf, [(va, len(raw)) for va, raw in ALL.items()])
        assert got == list(ALL.values()), (path, [hex(v) for v, a, b in zip(ALL, got, ALL.values()) if a != b])
    iat = {key: 0x10010000 + i * 8 for i, key in enumerate(EXPORTS)}
    for va, raw in ALL.items():
        for index in {0, len(raw) - 1}:
            mutated = bytearray(raw)
            mutated[index] ^= 1
            code, patches = bytearray(), []
            try:
                install(code, 0x10000000, iat.__getitem__, lambda *p: patches.append(p),
                        lambda rva, n: ({**ALL, va: mutated})[rva - 0x10000][:n])
            except ValueError:
                assert not code and not patches
            else:
                raise AssertionError((va, index))
    print(f'ELF, baseline PE and r4 PE: {len(WINDOWS)} patch windows, {len(ANCHORS)} anchors; edge corruption rejected')


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    reserve = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 4)
    assert reserve
    CALLBACK = c.WINFUNCTYPE(c.c_long, c.c_void_p)
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, CALLBACK]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    scene, iat, mock, state, shim = 0xEE00000, 0xEE10000, 0xEE20000, 0xEE30000, 0xEE40000
    traps, allowed = [], set()

    def q(addr):
        return c.c_uint64.from_address(addr)

    @CALLBACK
    def catch(info):
        exception, ctx = q(info).value, q(info + 8).value
        rip = q(ctx + 248)
        if c.c_uint32.from_address(exception).value != 0xC000001D or rip.value not in allowed:
            return 0
        traps.append(rip.value)
        rsp = q(ctx + 152)
        rip.value = q(rsp.value).value
        rsp.value += 8
        q(ctx + 120).value = 0xBAD  # Only the synthetic call is unwound.
        return -1

    def emit(at, raw, prot=0x40):
        assert k32.VirtualAlloc(reserve + at, len(raw), 0x1000, prot)
        c.memmove(reserve + at, bytes(raw), len(raw))

    u64 = lambda n: struct.pack('<Q', n)
    state_address = reserve + state
    handler = k32.AddVectoredExceptionHandler(1, catch)
    assert handler
    try:
        # Bridge stubs record SysV args, select return from one state word.
        emit(state, b'\0' * 144, 4)
        selectors = {key: iat + idx * 8 for idx, key in enumerate(EXPORTS)}
        code, patches = synth(scene, selectors)
        emit(scene, code)
        emit(iat, b''.join(u64(reserve + mock + idx * 0x100) for idx in range(3)), 4)
        for idx in range(3):
            emit(mock + idx * 0x100, b'\x48\xb8' + u64(state_address + idx * 40)
                 + bytes.fromhex('488938488970084889501048894818488b4020c3'))
        for va, original, target, op in patches:
            emit(va, _rel32(op, va, target).ljust(len(bytes.fromhex(original)), b'\x90'))
        for va, _, target, _ in patches:
            where = target - scene
            end = min((entry[2] - scene for entry in patches if entry[2] > target), default=len(code))
            assert code[end - 2:end] == b'\x0f\x0b' and where < end
            if va in set(map(_pe, RECIPES)):
                allowed.add(reserve + scene + end - 2)
        # Both stock callees return their exact original call return word.
        for callee in (ENTRY, INTERN):
            emit(_pe(callee), b'\x49\xbb' + u64(state_address + 120)
                 + bytes.fromhex('49893b49897308488b0424c3'))
        emit(_pe(DECLARE + 5), b'\xc3')
        emit(_pe(CELL), b'\0' * 8, 4)

        def run(site, name=0x111, flags=0x222, prefix=b''):
            init = bytes.fromhex('57564883ec08') + b'\x48\xbf' + u64(name) + b'\x48\xbe' + u64(flags) + prefix
            emit(shim, init + _rel32(b'\xe8', shim + len(init), _pe(site))
                 + bytes.fromhex('4883c4085e5fc3'))
            return c.WINFUNCTYPE(c.c_uint64)(reserve + shim)()

        native, foreign = 0x1234ABCD, 0xABCD1234
        q(state_address + 32).value = native
        assert run(DECLARE) == native
        assert [q(state_address + i * 8).value for i in range(4)] == [reserve, 0x111, 0x222, reserve + _pe(DECLARE + 5)]
        q(state_address + 32).value = 0
        assert run(DECLARE) == reserve + _pe(DECLARE + 5)
        assert [q(state_address + i).value for i in (120, 128)] == [0x111, 0x222]
        q(reserve + _pe(CELL)).value = foreign
        q(state_address + 32).value = native
        q(state_address).value = 0
        assert run(DECLARE) == reserve + _pe(DECLARE + 5)
        assert q(state_address).value == 0  # Bridge not reached for occupied slot.
        for i, site in enumerate(LOADS):
            # Continuation (fixture-only): return destination, then report ZF.
            emit(_pe(site + 7), bytes.fromhex('4889d0' if not i else '4889f0')
                 + b'\x49\xbb' + u64(state_address + 136) + bytes.fromhex('410f9403c3'))
            q(state_address + 72).value = native
            q(reserve + _pe(CELL)).value = 0
            assert run(site, prefix=bytes.fromhex('39ff')) == native
            assert q(state_address + 136).value == 1
            assert q(state_address + 40).value == reserve
            q(reserve + _pe(CELL)).value = foreign
            q(state_address + 40).value = 0
            assert run(site, prefix=bytes.fromhex('39f7')) == foreign
            assert q(state_address + 136).value == 0
            assert q(state_address + 40).value == 0
        words = (c.c_uint32 * 2)(0x01000000, (8 << 24) | (2 << 15) | 3)
        pass_table = (c.c_uint64 * 10)(*(0xAA000 + i * 0x20 for i in range(10)))
        effect = (c.c_uint64 * (0x1000 // 8))()
        effect[0xC68 // 8] = c.addressof(words)
        effect[0xC78 // 8] = c.addressof(pass_table)
        recipe_arg = (c.c_uint64 * 4)()
        for variation, site in enumerate(RECIPES):
            width = 27 if variation == 0 else 28
            block = ANCHORS[site - width]
            # Execute the original BEXTR/table-read/store instructions, not a
            # Python reimplementation. Nonzero technique AND pass base matter.
            emit(shim, bytes.fromhex('5641564157b90100000041bf0f090000')
                 + b'\x48\xbe' + u64(c.addressof(effect))
                 + b'\x49\xbe' + u64(c.addressof(recipe_arg))
                 + block + bytes.fromhex('415f415e5ec3'))
            c.WINFUNCTYPE(None)(reserve + shim)()
            assert recipe_arg[0] == pass_table[2 + variation]
        for site in RECIPES:
            # These synthetic continuations replace the next load when adjacent;
            # load tests above already executed its original patched window.
            emit(_pe(site + 5), b'\xc3')
            q(state_address + 112).value = 0
            assert run(site, flags=foreign) == reserve + _pe(site + 5)
            assert q(state_address + 128).value == foreign
            assert q(state_address + 80).value == reserve
            assert q(state_address + 88).value == foreign
            q(state_address + 112).value = 1
            assert run(site, flags=native) == 0xBAD
            assert q(state_address + 88).value == native
        assert set(traps) == allowed and len(traps) == len(RECIPES)
    finally:
        k32.RemoveVectoredExceptionHandler(handler)
        k32.VirtualFree(reserve, 0, 0x8000)
    print('x64: exact declaration and stock returns, 9 loads preserve ZF and stock ownership, 8 exact native UD2s')


def scratch_attach():
    OUT.mkdir(parents=True, exist_ok=True)
    text = SOURCE.read_text(encoding='utf-8')
    def add(before, after):
        nonlocal text
        assert text.count(before) == 1, before
        text = text.replace(before, before + after)
    add('from installers.sched.attach_ps5_row180_next import EXPORTS as ROW180_NEXT, install_row180_next',
        '\nfrom attach_ps5_row180_recipe_effects import EXPORTS as ROW180_RECIPE_EFFECTS, install_row180_recipe_effects')
    add('+ ROW180_NEXT', ' + ROW180_RECIPE_EFFECTS')
    add('    install_row180_next(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)',
        '\n    install_row180_recipe_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    script = OUT / 'attach_ps5_arena_recipe.py'
    script.write_text(text, encoding='utf-8')
    output = OUT / 'retail-recipe-preflight.exe'
    output.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', str(script), str(BASELINE), str(output)], cwd=ROOT, check=True,
                   env={**os.environ, 'PYTHONPATH': str(_SV_START)})
    patched = observations(output, False, [(site, len(raw)) for site, raw in WINDOWS.items()])
    for (site, _), raw in zip(WINDOWS.items(), patched, strict=True):
        assert raw[0] == (0xE9 if site in LOADS else 0xE8) and raw[5:] == b'\x90' * (len(raw) - 5)
    print(f'Scratch attached {len(patched)} windows and read back exact opcodes: {output}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach', action='store_true')
    args = parser.parse_args()
    preflight()
    fixture()
    if args.attach:
        scratch_attach()
