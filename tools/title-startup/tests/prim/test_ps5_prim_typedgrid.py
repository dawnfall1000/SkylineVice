"""Exercise the native typed-grid owner, emitted Win64 fixture, and patch windows."""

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
import json
import mmap
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import installers.prim.attach_ps5_prim_typedgrid as mod

ROOT = _SV_ROOT
U64 = struct.Struct('<Q')
U32 = struct.Struct('<I')
I32 = struct.Struct('<i')


def pe_bytes(data, rva, n):
    pe = U32.unpack_from(data, 0x3c)[0]
    sections = struct.unpack_from('<H', data, pe + 6)[0]
    table = pe + 24 + struct.unpack_from('<H', data, pe + 20)[0]
    for i in range(sections):
        _, va, size, offset = struct.unpack_from('<IIII', data, table + i * 40 + 8)
        if va <= rva and rva + n <= va + size:
            return data[offset + rva - va:offset + rva - va + n]
    raise ValueError(f'not file-backed: {rva:#x}')


def elf_bytes(data, va, n):
    table = U64.unpack_from(data, 0x20)[0]
    size, count = struct.unpack_from('<HH', data, 0x36)
    for i in range(count):
        kind, _, offset, vaddr, _, filesz = struct.unpack_from('<IIQQQQ', data, table + i * size)
        if kind == 1 and vaddr <= va and va + n <= vaddr + filesz:
            return data[offset + va - vaddr:offset + va - vaddr + n]
    raise ValueError(f'not file-backed: {va:#x}')


def check_prerender_owner(elf):
    pairs = (
        (0x029A2C50, 0x029A2C82, 0x0CDC69F0),
        (0x029A2CB6, 0x029A2CDA, 0x0CDC6A00),
        (0x029A2D0E, 0x029A2D32, 0x0CDC6A10),
        (0x029A2D66, 0x029A2D8A, 0x0CDC6A20),
        (0x029A2DC4, 0x029A2DE8, 0x0CDC6A30),
        (0x029A2E1C, 0x029A2E40, 0x0CDC6A70),
        (0x029A2EAE, 0x029A2ED2, 0x0CDC6A40),
        (0x029A2F06, 0x029A2F2A, 0x0CDC6A60),
        (0x029A2F5E, 0x029A2F83, 0x0CDC6A50),
        (0x025D56A2, 0x025D56CD, None),
        (0x025D56FD, 0x025D571B, None),
        (0x025D574B, 0x025D5769, None),
    )
    for root, raw, cell in pairs:
        for ret, target in ((root, mod.ROOT), (raw, mod.RAW)):
            call = elf_bytes(elf, ret - 5, 5)
            assert call[0] == 0xE8 and ret + struct.unpack_from('<i', call, 1)[0] == target
        assert elf_bytes(elf, root, 4) == bytes.fromhex('4883c420')
        if cell is not None:
            view_store = raw if raw != 0x029A2F83 else 0x029A2F8A
            for at, target in ((root + 4, cell), (view_store, cell + 8)):
                store = elf_bytes(elf, at, 7)
                assert store[:3] == bytes.fromhex('488905')
                assert at + 7 + struct.unpack_from('<i', store, 3)[0] == target
    for ret in (0x029A2FA3, 0x029A2FB4):
        call = elf_bytes(elf, ret - 5, 5)
        assert call[0] == 0xE8 and ret + struct.unpack_from('<i', call, 1)[0] == 0x025D5650

    base = 0x20000000
    code = bytes(mod.prerender_thunk(base, 0x30000000))
    assert bytes.fromhex('4883ec1048892c2448895c24084889e2') in code
    for rejoin in (0x025D5B25, 0x025D5AFA, 0x025D5BB0, 0x025D5BBF):
        jumps = [i for i in range(len(code) - 4) if code[i] == 0xe9
                 and base + i + 5 + struct.unpack_from('<i', code, i + 1)[0] == mod._pe(rejoin)]
        assert len(jumps) == 1, hex(rejoin)
        if rejoin == 0x025D5B25:
            assert code[jumps[0] - 5:jumps[0]] == bytes.fromhex(mod.PRERENDER_WINDOW)
    assert code.endswith(bytes.fromhex('0f0b'))


def check_windows(elf_path, pe_paths):
    windows = (*mod.WINDOWS, (mod.RAW, mod.PROLOGUE))
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, hex_bytes in windows:
            expected = bytes.fromhex(hex_bytes)
            assert elf_bytes(elf, va, len(expected)) == expected, hex(va)
        check_prerender_owner(elf)
    for path in pe_paths:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            for va, hex_bytes in windows:
                expected = bytes.fromhex(hex_bytes)
                assert pe_bytes(pe, va + 0x10000, len(expected)) == expected, (path, hex(va))
            record = []
            assert mod.install_prim_typedgrid(bytearray(), 0x20000000, lambda _: 0x30000000,
                                             lambda *args: record.append(args), lambda r, n: pe_bytes(pe, r, n)) == len(mod.WINDOWS)
            assert [v[0] for v in record] == [va + 0x10000 for va, _ in mod.WINDOWS]
            for wrong, _ in mod.WINDOWS:
                def corrupt(r, n):
                    if r == wrong + 0x10000:
                        return b'\xcc' * n
                    return pe_bytes(pe, r, n)
                record.clear()
                try:
                    mod.install_prim_typedgrid(bytearray(), 0x20000000, lambda _: 0x30000000,
                                               lambda *args: record.append(args), corrupt)
                except ValueError:
                    assert not record
                else:
                    raise AssertionError('corrupt prologue admitted')
        print(f'entry windows and corruption rejection: {path}', flush=True)


def exercise_thunks():
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k32.AddVectoredExceptionHandler.restype = C.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    image = k32.VirtualAlloc(None, 0x2000, 0x3000, 0x40)
    assert image
    mode, failures, hits, trap_sites = [0], [], [], set()
    args = [0x111, 0x222, 0x333, 0x444, 0x555, 0x666, 0x777, 0x888, 0x999]
    bridge = C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_uint32, C.c_size_t)
    vectored = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))

    @bridge
    def callback(base, site, spill):
        def word(offset):
            return C.c_uint64.from_address(spill + offset).value
        try:
            assert base == image
            assert site in (mod.ROOT, mod.SAMPLED, mod.RAW)
            assert word(0xd0) == base + 0x1000 + caller_prefix_size + 5
            assert [word(i) for i in (0x20, 0x28, 0x30, 0x38, 0x18, 0x10, 0xd8, 0xe0, 0xe8)] == args
        except AssertionError as error:
            failures.append(error)
        hits.append(site)
        if mode[0] == 3:  # r22-p2: owned root, the host wrote RAX into the saved slot
            C.c_uint64.from_address(spill + 0x40).value = 0xcafe
        return mode[0]

    @vectored
    def expected_trap(exception):
        record, context = exception[0], exception[1]
        if C.c_uint32.from_address(record).value != 0xc000001d:
            return 0
        rip = C.c_uint64.from_address(context + 0xf8)
        if rip.value not in trap_sites:
            return 0
        rip.value = image + 0x960
        return -1

    handle = k32.AddVectoredExceptionHandler(1, expected_trap)
    assert handle
    try:
        def emit(off, code):
            C.memmove(image + off, bytes(code), len(code))

        def imm(op, value):
            return bytes.fromhex(op) + U32.pack(value)

        # SysV-to-Win64 callback adapter; _SAVE retains incoming guest state.
        address = C.cast(callback, C.c_void_p).value
        emit(0x900, bytes.fromhex('4989d04889f24889f94883ec2848b8') + U64.pack(address)
             + bytes.fromhex('ffd04883c428c3'))
        emit(0x950, U64.pack(image + 0x900))
        emit(0x960, bytes.fromhex('b8adde0000c3'))
        # Stock continuation after push rbp/mov rbp,rsp/push r15/push r14.
        # Return ecx + stack arg 8; distinguishes restored registers and stack.
        emit(0x808, bytes.fromhex('89c8034518415e415f5dc3'))
        caller = bytearray.fromhex('57564883ec28')  # preserve Win64 RDI/RSI
        for op, value in zip(('bf','be','ba','b9','41b8','41b9'), args):
            caller.extend(imm(op, value))
        for op, value in zip(('48c70424','48c7442408','48c7442410'), args[6:]):
            caller.extend(imm(op, value))
        caller_prefix_size = len(caller)
        caller.extend(b'\xe8' + I32.pack(0x800 - (0x1000 + len(caller) + 5)))
        caller.extend(bytes.fromhex('4883c4285e5fc3'))
        emit(0x1000, caller)
        run = C.WINFUNCTYPE(C.c_uint32)(image + 0x1000)
        for site in (mod.ROOT, mod.SAMPLED, mod.RAW):
            thunk = mod.entry_thunk(0x100, site, 0x808, 0x950)
            assert 0x100 + len(thunk) < 0x800
            trap_sites.add(image + 0x100 + len(thunk) - 2)
            emit(0x100, thunk)
            emit(0x800, b'\xe9' + I32.pack(0x100 - 0x805) + b'\x90' * 3)
            for status, expected in ((0, args[3] + args[7]), (1, 0), (2, 0xdead), (3, 0xcafe)):
                mode[0] = status
                assert run() == expected, (hex(site), status)
        assert len(hits) == 12 and not failures, (hits, failures)
    finally:
        k32.RemoveVectoredExceptionHandler(handle)
        assert k32.VirtualFree(image, 0, 0x8000)
    print('x64 hooked entries: 12 calls; exact SysV spill, stock continuation, native return, owned root (RAX), focused stop', flush=True)


def exercise_lifecycle():
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    # Reserve the original RVAs, commit only the used pages; no retail code runs.
    image = k32.VirtualAlloc(None, 0x0D0D0000, 0x2000, 0x40)
    assert image
    mode, failures, hits = [0], [], []
    cell, cold, rebuild = 0x0D0C5510, mod.RECREATE + 0x10000 + 14, 0x01BD55DE
    bridge = C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_uint32)

    @bridge
    def callback(base, site):
        if base != image or site not in dict(mod.LIFECYCLE_WINDOWS):
            failures.append((base, site))
        hits.append(site)
        return mode[0]

    def emit(off, code):
        for page in range(off & ~0xfff, (off + len(code) + 0xfff) & ~0xfff, 0x1000):
            assert k32.VirtualAlloc(image + page, 0x1000, 0x1000, 0x40) == image + page
        C.memmove(image + off, bytes(code), len(code))

    try:
        address = C.cast(callback, C.c_void_p).value
        emit(0x1900, bytes.fromhex('89f24889f94883ec2848b8') + U64.pack(address)
             + bytes.fromhex('ffd04883c428c3'))
        emit(0x1950, U64.pack(image + 0x1900))
        emit(cold, bytes.fromhex('b801000000c3'))
        emit(rebuild, bytes.fromhex('b802000000c3'))
        emit(cell, U64.pack(0))
        emit(0x1000, mod.lifecycle_thunk(0x1000, mod.RECREATE, 0x1950,
                                       dict(mod.LIFECYCLE_WINDOWS)[mod.RECREATE]))
        run = C.WINFUNCTYPE(C.c_uint32)(image + 0x1000)
        assert run() == 1
        emit(cell, U64.pack(7))
        assert run() == 2
        emit(cell, U64.pack(0))
        mode[0] = 1
        assert run() == 2
        mode[0] = 0
        for va, original in mod.LIFECYCLE_WINDOWS[1:]:
            site = va + 0x10000
            n = len(bytes.fromhex(original))
            disp = I32.unpack_from(bytes.fromhex(original), n - 4)[0]
            slot = site + n + disp
            if va == 0x03C627DD:
                # Preserve the live XMM0 across the bridge, then replay its write.
                emit(slot, b'\xff' * 16)
                emit(site + n, bytes.fromhex('c3'))
                emit(0x800, bytes.fromhex('c5f857c0e9') + I32.pack(0x1000 - 0x809))
                result = C.WINFUNCTYPE(None)(image + 0x800)
            else:
                emit(slot, U64.pack(0x12345678))
                if va == 0x062F3A02:
                    emit(0x800, bytes.fromhex('53e8') + I32.pack(0x1000 - 0x806) + bytes.fromhex('5bc3'))
                    emit(site + n, bytes.fromhex('4889d8c3'))  # RBX, preserved by wrapper
                else:
                    emit(0x800, bytes.fromhex('57e8') + I32.pack(0x1000 - 0x806) + bytes.fromhex('5fc3'))
                    emit(site + n, bytes.fromhex('4889f8c3'))  # RDI, preserved by wrapper
                result = C.WINFUNCTYPE(C.c_uint64)(image + 0x800)
            emit(0x1000, mod.lifecycle_thunk(0x1000, va, 0x1950, original))
            value = result()
            if va == 0x03C627DD:
                assert C.string_at(image + slot, 16) == bytes(16)
            else:
                assert value == 0x12345678
        assert not failures and len(hits) == 8, (failures, hits)
    finally:
        assert k32.VirtualFree(image, 0, 0x8000)
    print('x64 lifecycle: 8 calls; cold, stock rebuild, native rebuild and relocated loads/store', flush=True)


def run_rust(scratch, vulkan):
    arena = ROOT / 'crates/skylinevice-arena-host/src'
    dep = ROOT / 'target/arena-host/release/deps'
    refs = {
        'vk_buffers': ROOT / 'crates/sv-vkcore/src/vk_buffers.rs',
        'startup_frame_commands': ROOT / 'crates/sv-frame/src/startup_frame_commands.rs',
        'startup_prim_typedgrid': arena / 'prim/startup_prim_typedgrid.rs',
    }
    fixture = '''#![allow(dead_code)]
mod vk_device {
    pub(crate) fn with_startup_device<T>(
        _: impl FnOnce(&ash::Instance, ash::vk::PhysicalDevice, &ash::Device) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> { anyhow::bail!("renderer entry routing is not installed in the fixture") }
}
mod startup_prim_grid_roots {
    pub(crate) unsafe fn admit(_: usize, _: u32, _: *const u8) -> u32 {
        panic!("shared grid-root admission is not part of this fixture")
    }
}
''' + ''.join(f'#[path = {json.dumps(path.as_posix())}]\nmod {name};\n' for name, path in refs.items())
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='typedgrid-', dir=scratch) as out:
        source, binary = Path(out, 'fixture.rs'), Path(out, 'fixture.exe')
        source.write_text(fixture, encoding='utf-8')
        subprocess.run(['rustc', '--edition=2024', '--test', str(source), '-o', str(binary),
                        '-L', f'dependency={dep}', '--extern', f'ash={dep / "libash-1a73d902eb6b27d5.rlib"}',
                        '--extern', f'anyhow={dep / "libanyhow-f75d33db06c286de.rlib"}'], check=True)
        env = dict(os.environ, VK_LOADER_LAYERS_DISABLE='~implicit~')
        subprocess.run([str(binary), '--nocapture', 'startup_prim_typedgrid::'] + (['--include-ignored'] if vulkan else []),
                       check=True, timeout=90, env=env)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--scratch', required=True, type=Path)
    parser.add_argument('--vulkan', action='store_true')
    args = parser.parse_args()
    check_windows(ROOT / '_decomp/ps5-retail/eboot.elf', [ROOT / f'target/{stage}/retail.exe' for stage in (
        'ps5-boot-current',)])
    exercise_thunks()
    exercise_lifecycle()
    run_rust(args.scratch, args.vulkan)


if __name__ == '__main__':
    main()
