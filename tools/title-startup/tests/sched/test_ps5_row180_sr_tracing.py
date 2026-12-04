"""SR startup receipts and Windows x64 fixture; does not launch retail."""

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
import os
import struct
import subprocess
from pathlib import Path

from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_recipe_effects import RECIPES, INTERN, WINDOWS as OLD_WINDOWS, install_row180_recipe_effects, _rel32
from installers.sched.attach_ps5_row180_passtables import SR_BIND_INPUT
from installers.sched.attach_ps5_row180_sr_tracing import ANCHORS, EXPORTS, WINDOWS, install_sr_cuts
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-stop-r5-1a'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
STAGED = ROOT / 'target/ps5-boot-current/retail.exe'
SOURCE = ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py'
ALL = {**WINDOWS, **ANCHORS}


def preflight():
    for path, is_elf in ((ELF, True), (BASELINE, False)):
        got = observations(path, is_elf, [(va, len(raw)) for va, raw in ALL.items()])
        assert got == list(ALL.values()), [(hex(v), a.hex(), b.hex()) for v, a, b in zip(ALL, got, ALL.values()) if a != b]
    expected = [0x100CA0EA, 0x100CA336, 0x100CA582, 0x100CA7CE,
                0x100CAA1A, 0x100CAC66, 0x100CAEB2, 0x100CB0FE]
    staged_calls = observations(STAGED, False, [(va, 5) for va in RECIPES])
    for va, raw, stop in zip(RECIPES, staged_calls, expected, strict=True):
        target = _pe(va) + 5 + struct.unpack('<i', raw[1:])[0]
        assert raw[:1] == b'\xe8' and stop - target == 0x24a
        assert observations(STAGED, False, [(stop - 0x10000, 2)]) == [b'\x0f\x0b']
        print(f'staged: PE {_pe(va):08x} -> {target:08x}, UD2 {stop:08x}')
    assert observations(STAGED, False, [(SR_BIND_INPUT, 7)]) == [WINDOWS[SR_BIND_INPUT]]
    print(f'{len(WINDOWS)} patch windows and {len(ANCHORS)} anchors equal in ELF and baseline')


def synth(scene, iats):
    code, patches = bytearray(), []
    install_sr_cuts(code, scene, iats.__getitem__, lambda *v: patches.append(v),
                    lambda rva, n: ALL[rva - 0x10000][:n])
    return code, patches


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    CALLBACK = c.WINFUNCTYPE(c.c_long, c.c_void_p)
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, CALLBACK]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    base = k32.VirtualAlloc(None, 0x11000000, 0x2000, 4)
    assert base
    scene, iat, mock, state, shim = 0x10000000, 0x10010000, 0x10020000, 0x10030000, 0x10040000
    traps, allowed = [], set()
    u64 = lambda n: struct.pack('<Q', n)
    q = c.c_uint64.from_address

    @CALLBACK
    def catch(info):
        exc, ctx = q(info).value, q(info + 8).value
        rip = q(ctx + 248)
        if c.c_uint32.from_address(exc).value != 0xC000001D or rip.value not in allowed:
            return 0
        traps.append(rip.value)
        rsp = q(ctx + 152)
        rip.value = q(rsp.value).value
        rsp.value += 8
        q(ctx + 120).value = 0xBAD
        return -1

    def emit(at, raw, prot=0x40):
        assert k32.VirtualAlloc(base + at, len(raw), 0x1000, prot)
        c.memmove(base + at, bytes(raw), len(raw))

    handler = k32.AddVectoredExceptionHandler(1, catch)
    assert handler
    try:
        code, patches = synth(scene, {name: iat + idx * 8 for idx, name in enumerate(EXPORTS)})
        emit(scene, code)
        emit(iat, u64(base + mock) * 2, 4)
        emit(state, b'\0' * 64, 4)
        # Save all SysV integer arguments to independent slots; return chosen status.
        emit(mock, b'\x48\xb8' + u64(base + state) + bytes.fromhex('4889384889700848895010488948184c8940204c894828488b4030c3'))
        emit(_pe(INTERN), bytes.fromhex('488b0424c3'))  # stock echoes the actual guest return
        effect = (c.c_uint64 * (0xC70 // 8))()
        effect[0xC68 // 8] = 0x5566
        for i, (rva, original, target, opcode) in enumerate(patches):
            at = rva - 0x10000
            n = len(bytes.fromhex(original))
            emit(rva, _rel32(opcode, rva, target).ljust(n, b'\x90'))
            end = (patches[i + 1][2] - scene) if i + 1 < len(patches) else len(code)
            assert code[end - 2:end] == b'\x0f\x0b'
            allowed.add(base + scene + end - 2)
            emit(rva + n, bytes.fromhex('4889f8c3') if at == SR_BIND_INPUT else b'\xc3')
            # Preserve Windows nonvolatiles RBX, RSI and RDI.
            init = (bytes.fromhex('53565748bb') + u64(0x101) + b'\x48\xbf' + u64(0x202)
                    + b'\x48\xbe' + u64(0x303) + b'\x48\xb9' + u64(0x404)
                    + b'\x49\xb8' + u64(0x505) + b'\x49\xb9' + u64(0x606)
                    + b'\x48\xb8' + u64(c.addressof(effect)))
            emit(shim, init + _rel32(b'\xe8', shim + len(init), rva) + bytes.fromhex('5f5e5bc3'))
            call = c.WINFUNCTYPE(c.c_uint64)(base + shim)
            status = q(base + state + 48)
            status.value = 0
            assert call() == (0x5566 if at == SR_BIND_INPUT else base + rva + 5)
            args = [q(base + state + o).value for o in range(0, 48, 8)]
            if at == SR_BIND_INPUT:
                assert args == [base, 0x101, 0x505, 0x606, c.addressof(effect), 0x404], args
            else:
                assert args[:4] == [base, 0x202, 0x303, base + rva + 5], args
                status.value = 1
                assert call() == 0
            status.value = 2
            assert call() == 0xBAD
        assert set(traps) == allowed and len(traps) == len(WINDOWS)
    finally:
        k32.RemoveVectoredExceptionHandler(handler)
        k32.VirtualFree(base, 0, 0x8000)
    print('x64: eight success returns leave guest slots null, stock exact returns, nine focused refusals and six frame arguments verified')


def scratch_attach(candidate):
    OUT.mkdir(parents=True, exist_ok=True)
    text = SOURCE.read_text(encoding='utf-8')
    anchor = 'from installers.sched.attach_ps5_row180_passtables import EXPORTS as ROW180_PASSTABLES, install_row180_passtables, passtables_recipe_iat'
    assert text.count(anchor) == 1
    text = text.replace(anchor, anchor + '\nfrom attach_ps5_row180_sr_tracing import EXPORTS as ROW180_SR_TRACING, install_row180_sr_tracing')
    old = '    install_row180_recipe_effects(scene_code, scene_code_rva, passtables_recipe_iat(export_iat_rva), app_retarget, read_instructions)\n    install_row180_passtables(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    assert text.count(old) == 1
    if candidate:
        text = text.replace('+ ROW180_PASSTABLES', '+ ROW180_PASSTABLES + ROW180_SR_TRACING')
        text = text.replace(old, '    install_row180_sr_tracing(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    # Instrument the actual installer dispatch and record emitted RVA spans.
    marker = '    install_row180_sr_tracing(' if candidate else '    install_row180_recipe_effects('
    assert text.count(marker) == 1
    start = text.index(marker)
    end = text.index('\n', start + len(marker))
    text = (text[:start] + '    _sr_before = scene_code_rva + len(scene_code)\n' + text[start:end] +
            '\n    print(f"SR_INSTALL_RANGE {hex(_sr_before)}..{hex(scene_code_rva + len(scene_code))}")' + text[end:])
    name = 'candidate' if candidate else 'incumbent'
    script = OUT / f'attach_{name}.py'
    script.write_text(text, encoding='utf-8')
    output = OUT / f'retail-{name}.exe'
    output.unlink(missing_ok=True)
    run = subprocess.run(['py', '-3.12', '-B', str(script), str(BASELINE), str(output)], cwd=ROOT,
                         env={**os.environ, 'PYTHONPATH': str(_SV_START)}, capture_output=True, text=True)
    (OUT / f'attach_{name}.log').write_text(run.stdout + run.stderr, encoding='utf-8')
    run.check_returncode()
    range_line, = [line for line in run.stdout.splitlines() if line.startswith('SR_INSTALL_RANGE')]
    begin, end = [int(x, 16) for x in range_line.split()[1].split('..')]
    for site, raw in zip(RECIPES, observations(output, False, [(site, 5) for site in RECIPES]), strict=True):
        target = _pe(site) + 5 + struct.unpack('<i', raw[1:])[0]
        assert raw[0] == 0xE8 and begin <= target < end
        if not candidate:
            assert observations(output, False, [(target + 0x24a - 0x10000, 2)]) == [b'\x0f\x0b']
    if candidate:
        raw, = observations(output, False, [(SR_BIND_INPUT, 7)])
        target = _pe(SR_BIND_INPUT) + 5 + struct.unpack('<i', raw[1:5])[0]
        assert raw[:1] == b'\xe9' and raw[5:] == b'\x90\x90' and begin <= target < end
    print(f'{name} scratch attach: {range_line}; eight call retargets verified')


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('--attach', action='store_true')
    args = cli.parse_args()
    preflight()
    fixture()
    if args.attach:
        scratch_attach(False)
        scratch_attach(True)
