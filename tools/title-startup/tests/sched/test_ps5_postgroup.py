"""Post-group stock evidence, installer dry-run and Windows x64/Vulkan fixtures."""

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
import csv
import ctypes as C
import mmap
import re
import struct
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

import installers.sched.attach_ps5_postgroup as mod
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
PRIOR = ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe'
I32 = struct.Struct('<i')
U64 = struct.Struct('<Q')


def census(census_dir):
    def rows(name):
        with (census_dir / name).open(encoding='utf-8', newline='') as stream:
            return list(csv.DictReader(stream, delimiter='\t'))
    packages = [r for r in rows('shard-postgroup-packages.tsv') if r['reach'] == 'direct']
    sites = {}
    for row in packages:
        members = [int(site, 16) for site in row['first_producer'].split(';')]
        assert len(members) == int(row['producers'])
        for site in members:
            assert site not in sites
            sites[site] = row['package']
    direct = {int(r['producer_va'], 16): r for r in rows('shard-postgroup.tsv')
              if r['coverage'] == 'uncovered' and 'reach=direct;' in r['notes'] and r['agc_import'] == '-'}
    assert len(direct) == len(sites) == 49 and set(sites) == set(direct)
    skeleton = [r for r in rows('shard-skeleton.tsv') if re.fullmatch(r'mode 0x(?:8|20)/CRenderer', r['root'])]
    regs = [line.split('\t') for line in (census_dir / 'shard-skeleton-registrations.tsv').read_text(encoding='utf-8').splitlines()]
    assert {(r[0], r[7]) for r in regs if len(r) > 7 and r[3] == 'CRenderer'} == {
        ('0x8', '0x064D2A90'), ('0x20', '0x064D2A90')}
    return direct, skeleton


def verify(elf_file, stages, census_dir):
    direct, skeleton = census(census_dir)
    anchors = ((mod.SITE, mod.WINDOW), *mod.CUTS, *mod.ANCHORS)
    with elf_file.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for site, hexbytes in anchors:
            assert elf_bytes(elf, site, len(bytes.fromhex(hexbytes))).hex() == hexbytes
        for site, r in direct.items():
            target = int(r['sink'].split()[0], 16)
            raw = elf_bytes(elf, site, 5)
            assert raw.hex() == r['stock_bytes'], hex(site)
            assert raw[0] == (0xe9 if site == 0x01BC7213 else 0xe8), hex(site)
            assert site + 5 + I32.unpack_from(raw, 1)[0] == target, hex(site)
        for r in skeleton:
            site, expected = int(r['producer_va'], 16), bytes.fromhex(r['stock_bytes'])
            assert elf_bytes(elf, site, len(expected)) == expected, hex(site)
    print(f'ELF: {len(direct)} direct calls; {len(skeleton)} CRenderer candidate windows; paired-cut anchors matched')
    print('Direct sinks:', dict(Counter(r['sink'].split()[0] for r in direct.values()).most_common()))
    for path in stages:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            patches = []
            code = bytearray()
            assert mod.install_postgroup(code, 0x10000000, lambda name: 0x1000,
                                         lambda *p: patches.append(p), read) == 4
            assert [(r, w, op) for r, w, _, op in patches] == [
                (elf + 0x10000, window, b'\xe9') for elf, window in ((mod.SITE, mod.WINDOW), *mod.CUTS)
            ]
            assert patches[0][2] == 0x10000000 and code
            for site, window in anchors:
                before = bytes(code)
                patches.clear()
                try:
                    mod.install_postgroup(code, 0x10000000, lambda name: 0x1000,
                                          lambda *p: patches.append(p),
                                          lambda r, n: b'\xcc' * n if r == site + 0x10000 else read(r, n))
                except ValueError:
                    assert not patches and bytes(code) == before
                else:
                    raise AssertionError(f'corrupt window at {site:#x} admitted')
            stock = sum(read(site + 0x10000, 5).hex() == r['stock_bytes'] for site, r in direct.items())
            skeleton_stock = 0
            for row in skeleton:
                site, expected = int(row['producer_va'], 16), bytes.fromhex(row['stock_bytes'])
                skeleton_stock += read(site + 0x10000, len(expected)) == expected
            print(f'{path.parent.name}: paired-cut anchors match; {stock}/{len(direct)} unchanged direct calls; '
                  f'{skeleton_stock}/{len(skeleton)} unchanged CRenderer candidate windows')


def fixture_thunk():
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k32.AddVectoredExceptionHandler.restype = C.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    base, iat, site, resume, parity, adapter, recover = 0x100, 0x600, 0x700, 0x750, 0x780, 0x800, 0x880
    # The stock replay reads the RIP target for the synthetic site, with
    # the exact retail disp32. Reserve sparsely and commit just two pages.
    replay_source = site + 6 + I32.unpack(bytes.fromhex(mod.WINDOW)[2:])[0]
    replay_page = replay_source & ~0xfff
    image = k32.VirtualAlloc(None, replay_page + 0x1000, 0x2000, 0x01)
    assert image
    handle = None
    try:
        assert k32.VirtualAlloc(image, 0x2000, 0x1000, 0x40)
        assert k32.VirtualAlloc(image + replay_page, 0x1000, 0x1000, 0x04)
        C.c_uint32.from_address(image + replay_source).value = 0x43c
        code = mod.build_thunk(base, iat, site=site, resume=resume, parity=parity)
        trap = image + base + len(code) - 2
        seen, trapped = [], []
        status = 0
        pixel = 0x1234567887654321

        @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_size_t)
        def pair(arg_image, arg_pixel):
            seen.append((arg_image, arg_pixel))
            return status

        @C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))
        def exception_handler(exc):
            if C.c_uint32.from_address(exc[0]).value != 0xc000001d:
                return 0
            rip = C.c_size_t.from_address(exc[1] + 0xf8)
            if rip.value != trap:
                return 0
            trapped.append(rip.value)
            rip.value = image + recover
            return -1

        def put(off, payload):
            C.memmove(image + off, bytes(payload), len(payload))

        handle = k32.AddVectoredExceptionHandler(1, exception_handler)
        assert handle
        # SysV-to-Win64 callback adapter, entered by the thunk's CALL.
        put(adapter, bytes.fromhex('4889f24889f94883ec2848b8') + U64.pack(C.cast(pair, C.c_void_p).value)
            + bytes.fromhex('ffd04883c428c3'))
        put(iat, U64.pack(image + adapter))
        put(base, code)
        put(site, b'\xe9' + I32.pack(base - site - 5) + b'\x90')
        # All paths restore the Win64 RDI/RSI spills. Stock returns the loaded
        # ESI, native returns preserved RAX, and the scoped VEH sees only UD2.
        put(site + 6, bytes.fromhex('89f05e5fc3'))
        put(resume, bytes.fromhex('5e5fc3'))
        put(recover, bytes.fromhex('b8adde00005e5fc3'))
        caller = 0x900
        prefix = bytes.fromhex('575648b8') + U64.pack(pixel)
        put(caller, prefix + b'\xe9' + I32.pack(site - caller - len(prefix) - 5))
        run = C.WINFUNCTYPE(C.c_uint64)(image + caller)
        parity_word = C.c_uint32.from_address(image + parity)
        for status, expected, p in ((0, 0x43c, 0), (1, pixel, 1), (2, 0xdead, 1), (1, pixel, 0)):
            assert run() == expected and parity_word.value == p, status
        assert seen == [(image, pixel)] * 4 and trapped == [trap]
    finally:
        if handle:
            k32.RemoveVectoredExceptionHandler(handle)
        assert k32.VirtualFree(image, 0, 0x8000)
    print('x64: stock RIP load, preserved RAX, original continuation, parity and exact UD2 tested')


def fixture_lifecycle_thunks():
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    image = k32.VirtualAlloc(None, 0x3000, 0x3000, 0x40)
    assert image
    seen = []

    @C.WINFUNCTYPE(None, C.c_size_t, C.c_size_t, C.c_uint32)
    def buffer(img, ptr, size):
        seen.append((img, ptr, size))

    @C.WINFUNCTYPE(None, C.c_size_t)
    def reset(img):
        seen.append((img,))

    def put(off, payload):
        C.memmove(image + off, bytes(payload), len(payload))

    def jump(src, dst):
        return b'\xe9' + I32.pack(dst - src - 5)

    def adapter(off, callback, registers):
        put(off, bytes.fromhex(registers + '4883ec2848b8') + U64.pack(C.cast(callback, C.c_void_p).value)
            + bytes.fromhex('ffd04883c428c3'))

    def caller(off, thunk, prefix):
        prefix = bytes.fromhex(prefix)
        put(off, prefix + jump(off + len(prefix), thunk))
        return C.WINFUNCTYPE(C.c_uint64, C.c_uint64, C.c_uint32, C.c_uint32)(image + off)

    try:
        adapter(0x20, buffer, '4189d04889f24889f9')
        adapter(0x60, reset, '4889f9')
        put(0xa0, U64.pack(image + 0x20))
        put(0xa8, U64.pack(image + 0x60))
        put(0xb0, U64.pack(image + 0xb8))
        put(0xb8, U64.pack(image + 0xc0))
        put(0xc0, bytes.fromhex('488d0416c3'))  # real indirect stock allocator: RAX=RSI+RDX
        put(0x100, mod.build_alloc(0x100, 0xa0, site=0x1000))
        put(0x400, mod.build_free(0x400, 0xa0, site=0x1100))
        put(0x700, mod.build_reset(0x700, 0xa8, site=0x1200))
        put(0x1005, bytes.fromhex('4883c4085e5fc3'))
        put(0x1105, bytes.fromhex('4889f05e5fc3'))
        put(0x1112, bytes.fromhex('31c05e5fc3'))
        put(0x1207, bytes.fromhex('4889f85e5fc3'))
        alloc = caller(0xa00, 0x100, '57564883ec084889cf89d64489c2')
        free = caller(0xa40, 0x400, '57564889ce')
        close = caller(0xa80, 0x700, '5756')
        assert alloc(image + 0xb0, 24576, 256) == 24832
        assert free(24832, 0, 0) == 24832
        assert free(0, 0, 0) == 0
        assert close(0, 0, 0) == image + 0x1207 + I32.unpack(bytes.fromhex(mod.RESET_WINDOW)[3:])[0]
        assert seen == [(image, 24832, 24576), (image, 24832, 0), (image, 0, 0), (image,)]
    finally:
        assert k32.VirtualFree(image, 0, 0x8000)
    print('x64: allocation receipt preserves the real result; free null/non-null and reset continuations verified')


def rust_tests(scratch, vulkan):
    arena = ROOT / 'crates/skylinevice-arena-host/src'
    deps = ROOT / 'target/arena-host/release/deps'
    refs = ('sched/startup_postgroup.rs', '../../sv-vkcore/src/startup_default_textures.rs', 'ui/startup_font_atlas.rs',
            '../../sv-vkcore/src/vk_formats.rs', '../../sv-stream-bridge/src/stream_upload.rs')
    fixture = '''#![allow(dead_code, unused_imports)]
mod renderer_memory {
    pub(crate) fn with_eager_texture_upload<T>(
        _: impl FnOnce(&ash::Instance, ash::vk::PhysicalDevice, &ash::Device,
                       ash::vk::PhysicalDeviceFeatures, &mut crate::stream_upload::UploadQueue)
            -> anyhow::Result<T>,
    ) -> anyhow::Result<T> { anyhow::bail!("game renderer not started in the fixture") }
}
''' + ''.join(f'#[path = "{(arena / name).as_posix()}"]\nmod {Path(name).stem};\n' for name in refs)
    with tempfile.TemporaryDirectory(prefix='postgroup-tests-', dir=scratch) as out:
        source, binary = Path(out, 'fixture.rs'), Path(out, 'fixture.exe')
        source.write_text(fixture, encoding='utf-8')
        command = ['rustc', '--edition=2024', '--test', str(source), '-o', str(binary),
                   '-L', f'dependency={deps}']
        for name, tag in [('ash', '1a73d902eb6b27d5'), ('anyhow', 'f75d33db06c286de'),
                          ('skylinevice_native_streaming', '961ad782e38a8f4a')]:
            command.extend(('--extern', f'{name}={deps / f"lib{name}-{tag}.rlib"}'))
        subprocess.run(command, check=True)
        subprocess.run([str(binary), 'startup_postgroup::tests', '--nocapture']
                       + (['--include-ignored'] if vulkan else []), check=True, timeout=90)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path)
    parser.add_argument('--scratch', type=Path)
    parser.add_argument('--vulkan', action='store_true')
    args = parser.parse_args()
    stages = [BASELINE, PRIOR] + ([args.reference] if args.reference else [])
    verify(ELF, stages, ROOT / 'target/census')
    fixture_thunk()
    fixture_lifecycle_thunks()
    if args.scratch:
        rust_tests(args.scratch, args.vulkan)
    elif args.vulkan:
        parser.error('--vulkan requires --scratch')


if __name__ == '__main__':
    main()
