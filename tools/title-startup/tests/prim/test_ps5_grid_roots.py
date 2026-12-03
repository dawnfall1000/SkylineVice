"""r22-p2: byte checks for the stage-3 uniform F-reader guards, the grid-root
destroy hook and the typed-grid entry's owned-root return.

Static only: no emitted code is executed. The x64 execution of the owned-root
return (status 3) is the extended fixture in ``test_ps5_prim_typedgrid.py``
(``exercise_thunks``), run by the parent at integration.

    py -3.12 tools/title-startup/tests/prim/test_ps5_grid_roots.py <retail.exe>
"""

import ctypes as C
from pathlib import Path
import struct
import sys

import pefile

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.prim import attach_ps5_grid_roots as roots
from installers.prim import attach_ps5_prim_typedgrid as typedgrid
from installers.prim import attach_ps5_seeded_uniform as seeded
from installers.prim import attach_ps5_seeded_uniform_guards as guards
from installers.prim.attach_ps5_txd_views import _RESTORE

PE = guards._pe
REL = struct.Struct('<i')
CODE_RVA = 0x8000000


def reader(path):
    return pefile.PE(str(path), fast_load=True).get_data


def symbol(name):
    return {guards.EXPORTS[0]: 0x8100000, roots.EXPORTS[0]: 0x8100008, typedgrid.EXPORTS[0]: 0x8100010}.get(name)


def refuses_every_byte(install, windows, read):
    """Every byte of every checked window, flipped, is refused before any retarget."""
    for va, raw in windows:
        for index in range(len(bytes.fromhex(raw))):
            scene, patches = bytearray(), []

            def corrupt(rva, size, va=va, index=index):
                data = bytearray(read(rva, size))
                if rva <= PE(va) + index < rva + size:
                    data[PE(va) + index - rva] ^= 1
                return bytes(data)

            try:
                install(scene, CODE_RVA, symbol, lambda *p: patches.append(p), corrupt)
            except ValueError as error:
                assert f'{va:#010x}' in str(error), (va, index, error)
            else:
                raise AssertionError((hex(va), index))
            assert not scene and not patches, (hex(va), index)


def static_checks(read):
    # ---- guard windows: table integrity
    sites = [s for s, _, _ in guards.SITES]
    assert len(sites) == len(set(sites)) == 25
    assert seeded.GUARD not in sites
    ordered = sorted(sites)
    assert all(b - a >= 7 for a, b in zip(ordered, ordered[1:])), "overlapping guard windows"
    forms = {'4883c218': 'add reg,0x18 (rdx)', '488d7218': 'lea rsi,[rdx+0x18]', '488d4818': 'lea rcx,[rax+0x18]'}
    for site, raw, register in guards.SITES:
        data = bytes.fromhex(raw)
        assert len(data) == 7 and data[:4].hex() in forms, (hex(site), raw)
        # the registers named in the table are the ones the window tests/offsets
        assert (register == 'rax') == (data[:4].hex() == '488d4818'), (hex(site), raw)
    # ---- installer: byte checks, refusal of any flipped byte, patch list
    scene, patches = bytearray(), []
    count = guards.install_seeded_uniform_guards(scene, CODE_RVA, symbol, lambda *p: patches.append(p), read)
    assert count == 25 and [p[0] for p in patches] == [PE(s) for s in sites]
    assert all(p[3] == b'\xe9' and p[1] == raw for p, (_, raw, _) in zip(patches, guards.SITES))
    refuses_every_byte(guards.install_seeded_uniform_guards, [(s, raw) for s, raw, _ in guards.SITES], read)
    # ---- each guard thunk: records the right register, op 2, nonzero -> UD2 tail, stock replay
    iat = 0x8100000
    for (site, raw, register), patch in zip(guards.SITES, patches):
        thunk = guards.guard_thunk(patch[2], site, raw, register, iat)
        move = guards._MOV_RSI[register]
        assert bytes.fromhex(move + 'ba02000000488b8c24000200004989e8') in thunk
        assert thunk.endswith(bytes.fromhex('0f0b')) and bytes.fromhex(raw) in thunk
        assert thunk.count(bytes.fromhex('ff15')) >= 1
    # ---- destroy hook
    scene, patches = bytearray(), []
    assert roots.install_grid_roots(scene, CODE_RVA, symbol, lambda *p: patches.append(p), read) == 1
    assert patches[0][0] == PE(roots.DESTROY) and patches[0][1] == roots.PROLOGUE
    refuses_every_byte(roots.install_grid_roots, [(roots.DESTROY, roots.PROLOGUE)], read)
    thunk = roots.retire_thunk(CODE_RVA, 0x8100008)
    assert thunk.endswith(bytes.fromhex('0f0b')) and bytes.fromhex(roots.PROLOGUE) in thunk
    assert bytes.fromhex('4889fe') in thunk  # root moved to RSI before the image base lands in RDI
    # ---- typed-grid entry: result 3 returns with RAX restored from the spill and nothing else changed
    entry = typedgrid.entry_thunk(CODE_RVA, typedgrid.ROOT, PE(typedgrid.ROOT) + 8, 0x8100010)
    marker = bytes.fromhex('83f803' + '0f84')
    at = entry.index(marker)
    target = at + 3 + 2 + 4 + REL.unpack_from(entry, at + 5)[0]
    restore = bytes(_RESTORE)
    assert entry[target:target + len(restore) + 1] == restore + b'\xc3', "owned-root tail"
    assert entry[at + 9:at + 9 + 3] == bytes.fromhex('83f801'), "status 1/0/2 handling follows"
    assert entry.count(restore) == 4  # null-native tail, owned-root tail, stock tail, focused-stop tail
    print('r22-p2 static checks passed: 25 guard windows, destroy hook, owned-root entry tail')


if __name__ == '__main__':
    path = Path(sys.argv[1])
    read = reader(path)
    static_checks(read)
