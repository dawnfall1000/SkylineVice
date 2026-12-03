"""Exercise the SMH thunks and original no-work continuations without booting."""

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
from pathlib import Path

import installers.sched.attach_ps5_row180_smh as smh
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.sched.test_ps5_row180_nested_subsurface import readers

PE = smh._pe
ROOT = _SV_ROOT


def run(read_elf, read_pe):
    scene, iat, entry, data = range(0x10100000, 0x10140000, 0x10000)
    code, imports, patches = bytearray(), {}, {}

    def read(rva, size):
        blob = read_elf(rva, size)
        assert read_pe(rva, size) == blob, f'baseline diverges at {rva:#x}'
        return blob

    def retarget(rva, raw, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = target, bytes.fromhex(raw)

    smh.install_row180_smh(code, scene, lambda n: imports.setdefault(n, iat + 8 * len(imports)), retarget, read)
    assert len(patches) == 3 + len(smh._GUARDS)
    windows = sorted((rva, rva + len(raw)) for rva, (_, raw) in patches.items())
    assert all(end <= following for (_, end), (following, _) in zip(windows, windows[1:]))
    for rva in patches:
        writes = []
        def damaged(addr, size):
            good = read(addr, size)
            return bytes((good[0] ^ 1,)) + good[1:] if addr == rva else good
        try:
            smh.install_row180_smh(bytearray(), scene, imports.__getitem__, lambda *a: writes.append(a), damaged)
        except ValueError:
            assert not writes
        else:
            raise AssertionError(f'accepted damaged window at {rva:#x}')

    kernel = C.WinDLL('kernel32', use_last_error=True)
    va, vf = kernel.VirtualAlloc, kernel.VirtualFree
    va.argtypes, va.restype = (C.c_void_p, C.c_size_t, C.c_uint, C.c_uint), C.c_void_p
    vf.argtypes, vf.restype = (C.c_void_p, C.c_size_t, C.c_uint), C.c_int
    base = va(None, data + 0x4000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, blob):
        blob = bytes.fromhex(blob) if isinstance(blob, str) else bytes(blob)
        for page in range(rva & -0x1000, (rva + len(blob) + 0xfff) & -0x1000, 0x1000):
            if not va(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, blob, len(blob))

    def value(rva, val, fmt='<Q'):
        put(rva, struct.pack(fmt, val))

    def fetch(rva, fmt='<Q'):
        return struct.unpack(fmt, C.string_at(base + rva, struct.calcsize(fmt)))[0]

    def copy(start, end):
        put(PE(start), read(PE(start), end - start))

    def call_at(rva, setup='', *, fake_tls=False):
        t = _Thunk(entry)
        t.raw('5657535541544155415641574883ec28')
        if fake_tls:
            # No system calls/VEH inside this run. Save the real thread TLS vector
            # in a SysV nonvolatile register and restore it before returning.
            t.raw('654c8b242558000000')
            t.rel('488d05', data + 0x100)
            t.raw('654889042558000000')
        t.raw(setup)
        t.rel('e8', rva)
        if fake_tls:
            t.raw('654c89242558000000')
        t.raw('4883c428415f415e415d415c5d5b5f5ec3')
        put(entry, t.code)
        return C.CFUNCTYPE(C.c_uint64)(base + entry)()

    expected = None
    caught = []
    trap_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    @trap_ty
    def handler(p):
        record, context = p[:2]
        pc = C.c_uint64.from_address(context + 0xf8)
        status = C.c_uint32.from_address(record).value
        if status != 0xc000001d or pc.value != expected:
            print(f'unexpected fixture exception {status:#x} at RVA {pc.value - base:#x}', flush=True)
            return 0
        caught.append(pc.value)
        pc.value = base + entry + 0x400
        return -1

    add, remove = kernel.AddVectoredExceptionHandler, kernel.RemoveVectoredExceptionHandler
    add.argtypes, add.restype = (C.c_ulong, trap_ty), C.c_void_p
    remove.argtypes = (C.c_void_p,)
    starts = sorted(target for target, _ in patches.values())
    ends = dict(zip(starts, starts[1:] + [scene + len(code)], strict=True))

    def trap_at(elf):
        nonlocal expected
        expected = base + ends[patches[PE(elf)][0]] - 2
        n = len(caught)
        assert call_at(PE(elf)) == 0xdead
        assert caught[n:] == [expected]
        expected = None

    token = add(1, handler)
    assert token
    try:
        put(entry + 0x400, 'b8adde0000c3')
        put(data, bytes(0x100))
        put(scene, code)
        for rva, (target, raw) in patches.items():
            put(rva, b'\xe9' + struct.pack('<i', target - rva - 5) + b'\x90' * (len(raw) - 5))
        value(imports[smh._SYMBOLS['native']], base + data + 0x10)
        value(imports[smh._SYMBOLS['recipes']], base + data + 0x11)
        value(imports[smh._SYMBOLS['capacity']], base + entry + 0x500)
        value(imports[smh._SYMBOLS['prepare']], base + entry + 0x550)
        for elf, end in [(0x0647E1A1, 0x0647E1A7), (0x0626E6C8, 0x0626E737),
                         (0x0628A6C2, 0x0628A6D1), (0x0628A8F0, 0x0628A903)]:
            copy(elf, end)
        for site in [0x0E676600, 0x0E67660C, 0x0E6764D8, 0x0E6764E4, 0x0E676620,
                     0x0E67662C, 0x0E676594, 0x0E676708, 0x0E676710, 0x0A3E9C98]:
            value(PE(site), 0)
        value(PE(0x09C7B784), 0x3f000000, '<I')
        value(PE(0x0B113F90), 0x13572468, '<I')
        put(PE(0x0647E1A7), '89d8c3')
        put(PE(0x0626E737), 'c3')
        put(PE(0x0628A903), 'b803a92806c3')
        # Stock registration witness: exact return PC and original RAX.
        t = _Thunk(PE(0x03947E20))
        t.rel('488905', data + 0x20)
        t.raw('488b0424')
        t.rel('488905', data + 0x28)
        t.raw('c3')
        put(PE(0x03947E20), t.code)
        # Stub only the external arena allocator; exercise its exact stock caller.
        t = _Thunk(PE(0x014A8520))
        for op, off in [('893d', 0x30), ('8935', 0x34), ('8915', 0x38), ('890d', 0x3c), ('44893d', 0x40)]:
            t.rel(op, data + off)
        t.raw('b8efbeadde' + 'c3')
        put(PE(0x014A8520), t.code)
        t = _Thunk(entry + 0x500)
        t.rel('488b05', data)
        t.raw('c3')
        put(entry + 0x500, t.code)
        t = _Thunk(entry + 0x550)
        t.rel('48893d', data + 0x50)
        t.rel('8935', data + 0x58)
        t.raw('b801000000c3')
        put(entry + 0x550, t.code)

        assert call_at(PE(0x0647E19C), 'b8aabbccdd') == 0x13572468
        assert fetch(data + 0x20) == 0xddccbbaa
        assert fetch(data + 0x28) == base + PE(0x0647E1A1)

        value(data + 0x11, 3, '<B')
        value(0x3c, 0x100, '<I')
        value(0x1d0, 0x200, '<I')
        value(0x210, base + 0x250)
        value(0x250, 0, '<I')
        value(data + 0x100, base + data + 0x1000)
        value(data + 0x2250, 0, '<B')
        value(PE(0x0E7C53BC), 0x1933, '<I')
        assert call_at(PE(0x0647E19C), fake_tls=True) == 0x13572468
        assert fetch(data + 0x50) == base and fetch(data + 0x58, '<I') == 0x1933
        value(data + 0x2250, 6, '<B')
        value(PE(0x0E7C53C8), base + data + 0x80)
        value(data + 0x80, 0x2388, '<I')
        assert call_at(PE(0x0647E19C), fake_tls=True) == 0x13572468
        assert fetch(data + 0x58, '<I') == 0x2388
        value(PE(0x0A3E9C98), 1)
        trap_at(0x0647E19C)  # alternate stock TLS provider not admitted
        value(PE(0x0A3E9C98), 0)

        value(data + 0xd0, 7, '<I')
        value(PE(0x0E676388), base + data + 0xc4)
        assert call_at(PE(0x0626E6C1)) == 0xdeadbeef
        assert fetch(data + 0x30, '<I') == 3 * 0xb0
        value(data + 0x10, 1, '<B')
        value(PE(0x0E676388), 0)
        for configured, wanted in [(0, 0), (3, 1), (8193, 4096)]:
            put(PE(0x0E676600), b'X' * 28)
            value(data, (1 << 32) | configured)
            assert call_at(PE(0x0626E6C1)) == 0xdeadbeef
            assert C.string_at(base + PE(0x0E676600), 28) == bytes(28)
            assert fetch(PE(0x0E676620)) == 0xdeadbeef
            assert fetch(PE(0x0E67662C), '<I') == wanted
            assert [fetch(data + i, '<I') for i in range(0x30, 0x44, 4)] == [wanted * 0xb0, 4, 1, 1, 1]
        value(PE(0x0E676600), 123)
        value(PE(0x0E676608), 456)
        assert call_at(PE(0x0628A6C2)) == 0x0628A903
        assert fetch(PE(0x0E676600)) == fetch(PE(0x0E676608)) == 0
        value(PE(0x0E676594), 1, '<I')
        # Selected nonempty branch traps before touching its missing list.
        trap_at(0x0628A6D1)
        value(data, (1 << 64) - 1)
        trap_at(0x0626E3F7)
        trap_at(0x0626E6C1)
        trap_at(0x0647E19C)
        for site, _, _ in smh._GUARDS[1:]:
            trap_at(site)
    finally:
        remove(token)
        assert vf(base, 0, 0x8000)
    print('SMH stock/ELF windows, registration continuations/TLS lanes, allocator ABI, zero-mask continuation, and exact guard traps passed')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path, nargs='?', default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('baseline', type=Path, nargs='?', default=ROOT / 'target/ps5-boot-current/retail.exe')
    args = parser.parse_args()
    with args.elf.open('rb') as a, args.baseline.open('rb') as b:
        with mmap.mmap(a.fileno(), 0, access=mmap.ACCESS_READ) as elf, mmap.mmap(b.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            run(*readers(elf, pe))


if __name__ == '__main__':
    main()
