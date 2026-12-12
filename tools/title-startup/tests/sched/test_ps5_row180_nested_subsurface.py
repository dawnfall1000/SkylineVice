"""Offline stock/stage checks and synthetic x64 dispatch checks; never launches retail."""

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
from pathlib import Path
import struct

import installers.sched.attach_ps5_row180_nested_subsurface as bank
from installers.vkcore.attach_ps5_row181_mirror import _MIRROR_OWNER_CELL, _Thunk


def readers(elf, pe):
    phoff, = struct.unpack_from('<Q', elf, 32)
    entsize, count = struct.unpack_from('<HH', elf, 54)
    loads = [struct.unpack_from('<IIQQQQ', elf, phoff + entsize * i) for i in range(count)]
    peoff, = struct.unpack_from('<I', pe, 0x3c)
    ns, = struct.unpack_from('<H', pe, peoff + 6)
    opt, = struct.unpack_from('<H', pe, peoff + 20)
    sections = [struct.unpack_from('<8sIIII', pe, peoff + 24 + opt + 40 * i) for i in range(ns)]

    def read_elf(rva, size):
        va = rva - bank._BASE
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return elf[offset + va - start:offset + va - start + size]
        raise ValueError(f'not file-backed: {va:#x}')

    def read_pe(rva, size):
        for _, _, start, filesz, offset in sections:
            if start <= rva and rva + size <= start + filesz:
                return pe[offset + rva - start:offset + rva - start + size]
        raise ValueError(f'not stage-backed: {rva:#x}')

    return read_elf, read_pe


def run(read_elf, read_pe):
    scene, iats, patches = bytearray(), {}, {}
    scene_rva, iat_rva, reg_rva = 0x10100000, 0x10110000, 0x10120000

    def iat(name):
        return iats.setdefault(name, iat_rva + len(iats) * 8)

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = (target, bytes.fromhex(original))

    bank.install_row180_nested_subsurface(scene, scene_rva, iat, patch, read_elf)
    shared = {0x0386E98C, 0x0386E9BD, 0x0386ED5A, 0x0386EE38,
              *(site for site, _ in bank._BUFFERS), *(site for site, _ in bank._BUFFER_VIEWS)}
    assert len(shared) == 20 and len(patches) == 23
    assert 0x01325D12 + bank._BASE not in patches
    assert read_pe(0x01325D12 + bank._BASE, 5) == bytes.fromhex("e8c9810100")
    guards = {site for site, _ in bank._GUARDS}
    assert guards == {0x036B68D2, 0x036B697E, 0x064DDA53}
    assert set(patches) == {site + bank._BASE for site in shared | guards}
    for site in shared | guards:
        assert read_pe(site + bank._BASE, 1) == b'\xe9', f'no existing staged hook: {site:#x}'
    for site, original in bank._ANCHORS:
        assert read_pe(site + bank._BASE, len(original) // 2).hex() == original
    print('23 original ELF cuts checked; 20 staged factories, three staged guards and untouched anchors confirmed')

    kernel = C.WinDLL('kernel32', use_last_error=True)
    allocate = kernel.VirtualAlloc
    allocate.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    allocate.restype = C.c_void_p
    release = kernel.VirtualFree
    release.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong)
    base = allocate(None, 0x10130000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, body):
        for page in range(rva & -0x1000, (rva + len(body) + 0xfff) & -0x1000, 0x1000):
            if not allocate(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, bytes(body), len(body))

    leaf = reg_rva + 0x1000
    child = reg_rva + 0x1100
    owner = base + bank._OWNER + bank._BASE
    mirror_owner = base + leaf

    def stub(rva, value, stock=False):
        t = _Thunk(rva)
        t.rel('4c8d15', reg_rva)
        t.raw('49893a498972084989521049894a184d8942204d894a28')
        # Also capture RSP slot 0 (return) and +8 (first stack argument).
        t.raw('488b042449894230488b44240849894238')
        t.raw('48b8')
        t.code.extend(struct.pack('<Q', value))
        t.raw('c3')
        put(rva, t.code)

    def execute(site, chain, *, real_owner=True, args=(11,22,33,44,55,66), stack=(77,88,99), r12=123):
        entry = reg_rva + 0x2000
        target, _ = patches[site + bank._BASE]
        t = _Thunk(entry)
        t.raw('55535657415441554883ec68')  # save RBP/RBX/RSI/RDI/R12/R13
        t.raw('488d6c2440488d44245048894500')
        for ret, offset in zip(chain, ('48','58'), strict=True):
            t.rel('488d05', ret + bank._BASE)
            t.raw('48894424' + offset)
        for value, encoding in zip((*args, owner if real_owner else mirror_owner, r12),
                                   ('48bf','48be','48ba','48b9','49b8','49b9','48bb','49bc'), strict=True):
            t.raw(encoding)
            t.code.extend(struct.pack('<Q', value))
        t.raw('4d89e5')  # both stock descriptor source registers get the fixture value
        for offset, value in zip(('00','08','10'), stack, strict=True):
            t.raw('48b8')
            t.code.extend(struct.pack('<Q', value))
            t.raw('48894424'+offset)
        t.rel('488d05', entry + 0x180)
        t.raw('4889442438')
        t.rel('e9', target)
        put(entry, t.code)
        put(entry + 0x180, bytes.fromhex('4883c468415d415c5f5e5b5dc3'))
        fn = C.CFUNCTYPE(C.c_uint64)(base + entry)
        result = fn()
        return result, struct.unpack('<8Q', C.string_at(base + reg_rva, 64))

    try:
        put(scene_rva, scene)
        put(reg_rva, b'\0' * 64)
        put(leaf, b'\0' * 0x140)
        put(bank._OWNER + bank._BASE, b'\0' * 0x98 + struct.pack('<Q', base + child))
        # Mirror factories require the published owner in addition to the ancestry.
        put(_MIRROR_OWNER_CELL + bank._BASE, struct.pack('<Q', mirror_owner))
        for index, name in enumerate((*bank._ROW_EXPORTS.values(), *bank._MIRROR_EXPORTS.values())):
            code = reg_rva + 0x3000 + 0x80 * index
            stub(code, 101 + index)
            put(iats[name], struct.pack('<Q', base + code))
        for site in shared:
            target, original = patches[site + bank._BASE]
            ret = site + bank._BASE + len(original)
            rejoin = 0x0386E9F4 + bank._BASE if site == 0x0386E9BD else ret
            for dest in {ret, rejoin}:
                put(dest, bytes.fromhex('ff642438'))  # synthetic continuation preserves RAX
            if original[0] == 0xe8:
                stock_target = ret + struct.unpack('<i', original[1:])[0]
                stub(stock_target, 213)
        result, cap = execute(0x0386E98C, bank._ROW)
        assert result == 101 and cap[:6] == (0x0386E98C, owner, 44, 77, 55, 33)
        result, cap = execute(0x0386E9BD, bank._ROW)
        assert result == 102 and cap[:3] == (owner, 123, 33)
        result, cap = execute(0x0386ED5A, bank._ROW)
        assert result == 101 and cap[:6] == (0x0386ED5A, owner, 123, 55, 0, 33)
        for site, _ in bank._BUFFERS:
            result, cap = execute(site, bank._ROW)
            expected = (11, 22, 99) if site < 0x0386EB9B else (22, 33, 77)
            assert result == 103 and cap[:5] == (site, owner, *expected)
            result, cap = execute(site, bank._NESTED, real_owner=False)
            assert result == 107 and cap[:5] == (site, mirror_owner, *expected)
        for site, _ in bank._BUFFER_VIEWS:
            result, cap = execute(site, bank._ROW)
            assert result == 104 and cap[:4] == (site, owner, 11, 33)
            result, cap = execute(site, bank._ROW, args=(0,22,0,44,55,66))
            assert result == 213 and cap == (0,22,0,44,55,66,base+site+bank._BASE+5,77)
        result, cap = execute(0x0386EA31, (0,0), real_owner=False)
        assert result == 213 and cap == (11,22,33,44,55,66,base+0x0386EA36+bank._BASE,77)
        result, cap = execute(0x0386EE38, (0,0), real_owner=False)
        assert result == 213 and cap[6] == base + 0x0386EE3D + bank._BASE
        # A zeroed child with the stock arguments is admitted to the geometry
        # producer. Both Boolean results rejoin the stock test of AL.
        geometry = reg_rva + 0x3500
        put(iats[bank._GEOMETRY], struct.pack('<Q', base + geometry))
        valid_args = (base + child, 0, 8, 16, 1, 4)
        for status in (0, 1):
            stub(geometry, status)
            result, cap = execute(0x0386EE38, bank._ROW, args=valid_args)
            assert result == status and cap[:6] == valid_args and cap[7] == owner
        # A scoped VEH resumes only this synthetic cold trampoline. There is
        # deliberately no Win64 unwind metadata on the emitted test shims.
        trap_resume = leaf + 0x200
        put(trap_resume, bytes.fromhex('415a589d488da42480000000b8a6000000ff642438'))
        trapped = []
        cold_start = patches[0x0386EE38 + bank._BASE][0]
        cold_end = patches[bank._GUARDS[0][0] + bank._BASE][0]
        callback_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

        @callback_type
        def resume_cold(pointers):
            record, context = pointers[:2]
            pc = C.c_uint64.from_address(context + 0xf8)
            if (C.c_uint32.from_address(record).value != 0xc000001d
                    or not base + cold_start <= pc.value < base + cold_end):
                return 0
            trapped.append(pc.value)
            pc.value = base + trap_resume
            return -1

        add = kernel.AddVectoredExceptionHandler
        add.argtypes = (C.c_ulong, callback_type)
        add.restype = C.c_void_p
        remove = kernel.RemoveVectoredExceptionHandler
        remove.argtypes = (C.c_void_p,)
        veh = add(1, resume_cold)
        assert veh
        try:
            for chain, real, args in [(bank._ROW, True, (base+child,0,8,16,1,5)),
                                      (bank._NESTED, False, (0,0,0,0,0,0))]:
                assert execute(0x0386EE38, chain, real_owner=real, args=args)[0] == 166
            assert len(trapped) == len(set(trapped)) == 2
        finally:
            assert remove(veh)
        print('synthetic x64: both owner routes, 19 native producer ABIs, null-root stock route, geometry Boolean returns, rejected arguments and stock return checked')
    finally:
        release(base, 0, 0x8000)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path)
    parser.add_argument('staged_pe', type=Path)
    paths = parser.parse_args()
    with paths.elf.open('rb') as a, paths.staged_pe.open('rb') as b:
        with mmap.mmap(a.fileno(), 0, access=mmap.ACCESS_READ) as elf, mmap.mmap(b.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            run(*readers(elf, pe))


if __name__ == '__main__':
    main()
