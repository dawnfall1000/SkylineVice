"""Weathering2 offline preflight and generated x64 fixture (never boots)."""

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

from tests.sched.test_ps5_row180_weathering import BASELINE, ELF, ROOT, stock_windows
from tests.prim.test_ps5_prim_agcdirect import observations


def preflight():
    import installers.sched.attach_ps5_row180_weathering2 as w
    for path, is_elf in ((ELF, True), (BASELINE, False),
                         (ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe', False)):
        data, body = stock_windows(path, is_elf)
        wanted = [(va, len(bytes.fromhex(raw))) for va, raw in w.ANCHORS]
        found = observations(path, is_elf, wanted)
        assert found == [bytes.fromhex(raw) for _, raw in w.ANCHORS], path
        data.update(zip((w._pe(va) for va, _ in wanted), found, strict=True))
        def read(rva, size):
            value = body if rva == w._pe(0x0252F350) and size == len(body) else data[rva]
            return value[:size]
        for va, raw in w.ANCHORS:
            rva = w._pe(va)
            before = data[rva]
            for i in {0, len(before) - 1}:
                data[rva] = before[:i] + bytes([before[i] ^ 1]) + before[i + 1:]
                try:
                    w.validate(read)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f'accepted anchor mutation at RVA {rva+i:08X}')
                finally:
                    data[rva] = before
            assert len(before) == len(bytes.fromhex(raw))
        w.validate(read)
    print('ELF and two PEs: original weathering body/anchors unchanged; reader mutations rejected')
    return read


def fixture():
    import installers.sched.attach_ps5_row180_weathering2 as w
    k = c.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
    k.AddVectoredExceptionHandler.restype = c.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    image = k.VirtualAlloc(None, 0x0C100000, 0x2000, 4)
    assert image
    scene, state, lane, entry = (0x0C000000 + i * 0x10000 for i in range(4))
    snap, parent, repaired = image + lane + 0x100, image + lane + 0x200, entry + 0x300
    addresses = set()
    caught = []

    def emit(at, blob, protect=0x40):
        assert k.VirtualAlloc(image + at, len(blob), 0x1000, protect)
        c.memmove(image + at, bytes(blob), len(blob))

    def q(at):
        return c.c_uint64.from_address(image + at)

    def rel(op, at, target):
        return bytes.fromhex(op) + struct.pack('<i', target - at - 5)

    def imm(op, value):
        return bytes.fromhex(op) + struct.pack('<Q', value)

    emit(state, bytes(0x100), 4)
    emit(lane, bytes(0x300), 4)
    emit(_pe := w._pe(0x0B3F4EB8), bytes(8), 4)
    q(_pe).value = 0xDEADBEEF0A0B0C0D
    # The mock captures four SysV inputs (and first frozen argument). It is
    # machine code, not a Win64 callback inserted into a SysV call slot.
    mock = scene + 0x1800
    iat = scene + 0x2000
    emit(mock, imm('49bb', image + state) + bytes.fromhex(
        '49893b498973084989531049894b18488b422049894320498b4328c3'))
    emit(iat, struct.pack('<Q', image + mock), 4)
    raw_stock = imm('49bb', image + state) + bytes.fromhex('488b042449894330b8d7000000c3')
    emit(w._pe(0x02C1F370), raw_stock)
    emit(repaired, bytes.fromhex('b8dec00000c3'))
    sites = {}
    for i, spec in enumerate((w.BUFFER, w.RECIPE)):
        thunk = scene + i * 0x1000
        code = w.preview_thunk(spec, thunk, iat)
        emit(thunk, code)
        addresses.add(image + thunk + len(code) - 2)
        site, size = w._pe(spec[0]), len(bytes.fromhex(spec[1]))
        emit(site, rel('e9', site, thunk).ljust(size, b'\x90') + b'\xc3')
        start = entry + 0x80 * i
        # Save Win64 nonvolatiles used by the synthetic guest lane.
        prefix = (bytes.fromhex('535556574157') + imm('48bb', image + lane)
                  + imm('48bd', parent) + imm('48bf', 0xFEDCBA9988776655)
                  + imm('49bf', 0x123405678) + bytes.fromhex('b8a5000000'))
        emit(start, prefix + rel('e8', start + len(prefix), site) + bytes.fromhex('415f5f5e5d5bc3'))
        sites[spec[0]] = c.WINFUNCTYPE(c.c_uint64)(image + start)
    emit(w._pe(0x0252FAC6), bytes.fromhex('4c89f8c3'))  # return native rejoin's R15

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def handler(info):
        rip = c.c_uint64.from_address(info[1] + 0xF8)
        if c.c_uint32.from_address(info[0]).value != 0xC000001D or rip.value not in addresses:
            return 0
        caught.append(rip.value)
        rip.value = image + repaired
        return -1

    h = k.AddVectoredExceptionHandler(1, handler)
    assert h
    try:
        seed, recipe = (sites[spec[0]] for spec in (w.BUFFER, w.RECIPE))
        assert seed() == 0xD7 and q(state + 0x30).value == image + w._pe(w.BUFFER[0]) + 5
        assert recipe() == q(_pe).value and not caught
        q(lane + 0x70).value = snap
        q(state + 0x28).value = 1
        assert seed() == 1
        assert [q(state + o).value for o in (0, 8, 24, 32)] == [image, snap, parent, 0xFEDCBA9988776655]
        assert q(state + 16).value not in (0, image + lane, parent)
        q(state + 0x28).value = 3
        assert seed() == 0 and not caught
        q(state + 0x28).value = 1
        assert recipe() == 0
        assert [q(state + o).value for o in (0, 8, 16, 24)] == [image, snap, image + lane, parent]
        q(state + 0x28).value = 2
        assert seed() == recipe() == 0xC0DE and set(caught) == addresses and len(caught) == 2
        assert q(lane + 0x70).value == snap
    finally:
        k.RemoveVectoredExceptionHandler(h)
        k.VirtualFree(image, 0, 0x8000)
    print('x64: stock replay, both SysV ABI routes, false, rejoin and focused rejects')


def scratch_attach():
    import installers.sched.attach_ps5_row180_weathering2 as w
    tools = ROOT / 'tools/title-startup'
    out = ROOT / 'target/wk-weathering2'
    text = (tools / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    if 'install_row180_weathering(' in text:
        text = text.replace('attach_ps5_row180_weathering import', 'attach_ps5_row180_weathering2 import')
        text = text.replace('install_row180_weathering', 'install_row180_weathering2')
    else:
        text = ('from installers.sched.attach_ps5_row180_weathering2 import EXPORTS as W2, install_row180_weathering2\n' + text)
        assert text.count('+ ROW180_TAILB +') == 1
        text = text.replace('+ ROW180_TAILB +', '+ W2 + ROW180_TAILB +')
        hook = '    install_row180_tailB(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
        assert text.count(hook) == 1
        text = text.replace(hook, hook + '\n    install_row180_weathering2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    if 'install_row180_passtables(' not in text:
        recipe = '    install_row180_recipe_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
        assert text.count(recipe) == 1, 'recipe-effects installer required by pass tables'
        text = ('from installers.sched.attach_ps5_row180_passtables import EXPORTS as PT, install_row180_passtables, passtables_recipe_iat\n' + text)
        text = text.replace('+ ROW180_RECIPE_EFFECTS', '+ ROW180_RECIPE_EFFECTS + PT', 1)
        text = text.replace(recipe, recipe.replace('export_iat_rva', 'passtables_recipe_iat(export_iat_rva)')
                            + '\n' + recipe.replace('row180_recipe_effects', 'row180_passtables'))
    script = out / 'attach_weathering2_scratch.py'
    script.write_text(text, encoding='utf-8')
    dest = out / 'weathering2-guards.exe'
    dest.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', '-B', str(script), str(BASELINE), str(dest)], check=True,
                   cwd=ROOT, env={**os.environ, 'PYTHONPATH': str(tools)})
    from installers.sched.attach_ps5_row180_passtables import WINDOWS as pass_windows
    sites = [(a, 1) for a, _ in w.WINDOWS] + [(a, 1) for a in pass_windows]
    assert len({a for a, _ in sites}) == len(sites)
    assert all(x == b'\xe9' for x in observations(dest, False, sites))
    print(f'scratch attach: {len(sites)} weathering/pass-table JMPs, including both incumbent frontiers')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach', action='store_true')
    args = parser.parse_args()
    preflight()
    fixture()
    if args.attach:
        scratch_attach()
