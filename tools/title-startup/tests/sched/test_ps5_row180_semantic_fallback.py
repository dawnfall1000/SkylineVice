"""Check the exact stock/staged byte windows and execute generated thunks without retail."""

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

import installers.sched.attach_ps5_row180_semantic_fallback as bank
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.sched.test_ps5_row180_nested_subsurface import readers


def run(read_elf, read_pe):
    scene_rva, iat_rva, capture, stubs, entry = (0x10100000, 0x10110000, 0x10120000,
                                                 0x10130000, 0x10140000)
    code, patches, iats = bytearray(), {}, {}

    def read_both(rva, size):
        data = read_elf(rva, size)
        assert data == read_pe(rva, size), f"stage differs at RVA {rva:#x}"
        return data

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = target, bytes.fromhex(original)

    def iat(name):
        return iats.setdefault(name, iat_rva + len(iats) * 8)

    bank.install_row180_semantic_fallback(code, scene_rva, iat, patch, read_both)
    expected_guards = {0x51d60, 0x51e30, 0x32ff08, 0x32ffed,
                       0x3e967d, 0x3e974c, 0x2604a6e, 0x2604b14}
    assert {site for site, _ in bank._INGRESS} == expected_guards
    assert len(patches) == 10
    for bad_site in (*patches, *[elf + bank._BASE for elf, _ in bank._ANCHORS]):
        def corrupt(rva, size):
            good = read_both(rva, size)
            return bytes((good[0] ^ 1,)) + good[1:] if rva == bad_site else good
        try:
            bank.install_row180_semantic_fallback(bytearray(), scene_rva, iat,
                                                   lambda *_: (_ for _ in ()).throw(AssertionError()),
                                                   corrupt)
        except ValueError:
            pass
        else:
            raise AssertionError(f'accepted damaged window {bad_site:#x}')
    print('10 cuts and five anchors match ELF and stage; corrupted windows refused before installation')

    kernel = C.WinDLL('kernel32', use_last_error=True)
    allocate = kernel.VirtualAlloc
    allocate.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    allocate.restype = C.c_void_p
    release = kernel.VirtualFree
    release.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong)
    base = allocate(None, 0x10142000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, body):
        for page in range(rva & -0x1000, (rva + len(body) + 0xfff) & -0x1000, 0x1000):
            if not allocate(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, bytes(body), len(body))

    def stub(rva, result, tag):
        t = _Thunk(rva)
        t.rel('4c8d15', capture)
        t.raw('49893a498972084989521049894a184d8942204d894a28')
        t.raw('488b042449894230488b44240849894238488b44241049894240')
        t.raw('41c74248' + struct.pack('<I', tag).hex())
        t.raw('b8' + struct.pack('<I', result).hex() + 'c3')
        put(rva, t.code)

    def execute(elf):
        target, _ = patches[elf + bank._BASE]
        t = _Thunk(entry)
        t.raw('56574883ec68')  # Win64 nonvolatiles affected by the SysV argument setup
        for value, encoding in zip((11, 22, 33, 44, 55, 66),
                                   ('48bf', '48be', '48ba', '48b9', '49b8', '49b9'), strict=True):
            t.raw(encoding + struct.pack('<Q', value).hex())
        t.raw('48b8' + struct.pack('<Q', 0xbbccddee11223377).hex() + '48890424')
        t.rel('488d05', entry + 0x180)
        t.raw('4889442438')
        t.raw('39c0')  # ZF=1 before the displaced flag-transparent MOV
        t.rel('e9', target)
        put(entry, t.code)
        put(entry + 0x180, bytes.fromhex('4883c4685f5ec3'))
        put(capture, b'\0' * 80)
        result = C.CFUNCTYPE(C.c_uint64)(base + entry)()
        return result, struct.unpack('<10Q', C.string_at(base + capture, 80))

    try:
        put(scene_rva, code)
        owner_rva = bank._OWNER + bank._BASE
        marker_rva = capture + 0x80
        put(marker_rva, struct.pack('<Q', 11))
        for name, addr in zip(bank.EXPORTS, (stubs, marker_rva, stubs + 0x200), strict=True):
            put(iats[name], struct.pack('<Q', base + addr))

        for elf, original in (bank._FACTORY, bank._RETIRE):
            ret = elf + bank._BASE + 5
            put(ret, bytes.fromhex('ff642438'))  # preserve original result
            callee = ret + struct.unpack('<i', bytes.fromhex(original)[1:])[0]
            # Keep bridge and stock captures separate.
            stub(callee, 213, 2)
        for elf, original in bank._INGRESS:
            ret = elf + bank._BASE + len(bytes.fromhex(original))
            t = _Thunk(ret)
            t.raw('0f94c0')   # AL = incoming ZF
            t.rel('4c8d15', capture)
            t.raw('49890a0fb6c041894208ff642438')
            put(ret, t.code)

        prepare, retire = bank._FACTORY[0], bank._RETIRE[0]
        stub(stubs, 1, 1)
        result, cap = execute(prepare)
        assert result == 1 and cap[:6] == (base, 11, 22, 33, 44, 55)
        assert cap[7:10] == (66, 0x77, 1)  # distinct original R9 vs stack tail
        stub(stubs, 0, 1)
        result, cap = execute(prepare)
        assert result == 213 and cap[:6] == (11, 22, 33, 44, 55, 66)
        assert cap[6:8] == (base + bank._BASE + prepare + 5, 0xbbccddee11223377)
        for status in (0, 1):
            stub(stubs + 0x200, status, 1)
            result, cap = execute(retire)
            assert result == 213 and cap[:6] == (11, 22, 33, 44, 55, 66)
            assert cap[6] == base + bank._BASE + retire + 5

        for candidate in (0, 12):
            put(owner_rva, struct.pack('<Q', candidate))
            for site in expected_guards:
                _, cap = execute(site)
                assert cap[:2] == (candidate, 1)  # original RCX and flags

        # All synthetic traps resume only after the actual emitted UD2; never
        # swallow an unexpected AV, illegal instruction, or mis-marshalled call.
        keys = sorted(target for target, _ in patches.values())
        ends = keys[1:] + [scene_rva + len(code)]
        trap_pc = {base + end - 2 for end in ends}
        caught = []
        handler_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

        @handler_ty
        def handler(pointers):
            record, context = pointers[:2]
            pc = C.c_uint64.from_address(context + 0xf8)
            if C.c_uint32.from_address(record).value != 0xc000001d or pc.value not in trap_pc:
                return 0
            caught.append(pc.value)
            pc.value = base + entry + 0x180
            return -1

        add = kernel.AddVectoredExceptionHandler
        add.argtypes = (C.c_ulong, handler_ty)
        add.restype = C.c_void_p
        remove = kernel.RemoveVectoredExceptionHandler
        remove.argtypes = (C.c_void_p,)
        token = add(1, handler)
        assert token
        try:
            stub(stubs, 2, 1)
            stub(stubs + 0x200, 2, 1)
            put(owner_rva, struct.pack('<Q', 11))
            for site in (prepare, *sorted(expected_guards), retire):
                _, cap = execute(site)
                assert cap[9] == (0 if site in expected_guards else 1)
                if site == retire:
                    assert cap[:2] == (base, 11)
            assert len(caught) == 10 and set(caught) == trap_pc
        finally:
            assert remove(token)
        print('synthetic x64: eight exact shell traps, stock flags/RCX, factory ABI/return, stock destructor and exact reject PCs passed')
    finally:
        release(base, 0, 0x8000)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path)
    parser.add_argument('staged_pe', type=Path)
    args = parser.parse_args()
    with args.elf.open('rb') as a, args.staged_pe.open('rb') as b:
        with mmap.mmap(a.fileno(), 0, access=mmap.ACCESS_READ) as elf, mmap.mmap(b.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            run(*readers(elf, pe))
