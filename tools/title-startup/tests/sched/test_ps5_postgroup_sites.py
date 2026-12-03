"""Validate the literal post-group scope and the seeded-bank detour without title execution."""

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
import mmap
import struct
import subprocess
import tempfile
from pathlib import Path

from tests.sched.test_ps5_postgroup import BASELINE, ELF, PRIOR, ROOT, census, elf_bytes, pe_bytes


def verify(reference, combined):
    import installers.sched.attach_ps5_postgroup_sites as mod

    direct, _ = census(ROOT / 'target/census')
    direct = {site: row for site, row in direct.items() if site not in (0x08D56A84, 0x08D56AEC)}
    assert len(direct) == 47 and set(direct) == set(mod.SITES)
    with ELF.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for site, row in direct.items():
            b = elf_bytes(elf, site, 5)
            assert b.hex() == row['stock_bytes'], hex(site)
            assert b[0] == (0xe9 if site == 0x01BC7213 else 0xe8), hex(site)
            assert site + 5 + struct.unpack_from('<i', b, 1)[0] == mod.SITES[site] == int(row['sink'].split()[0], 16)
        for site, raw in mod.WINDOWS:
            assert elf_bytes(elf, site, len(bytes.fromhex(raw))).hex() == raw, hex(site)
    stages = [BASELINE, PRIOR, reference]
    for path in stages:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            code, patches = bytearray(), []
            mod.install_postgroup_sites(code, 0x10000000, lambda _: 0x1000,
                                        lambda *p: patches.append(p), read)
            assert [r - mod.SHIFT for r, *_ in patches] == [site for site, _, _ in mod.CUTS]
            for site, _ in mod.WINDOWS:
                before = bytes(code)
                original_patches = patches[:]
                try:
                    mod.install_postgroup_sites(code, 0x10000000, lambda _: 0x1000,
                                                lambda *p: patches.append(p),
                                                lambda r, n: b'\xcc' * n if r == site + mod.SHIFT else read(r, n))
                except ValueError:
                    assert bytes(code) == before and patches == original_patches
                else:
                    raise AssertionError(f'corrupt window at {site:#x} admitted')
            print(path.parent.name, 'original direct windows', sum(
                read(site + mod.SHIFT, 5).hex() == row['stock_bytes'] for site, row in direct.items()), '/47')
            if path == reference:
                for site, owner in mod.OWNER_WINDOWS.items():
                    for cut in owner:
                        assert read(cut + mod.SHIFT, 1) == b'\xe9', (hex(site), hex(cut))
                assert read(0x064D812B + mod.SHIFT, 5) == bytes.fromhex('e8a0d70ffc'), 'C27 is not C01'
    if combined:
        with combined.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            for cut, raw, _ in mod.CUTS:
                b = pe_bytes(pe, cut + mod.SHIFT, len(bytes.fromhex(raw)))
                assert b[0] == 0xe9 and b[5:] == b'\x90' * (len(b) - 5), hex(cut)
    print('47 original transfers; installer ownership checks and atomic refusal verified')


def fixture_thunk():
    import installers.sched.attach_ps5_postgroup_sites as mod

    # Keep real register/stack preservation; use synthetic RVAs around one committed page.
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k32.AddVectoredExceptionHandler.restype = C.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    image = k32.VirtualAlloc(None, 0x2000, 0x3000, 0x40)
    assert image
    handler = None
    try:
        caller, site, stock, rejoin, iat, adapter, thunk = 0x40, 0x100, 0x200, 0x300, 0x400, 0x500, 0x600
        i32 = lambda v: struct.pack('<i', v)
        u64 = lambda v: struct.pack('<Q', v)
        jump = lambda start, end: b'\xe9' + i32(end - start - 5)
        put = lambda off, b: C.memmove(image + off, b, len(b))
        status = 0
        seen = []

        @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_uint32, C.c_void_p, C.c_size_t)
        def bridge(arg_image, op, frame, rbp):
            seen.append((arg_image, op, C.c_size_t.from_address(frame + 0xd0).value, rbp))
            return status

        original = (b'\xe8' + i32(stock - site - 5)).hex()
        put(thunk, bytes(mod.build_thunk(thunk, site, original, iat, mod.PRODUCE, rejoin=rejoin)))
        put(iat, u64(image + adapter))
        # SysV (RDI, RSI, RDX, RCX) to Win64 (RCX, RDX, R8, R9).
        put(adapter, bytes.fromhex('4989c94989d04889f24889f94883ec2848b8')
            + u64(C.cast(bridge, C.c_void_p).value) + bytes.fromhex('ffd04883c428c3'))
        # Preserve Win64 nonvolatiles, give four stack words. RDI stays live into stock.
        prefix = bytes.fromhex('5557564889e56a006a006a006a2dbf34120000')
        put(caller, prefix + jump(caller + len(prefix), site))
        put(site, jump(site, thunk))
        # Assert stock sees the exact original pushed return word and stack selector.
        put(stock, bytes.fromhex('488b042448b9') + u64(image + site + 5)
            + bytes.fromhex('4839c8750c48837c24082d750489f8c390b8adde0000c3'))
        epilogue = bytes.fromhex('4883c4205e5f5dc3')
        put(site + 5, epilogue)
        # Native rejoin checks RAX is the null publication, then returns marker.
        put(rejoin, bytes.fromhex('4885c07505b8cefa00005e5f5dc3'))
        run = C.WINFUNCTYPE(C.c_uint64)(image + caller)
        assert run() == 0x1234
        status = 1
        assert run() == 0xface
        assert len(seen) == 2 and all(r[:3] == (image, mod.PRODUCE, 0x2d) and r[3] for r in seen), seen

        reader, word, recover = 0xc00, 0x1500, 0x1600
        rip_load = bytes.fromhex('488b05') + i32(word - site - 7)
        reader_code = bytes(mod.build_thunk(reader, site, rip_load.hex(), iat, mod.READ))
        trap = image + reader + len(reader_code) - 2
        trapped = []

        @C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))
        def stop(exc):
            rip = C.c_size_t.from_address(exc[1] + 0xf8)
            if C.c_uint32.from_address(exc[0]).value != 0xc000001d or rip.value != trap:
                return 0
            trapped.append(rip.value)
            rip.value = image + recover
            return -1

        handler = k32.AddVectoredExceptionHandler(1, stop)
        assert handler
        put(reader, reader_code)
        put(site, jump(site, reader) + b'\x90\x90' + epilogue)
        put(word, u64(0x5678))
        put(recover, bytes.fromhex('b8adde0000') + epilogue)
        status = 0
        assert run() == 0x5678
        status = 2
        assert run() == 0xdead and trapped == [trap]
        assert [row[1] for row in seen[-2:]] == [mod.READ, mod.READ]
    finally:
        if handler:
            assert k32.RemoveVectoredExceptionHandler(handler)
        assert k32.VirtualFree(image, 0, 0x8000)
    print('x64: exact stock return word/stack, native rejoin, reader replay and scoped UD2 verified')


def fixture_rust(scratch):
    modules = ROOT / 'crates/skylinevice-arena-host/src'
    deps = ROOT / 'target/arena-host/release/deps'
    source = '''#![allow(dead_code)]
mod renderer_memory {
    pub(crate) fn with_startup_device<T>(
        _: impl FnOnce(&ash::Instance, ash::vk::PhysicalDevice, &ash::Device) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> { anyhow::bail!("game renderer not started in the fixture") }
}
''' + ''.join(f'#[path = "{(modules / (name + ".rs")).as_posix()}"]\nmod {name};\n'
              for name in ('startup_font_atlas', 'startup_frame_commands', 'startup_prim_typedgrid',
                           'startup_postgroup_sites'))
    with tempfile.TemporaryDirectory(dir=scratch, prefix='pgsites-tests-') as tmp:
        src, exe = Path(tmp, 'fixture.rs'), Path(tmp, 'fixture.exe')
        src.write_text(source, encoding='utf-8')
        command = ['rustc', '--edition=2024', '--test', str(src), '-o', str(exe), '-L', f'dependency={deps}']
        for name, tag in [('ash', '1a73d902eb6b27d5'), ('anyhow', 'f75d33db06c286de')]:
            command.extend(('--extern', f'{name}={deps / f"lib{name}-{tag}.rlib"}'))
        subprocess.run(command, check=True)
        subprocess.run([str(exe), 'startup_postgroup_sites::tests', '--include-ignored', '--nocapture'], check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, required=True)
    parser.add_argument('--combined', type=Path)
    parser.add_argument('--rust-scratch', type=Path, help='run the Rust and RTX 5080 fixtures here')
    args = parser.parse_args()
    verify(args.reference, args.combined)
    fixture_thunk()
    if args.rust_scratch:
        fixture_rust(args.rust_scratch)
