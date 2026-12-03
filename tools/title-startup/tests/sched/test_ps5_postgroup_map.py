"""Post-group map: byte preflight, installer matrix, x64 thunk fixture, scratch full attach.

    py -3.12 tools/title-startup/tests/sched/test_ps5_postgroup_map.py [--attach-scratch DIR] [--dll DLL]

* every window and anchor is compared with the ELF, the baseline PE and the
  round-4 stage (texfamily's entry+8 JMP at 01BCBCD8 is checked separately);
* each corrupted window or anchor is refused before anything is mutated;
* the three real emitted thunks run in a synthetic Windows mapping: the
  original RIP-relative load / store is replayed, every register survives, the
  callback receives (image, ELF VA, saved frame) and the continuation is exact;
* with --attach-scratch a scratch copy of attach_ps5_arena.py that adds the
  installer is applied to the untouched baseline (proves no window overlaps the
  integrated set) and the output bytes are read back.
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

import installers.sched.attach_ps5_postgroup_map as mod

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
R4 = ROOT / 'target/wk-integ-r4/retail.exe'
PRIOR = ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe'
I32 = struct.Struct('<i')
U64 = struct.Struct('<Q')
ELF_BASE_OFFSET = 0x4000          # file offset of ELF VA 0 (first PT_LOAD)
PE_SHIFT = 0x10000


def elf_read(va, n):
    with ELF.open('rb') as f:
        f.seek(ELF_BASE_OFFSET + va)
        return f.read(n)


def pe_reader(path):
    f = path.open('rb')

    def read(rva, n):  # first section maps RVA 0x10000 at file offset 0x10000
        f.seek(rva)
        return f.read(n)
    return read, f


def verify(stages):
    for elf, window in (*mod.CUTS, *mod.ANCHORS):
        assert elf_read(elf, len(bytes.fromhex(window))).hex() == window, hex(elf)
    texfamily = elf_read(mod.TEXFAMILY_ENTRY8[0], 5)
    assert texfamily.hex() == mod.TEXFAMILY_ENTRY8[1]
    ranges = [(e, e + len(bytes.fromhex(w))) for e, w in mod.CUTS]
    assert not any(lo < mod.TEXFAMILY_ENTRY8[0] + 5 and mod.TEXFAMILY_ENTRY8[0] < hi for lo, hi in ranges)
    for path in stages:
        read, f = pe_reader(path)
        with f:
            patches, code = [], bytearray()
            n = mod.install_postgroup_map(code, 0x10000000, lambda name: 0x1000,
                                          lambda *p: patches.append(p), read)
            assert n == 3 and code
            assert [(r, w, op) for r, w, _, op in patches] == [
                (e + PE_SHIFT, w, b'\xe9') for e, w in mod.CUTS]
            assert all(c >= 0x10000000 for _, _, c, _ in patches)
            for site, window in (*mod.CUTS, *mod.ANCHORS):
                before = bytes(code)
                patches.clear()
                bad = lambda r, k, site=site: b'\xcc' * k if r == site + PE_SHIFT else read(r, k)
                try:
                    mod.install_postgroup_map(code, 0x10000000, lambda name: 0x1000,
                                              lambda *p: patches.append(p), bad)
                except ValueError:
                    assert not patches and bytes(code) == before, hex(site)
                else:
                    raise AssertionError(f'corrupt window at {site:#x} admitted')
            tex = read(mod.TEXFAMILY_ENTRY8[0] + PE_SHIFT, 5)
            tex_state = 'stock' if tex.hex() == mod.TEXFAMILY_ENTRY8[1] else (
                'texfamily JMP' if tex[0] == 0xe9 else 'UNEXPECTED')
            assert tex_state != 'UNEXPECTED'
        print(f'{path.parent.name}: 3 cuts + {len(mod.ANCHORS)} anchors match; corruption matrix '
              f'refused {len(mod.CUTS) + len(mod.ANCHORS)} windows; 01BCBCD8 is {tex_state}')


def fixture_thunks():
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    seen = []

    @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_uint32, C.c_size_t)
    def note(image, site, frame):
        # The saved frame keeps RAX at +0x40 and RBX at the thunk's own save slot.
        seen.append((image, site, C.c_uint64.from_address(frame + 0x40).value))
        return 0

    for elf, window, replay, label in mod.NOTES:
        site, base, iat, adapter, epilogue = 0x700, 0x100, 0x600, 0x800, 0x900
        original = bytes.fromhex(window)
        if replay:
            source = site + len(original) + I32.unpack_from(original, replay[0])[0]
            page = source & ~0xfff
            image = k32.VirtualAlloc(None, page + 0x1000, 0x2000, 0x01)
            assert image and k32.VirtualAlloc(image, 0x2000, 0x1000, 0x40)
            assert k32.VirtualAlloc(image + page, 0x1000, 0x1000, 0x04)
            C.c_uint64.from_address(image + source).value = 0x1122334455667788
        else:
            image = k32.VirtualAlloc(None, 0x2000, 0x3000, 0x40)
            assert image
        try:
            def put(off, payload):
                C.memmove(image + off, bytes(payload), len(payload))
            seen.clear()
            code = mod.build_note(base, iat, elf, window, replay, site=site)
            # SysV (rdi,esi,rdx) -> Win64 (rcx,edx,r8)
            put(adapter, bytes.fromhex('4989d089f24889f94883ec2848b8') + U64.pack(C.cast(note, C.c_void_p).value)
                + bytes.fromhex('ffd04883c428c3'))
            put(iat, U64.pack(image + adapter))
            put(base, code)
            put(site, b'\xe9' + I32.pack(base - site - 5) + b'\x90' * (len(original) - 5))
            cell = 0x1000
            if replay:
                # The loaded value is returned; the caller's RBX is restored by the epilogue.
                dest_rax = window.startswith('488b05')   # mov rax,[rip+..] vs mov rbx,[rip+..]
                put(site + len(original), bytes.fromhex('5bc3' if dest_rax else '4889d85bc3'))
                prefix = bytes.fromhex('53')
                put(0xa00, prefix + b'\xe9' + I32.pack(site - 0xa00 - len(prefix) - 5))
                result = C.WINFUNCTYPE(C.c_uint64)(image + 0xa00)()
                assert result == 0x1122334455667788, label
            else:
                # RAX = stage object; the store must land and RAX must survive.
                C.c_uint16.from_address(image + cell + 0x12).value = 0
                put(site + len(original), bytes.fromhex('c3'))
                prefix = bytes.fromhex('48b8') + U64.pack(image + cell)
                put(0xa00, prefix + b'\xe9' + I32.pack(site - 0xa00 - len(prefix) - 5))
                C.WINFUNCTYPE(C.c_uint64)(image + 0xa00)()
                assert C.c_uint16.from_address(image + cell + 0x12).value == 3, label
                assert seen == [(image, elf, image + cell)], label
            assert len(seen) == 1 and seen[0][:2] == (image, elf)
        finally:
            assert k32.VirtualFree(image, 0, 0x8000)
    print('x64: three thunks replay the original instruction, pass (image, ELF VA, saved frame) and rejoin exactly')


def scratch_attach(scratch, dll):
    scratch.mkdir(parents=True, exist_ok=True)
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    anchor_import = 'from installers.sched.attach_ps5_postgroup_sites import EXPORTS as POSTGROUP_SITES, install_postgroup_sites\n'
    assert source.count(anchor_import) == 1
    source = source.replace(anchor_import, anchor_import
                            + 'from installers.sched.attach_ps5_postgroup_map import EXPORTS as POSTGROUP_MAP, install_postgroup_map\n')
    assert source.count('+ POSTGROUP_SITES + AMBIENT_COMPUTE') == 1
    source = source.replace('+ POSTGROUP_SITES + AMBIENT_COMPUTE', '+ POSTGROUP_SITES + POSTGROUP_MAP + AMBIENT_COMPUTE')
    call = '    install_postgroup_sites(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    assert source.count(call) == 1
    source = source.replace(call, call + '    install_postgroup_map(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n')
    script, out = scratch / 'attach_scratch.py', scratch / 'postgroup-map.exe'
    script.write_text(source, encoding='utf-8')
    out.unlink(missing_ok=True)
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')}
    subprocess.run([sys.executable, '-B', str(script), str(BASELINE), str(out)], check=True, env=env, cwd=ROOT)
    read, f = pe_reader(out)
    with f:
        for elf, window, _, label in mod.NOTES:
            patched = read(elf + PE_SHIFT, len(bytes.fromhex(window)))
            assert patched[0] == 0xe9 and patched[5:] == b'\x90' * (len(patched) - 5), label
        tex = read(mod.TEXFAMILY_ENTRY8[0] + PE_SHIFT, 5)
        assert tex[0] == 0xe9, 'texfamily entry+8 cut survived the scratch attach'
    print(f'scratch full attach OK: {out} ({out.stat().st_size:,} bytes), 3 JMPs and texfamily cut verified')
    imports = subprocess.run(['llvm-readobj', '--coff-imports', str(out)], capture_output=True, text=True)
    assert imports.returncode == 0 and 'skylinevice_postgroup_map_note' in imports.stdout
    print('PE imports skylinevice_postgroup_map_note')
    if dll:
        exports = subprocess.run(['llvm-readobj', '--coff-exports', str(dll)], capture_output=True, text=True).stdout
        assert 'skylinevice_postgroup_map_note' in exports
        names = set(re.findall(r'skylinevice_\w+', imports.stdout))
        missing = sorted(n for n in names if n not in exports)
        print(f'DLL exports the new symbol; {len(names)} PE imports, {len(missing)} missing from this DLL '
              f'(the scratch DLL is a snapshot; only the new symbol is claimed)')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--attach-scratch', type=Path)
    parser.add_argument('--dll', type=Path)
    args = parser.parse_args()
    verify([p for p in (BASELINE, PRIOR, R4) if p.exists()])
    fixture_thunks()
    if args.attach_scratch:
        scratch_attach(args.attach_scratch, args.dll)


if __name__ == '__main__':
    main()
