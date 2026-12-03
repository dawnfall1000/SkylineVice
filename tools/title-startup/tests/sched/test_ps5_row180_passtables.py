"""Original byte receipts, real x64 detours and scratch attach (no title boot)."""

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
from installers.sched.attach_ps5_row180_passtables import (
    ANCHORS, APPEND, BIND, COLOR, COLOR_ADMIT, EXPORTS, INTERN, SR_BIND_INPUT, SR_EFFECT_CELL, SR_EFFECT_READS, WINDOWS,
    install_row180_passtables as install, passtables_recipe_iat,
)
from installers.sched.attach_ps5_row180_recipe_effects import EXPORTS as RECIPE_EXPORTS, _rel32
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-passtables'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
SOURCE = ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py'
ALL = {**WINDOWS, **ANCHORS}
FIXTURE_IMPORTS = (*EXPORTS, COLOR_ADMIT)


def synth(scene, iats, raw=ALL):
    code, patches = bytearray(), []
    install(code, scene, iats.__getitem__, lambda *p: patches.append(p),
            lambda rva, n: raw[rva - 0x10000][:n])
    return code, patches


def preflight():
    for path, is_elf in ((ELF, True), (BASELINE, False)):
        got = observations(path, is_elf, [(va, len(raw)) for va, raw in ALL.items()])
        assert got == list(ALL.values()), [(hex(v), a.hex(), b.hex()) for v, a, b in zip(ALL, got, ALL.values()) if a != b]
    iats = {name: 0x10010000 + i * 8 for i, name in enumerate(FIXTURE_IMPORTS)}
    for va, raw in ALL.items():
        for index in {0, len(raw)-1}:
            mutated = bytearray(raw)
            mutated[index] ^= 1
            code, patches = bytearray(), []
            try:
                install(code, 0x10000000, iats.__getitem__, lambda *p: patches.append(p),
                        lambda rva, n: ({**ALL, va: mutated})[rva - 0x10000][:n])
            except ValueError:
                assert not code and not patches
            else:
                raise AssertionError((va, index))
    assert tuple(passtables_recipe_iat(lambda n: n)(n) for n in RECIPE_EXPORTS) == (*EXPORTS[:2], RECIPE_EXPORTS[2])
    print(f'ELF and baseline PE: verified {len(WINDOWS)} patch windows and {len(ANCHORS)} anchors; corruption refused before writes')


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    CALLBACK = c.WINFUNCTYPE(c.c_long, c.c_void_p)
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, CALLBACK]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    reserve = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 4)
    assert reserve
    scene, iat, mock, state, shim = 0xEE00000, 0xEE10000, 0xEE20000, 0xEE30000, 0xEE40000
    traps, allowed = [], set()
    color_trap = None
    u64 = lambda n: struct.pack('<Q', n)
    q = c.c_uint64.from_address

    @CALLBACK
    def catch(info):
        exc, ctx = q(info).value, q(info + 8).value
        rip = q(ctx + 248)
        if c.c_uint32.from_address(exc).value != 0xC000001D or rip.value not in allowed:
            return 0
        traps.append(rip.value)
        if rip.value == color_trap and traps.count(color_trap) == 1:
            # Reproduce the old survey's blind UD2 skip. The marker must
            # return to this same trap, never enter the adjacent SR thunk.
            rip.value += 2
            return -1
        rsp = q(ctx + 152)
        rip.value = q(rsp.value).value
        rsp.value += 8
        q(ctx + 120).value = 0xBAD
        return -1

    def emit(at, raw, prot=0x40):
        assert k32.VirtualAlloc(reserve + at, len(raw), 0x1000, prot)
        c.memmove(reserve + at, bytes(raw), len(raw))

    handler = k32.AddVectoredExceptionHandler(1, catch)
    assert handler
    try:
        selectors = {key: iat + idx * 8 for idx, key in enumerate(FIXTURE_IMPORTS)}
        code, patches = synth(scene, selectors)
        emit(scene, code)
        emit(iat, b''.join(u64(reserve + mock + idx * 0x100) for idx in range(len(FIXTURE_IMPORTS))), 4)
        emit(state, b'\0' * 64, 4)
        for idx in range(2, len(FIXTURE_IMPORTS)):
            emit(mock + idx * 0x100, b'\x48\xb8' + u64(reserve + state)
                 + bytes.fromhex('48893848897008488b4010c3'))
        for n, (rva, original, target, opcode) in enumerate(patches):
            elf = rva - 0x10000
            size = len(bytes.fromhex(original))
            emit(rva, _rel32(opcode, rva, target).ljust(size, b'\x90'))
            end = (patches[n + 1][2] - scene) if n + 1 < len(patches) else len(code)
            if elf == COLOR:
                assert code[end - 4:end] == b'\x0f\x0b\xeb\xfc'
                color_trap = reserve + scene + end - 4
                allowed.add(color_trap)
            else:
                assert code[end - 2:end] == b'\x0f\x0b'
                allowed.add(reserve + scene + end - 2)
            # After the replayed prologue, undo precisely those pushes and
            # return the untouched stock return address to the fixture caller.
            if elf in (*INTERN, APPEND):
                cont = bytes.fromhex('415f5d488b0424c3')
            elif elf == BIND:
                cont = bytes.fromhex('5b415e415f5d488b0424c3')
            elif elf == COLOR:
                cont = bytes.fromhex('4889d0c3')  # exact replayed C70 load
            elif elf == SR_BIND_INPUT:
                cont = bytes.fromhex('4889f8c3')  # exact replayed C68 load
            else:
                slot = SR_EFFECT_READS[elf][1]
                cont = bytes.fromhex({'30': '4889d0c3', '38': '4889c8c3', '40': 'c3'}[slot])
            emit(rva + size, cont)
        effect = (c.c_uint64 * (0xC78 // 8))()
        effect[0xC70 // 8] = 0xCCDD
        effect[0xC68 // 8] = 0x5566
        emit(_pe(SR_EFFECT_CELL), u64(0xFADE), 4)
        args = {**dict.fromkeys(INTERN, 0x41), APPEND: 0x42, BIND: 0x43, SR_BIND_INPUT: 0x43,
                COLOR: c.addressof(effect), **dict.fromkeys(SR_EFFECT_READS, 0xFADE)}
        for elf, want in args.items():
            init = (bytes.fromhex('57564883ec08') + b'\x48\xbf' + u64(0x41)
                    + b'\x48\xbe' + u64(0x42) + b'\x48\xb9' + u64(0x43)
                    + b'\x48\xb8' + u64(c.addressof(effect)))
            guest_ret = reserve + shim + len(init) + 5
            emit(shim, init + _rel32(b'\xe8', shim + len(init), _pe(elf)) + bytes.fromhex('4883c4085e5fc3'))
            invoke = c.WINFUNCTYPE(c.c_uint64)(reserve + shim)
            result = q(reserve + state + 16)
            result.value = 0
            continuation_result = {COLOR: 0xCCDD, SR_BIND_INPUT: 0x5566, **dict.fromkeys(SR_EFFECT_READS, 0xFADE)}
            assert invoke() == continuation_result.get(elf, guest_ret)
            assert q(reserve + state).value == reserve
            if elf == BIND:
                # The shared bind owner receives the _SAVE block, whose saved RCX
                # (+0x38) is the record; it was live on the guest stack.
                spill = q(reserve + state + 8).value
                assert spill and spill % 8 == 0 and spill != want
                result.value = 1  # native: registers restored, straight back to the caller
                assert invoke() == c.addressof(effect)
                result.value = 2
            else:
                assert q(reserve + state + 8).value == want
                result.value = 1
            assert invoke() == 0xBAD
            if elf in SR_EFFECT_READS:
                cell = q(reserve + _pe(SR_EFFECT_CELL))
                cell.value = 0
                assert invoke() == 0  # A null, unowned stock slot does not enter the bridge.
                cell.value = want
            if elf in INTERN:
                result.value = 0x1234567887654321
                assert invoke() == result.value
        assert set(traps) == allowed and len(traps) == len(WINDOWS) + 1
        assert traps.count(color_trap) == 2
    finally:
        k32.RemoveVectoredExceptionHandler(handler)
        k32.VirtualFree(reserve, 0, 0x8000)
    print('x64: both intern entries and owner-qualified reader guards preserve stock replay and exact return words; native record/UD2 routes exercised')


def scratch_attach():
    OUT.mkdir(parents=True, exist_ok=True)
    text = SOURCE.read_text(encoding='utf-8')
    def replace_one(before, after):
        nonlocal text
        assert text.count(before) == 1, before
        text = text.replace(before, after)
    anchor = 'from installers.sched.attach_ps5_row180_recipe_effects import EXPORTS as ROW180_RECIPE_EFFECTS, install_row180_recipe_effects'
    replace_one(anchor, anchor + '\nfrom attach_ps5_row180_passtables import EXPORTS as ROW180_PASSTABLES, install_row180_passtables, passtables_recipe_iat')
    replace_one('+ ROW180_RECIPE_EFFECTS', '+ ROW180_RECIPE_EFFECTS + ROW180_PASSTABLES')
    anchor = '    install_row180_recipe_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    replace_one(anchor, anchor.replace('export_iat_rva', 'passtables_recipe_iat(export_iat_rva)')
                + '\n    install_row180_passtables(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    script = OUT / 'attach_ps5_arena_passtables.py'
    script.write_text(text, encoding='utf-8')
    output = OUT / 'retail-passtables-preflight.exe'
    output.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', '-B', str(script), str(BASELINE), str(output)], cwd=ROOT, check=True,
                   env={**os.environ, 'PYTHONPATH': str(_SV_START)})
    patched = observations(output, False, [(site, len(raw)) for site, raw in WINDOWS.items()])
    for (site, original), raw in zip(WINDOWS.items(), patched, strict=True):
        assert raw[0] == 0xE9 and raw[5:] == b'\x90' * (len(original)-5), (hex(site), raw.hex())
    print(f'Scratch attached and checked {len(patched)} windows: {output}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach', action='store_true')
    parser.add_argument('--elf', type=_SV_Path, default=ELF)
    parser.add_argument('--baseline', type=_SV_Path, default=BASELINE)
    args = parser.parse_args()
    ELF, BASELINE = args.elf, args.baseline
    preflight()
    fixture()
    print('Pass-table fixture: stock continuations, COLOR admission, and focused rejects passed')
    if args.attach:
        scratch_attach()
