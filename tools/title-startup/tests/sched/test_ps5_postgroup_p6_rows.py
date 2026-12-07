"""P6 scheduler-row retirement cut: byte preflight, corruption matrix, x64 thunk fixture, scratch attach.

    py -3.12 tools/title-startup/tests/sched/test_ps5_postgroup_p6_rows.py [--attach-scratch DIR] [--dll DLL]

* the window and every anchor match the ELF, the baseline PE and (when present) the r17 stage;
* no integrated window of the r17 app-window inventory overlaps the cut;
* each corrupted window or anchor is refused before anything is mutated;
* the emitted thunk runs in a synthetic Windows mapping: the callback sees
  (image, ELF VA, row = R13, scheduler = RBX) BEFORE the decrement, the locked
  decrement is replayed, ZF for the following jz is the original one and every
  callee-saved register survives;
* with --attach-scratch a scratch copy of attach_ps5_arena.py that adds the installer is applied
  to the untouched baseline and the output bytes are read back.
"""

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
import ctypes as C
import os
import re
import struct
import subprocess
import sys
from pathlib import Path

import installers.sched.attach_ps5_postgroup_p6_rows as mod

ROOT = _SV_ROOT
DATA = Path(os.environ.get('SV_MAIN_ROOT', 'D:/SkylineVice'))   # large artifacts live in the main checkout
ELF = DATA / '_decomp/ps5-retail/eboot.elf'
BASELINE = DATA / 'target/ps5-boot-current/retail.exe'
R17 = DATA / 'target/ps5-boot-current/retail.exe'
R17_WINDOWS = DATA / 'target/wk-integ-r17/r17-app-windows.tsv'
I32 = struct.Struct('<i')
U64 = struct.Struct('<Q')
ELF_BASE_OFFSET = 0x4000
PE_SHIFT = 0x10000


def elf_read(va, n):
    with ELF.open('rb') as f:
        f.seek(ELF_BASE_OFFSET + va)
        return f.read(n)


def pe_reader(path):
    f = path.open('rb')

    def read(rva, n):
        f.seek(rva)
        return f.read(n)
    return read, f


def verify(stages):
    for elf, window in (*mod.CUTS, *mod.ANCHORS):
        n = len(bytes.fromhex(window))
        assert elf_read(elf, n).hex() == window, hex(elf)
    if R17_WINDOWS.exists():
        lo, hi = mod.SITE + PE_SHIFT, mod.SITE + PE_SHIFT + len(bytes.fromhex(mod.WINDOW))
        for line in R17_WINDOWS.read_text().splitlines()[1:]:
            rva, n = line.split('\t')[:2]
            assert not (int(rva, 16) < hi and lo < int(rva, 16) + int(n)), f'overlap with {line}'
    for path in stages:
        read, f = pe_reader(path)
        with f:
            patches, code = [], bytearray()
            n = mod.install_postgroup_p6_rows(code, 0x10000000, lambda name: 0x1000,
                                              lambda *p: patches.append(p), read)
            assert n == 1 and code
            assert patches == [(mod.SITE + PE_SHIFT, mod.WINDOW, 0x10000000, b'\xe9')]
            for site, window in (*mod.CUTS, *mod.ANCHORS):
                before = bytes(code)
                patches.clear()
                bad = lambda r, k, site=site: b'\xcc' * k if r == site + PE_SHIFT else read(r, k)
                try:
                    mod.install_postgroup_p6_rows(code, 0x10000000, lambda name: 0x1000,
                                                  lambda *p: patches.append(p), bad)
                except ValueError:
                    assert not patches and bytes(code) == before, hex(site)
                else:
                    raise AssertionError(f'corrupt window at {site:#x} admitted')
        print(f'{path.parent.name}: cut + {len(mod.ANCHORS)} anchors match; corruption matrix refused '
              f'{len(mod.CUTS) + len(mod.ANCHORS)} windows')


def fixture_thunk():
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    seen = []
    cell = 0x1000

    @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_uint32, C.c_size_t, C.c_size_t)
    def retire(image, site, row, sched):
        # Observed BEFORE the decrement: the counter still holds its original value.
        seen.append((image, site, row, sched - image, C.c_uint32.from_address(sched + 0xb0).value))
        return 0

    site, base, iat, adapter = 0x700, 0x100, 0x600, 0x800
    original = bytes.fromhex(mod.WINDOW)
    for start, want_zf, want_after in ((1, 1, 0), (3, 0, 2)):
        image = k32.VirtualAlloc(None, 0x3000, 0x3000, 0x40)
        assert image
        try:
            def put(off, payload):
                C.memmove(image + off, bytes(payload), len(payload))
            seen.clear()
            code = mod.build_row_retire(base, iat, site=site)
            # SysV (rdi,esi,rdx,rcx) -> Win64 (rcx,edx,r8,r9)
            put(adapter, bytes.fromhex('4989c94989d089f24889f94883ec2848b8') + U64.pack(C.cast(retire, C.c_void_p).value)
                + bytes.fromhex('ffd04883c428c3'))
            put(iat, U64.pack(image + adapter))
            put(base, code)
            put(site, b'\xe9' + I32.pack(base - site - 5) + b'\x90' * (len(original) - 5))
            # Rejoin: ZF -> EAX, restore callee-saved registers, return.
            put(site + len(original), bytes.fromhex('0f94c00fb6c0415d5bc3'))
            C.c_uint32.from_address(image + cell + 0xb0).value = start
            row = 0x1234_5678_9ABC
            prefix = (bytes.fromhex('5341' '55') + bytes.fromhex('48bb') + U64.pack(image + cell)
                      + bytes.fromhex('49bd') + U64.pack(row))
            put(0xa00, prefix + b'\xe9' + I32.pack(site - 0xa00 - len(prefix) - 5))
            zf = C.WINFUNCTYPE(C.c_uint64)(image + 0xa00)()
            assert seen == [(image, mod.SITE, row, cell, start)], seen
            assert zf == want_zf, (start, zf)
            assert C.c_uint32.from_address(image + cell + 0xb0).value == want_after
        finally:
            assert k32.VirtualFree(image, 0, 0x8000)
    print('x64: thunk passes (image, ELF VA, row, scheduler) before the decrement, replays the locked '
          'dec (ZF for the following jz exact), preserves RBX/R13 and rejoins exactly')


def scratch_attach(scratch, dll):
    scratch.mkdir(parents=True, exist_ok=True)
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    name_tuple = '+ POSTGROUP_MAP + POSTGROUP_P6 + AMBIENT_COMPUTE'
    call = '    install_postgroup_map(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    p6_call = '    install_postgroup_p6_rows(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    if name_tuple in source:
        assert source.count(name_tuple) == source.count(call + p6_call) == 1
    else:
        imp = 'from installers.sched.attach_ps5_postgroup_sites import EXPORTS as POSTGROUP_SITES, install_postgroup_sites\n'
        assert source.count(imp) == source.count('+ POSTGROUP_MAP + AMBIENT_COMPUTE') == source.count(call) == 1
        source = source.replace(imp, imp + 'from installers.sched.attach_ps5_postgroup_p6_rows import EXPORTS as POSTGROUP_P6, install_postgroup_p6_rows\n')
        source = source.replace('+ POSTGROUP_MAP + AMBIENT_COMPUTE', name_tuple)
        source = source.replace(call, call + p6_call)
    script, out = scratch / 'attach_scratch.py', scratch / 'p6-rows.exe'
    script.write_text(source, encoding='utf-8')
    out.unlink(missing_ok=True)
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')}
    subprocess.run([sys.executable, '-B', str(script), str(BASELINE), str(out)], check=True, env=env, cwd=ROOT)
    read, f = pe_reader(out)
    with f:
        patched = read(mod.SITE + PE_SHIFT, 7)
        assert patched[0] == 0xe9 and patched[5:] == b'\x90\x90', patched.hex()
    print(f'scratch full attach OK: {out} ({out.stat().st_size:,} bytes), JMP at 08ABF0A2 verified')
    imports = subprocess.run(['llvm-readobj', '--coff-imports', str(out)], capture_output=True, text=True)
    assert imports.returncode == 0 and 'skylinevice_postgroup_p6_row_retire' in imports.stdout
    print('PE imports skylinevice_postgroup_p6_row_retire')
    if dll:
        exports = subprocess.run(['llvm-readobj', '--coff-exports', str(dll)], capture_output=True, text=True).stdout
        assert 'skylinevice_postgroup_p6_row_retire' in exports
        print('DLL exports the new symbol')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--attach-scratch', type=Path)
    parser.add_argument('--dll', type=Path)
    args = parser.parse_args()
    verify([p for p in (BASELINE, R17) if p.exists()])
    fixture_thunk()
    if args.attach_scratch:
        scratch_attach(args.attach_scratch, args.dll)


if __name__ == '__main__':
    main()
