"""Verify row-180 mode-7 patch windows and execute their x64 in a synthetic PE mapping."""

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

import installers.sched.attach_ps5_row180_post_depth_mode7 as mode7
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.sched.test_ps5_row180_nested_subsurface import readers


def run(read_elf, read_pe):
    scene, iats, patches = bytearray(), {}, {}
    scene_rva, iat_rva = 0x10100000, 0x10110000

    def iat(name):
        return iats.setdefault(name, iat_rva + len(iats) * 8)

    def patch(site, original, target, opcode):
        assert site not in patches and opcode == b'\xe9'
        assert read_elf(site, len(original) // 2).hex() == original
        patches[site] = target, bytes.fromhex(original)

    mode7.install_row180_post_depth_mode7(scene, scene_rva, iat, patch, read_pe)
    sites = {va - 0x10000 for va in patches}
    assert {0x25cee5d, 0x6221529, 0x6aad1b8, 0x6221415, 0x8b7f936,
            0x8b48b25, 0x64de81d, 0x50f73, 0x3e8d87, 0x628a9b2,
            0x939d46, 0x29c3dd0, 0x6453e05} <= sites
    assert {0x2f3fc79, 0x133e600, 0x21ec00, 0x1353aee,
            0x8b48c25, 0x25cee94, 0x64de882}.isdisjoint(sites)
    for (site, (_, original)), following in zip(sorted(patches.items()), sorted(patches)[1:]):
        assert site + len(original) <= following
    assert set(mode7.EXPORTS) == set(iats)
    # The latest stage overlaps the shared child factory, not these cuts. Its
    # live-saved return word belongs to a stock call in that earlier detour.
    assert read_pe(0x2f4fc79, 1) == b'\xe9'
    for at, op, destination in ((0x0fff4a0d, 0xe8, 0x8551e80), (0x0fff4a12, 0xe9, 0x2f4fc7e)):
        opcode, displacement = struct.unpack('<Bi', read_pe(at, 5))
        assert (opcode, at + 5 + displacement) == (op, destination)
    for site in (*patches, *(elf + 0x10000 for elf, _ in mode7._ANCHORS)):
        def bad(rva, count):
            good = read_pe(rva, count)
            return bytes((good[0] ^ 1,)) + good[1:] if rva == site else good
        try:
            mode7.install_row180_post_depth_mode7(bytearray(), scene_rva, iat,
                                                  lambda *_: (_ for _ in ()).throw(AssertionError()), bad)
        except ValueError:
            pass
        else:
            raise AssertionError(f'accepted corrupted site {site:#x}')
    print(f'{len(patches)} unique byte-checked cuts match original ELF and staged PE')
    execute(scene, patches, iats, scene_rva, read_elf)


def execute(scene, patches, iats, scene_rva, read_elf):
    k = C.WinDLL('kernel32', use_last_error=True)
    alloc, free = k.VirtualAlloc, k.VirtualFree
    alloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    alloc.restype = C.c_void_p
    free.argtypes = C.c_void_p, C.c_size_t, C.c_ulong
    base = alloc(None, 0x10160000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    entry, leave, stubs, cap, ram = (0x10120000, 0x10120800, 0x10130000,
                                    0x10140000, 0x10150000)
    owner, mapped = mode7._OWNER + 0x10000, mode7._MAPPED + 0x10000
    shell, title_data = base + ram + 0x2000, base + ram + 0x4000
    gs, gs_data = ram + 0x5000, ram + 0x6000
    native_address = base + ram + 0x2800
    site_targets: dict[int, int] = {site - 0x10000: target for site, (target, _) in patches.items()}
    bulk = struct.Struct('<16Q')

    def put(rva, body):
        for page in range(rva & -0x1000, (rva + len(body) + 0xfff) & -0x1000, 0x1000):
            if not alloc(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, bytes(body), len(body))

    def q(rva, value):
        put(rva, struct.pack('<Q', value))

    def read(rva, size=8):
        return int.from_bytes(C.string_at(base + rva, size), 'little')

    def cap_at(index):
        return cap + index * 0x100

    def captured(index):
        return bulk.unpack(C.string_at(base + cap_at(index), bulk.size))

    def stub(rva, index, result, *, prepare=False, publish=False, change_range=False):
        t = _Thunk(rva)
        t.rel('4c8d1d', cap_at(index))
        t.raw('49893b498973084989531049894b184d8943204d894b28')
        # Capture exact stock stack contents + original RAX before clobbering.
        t.raw('49894378488b042449894330')
        if prepare:
            for i in range(8):
                t.raw(f'488b42{i * 8:02x}498943{0x38 + 8 * i:02x}')
        else:
            for i in range(1, 4):
                t.raw(f'488b4424{8 * i:02x}498943{0x30 + 8 * i:02x}')
        if publish:
            # Only the Rust ABI stub publishes the native pointer and cursor.
            t.raw('48b8' + struct.pack('<Q', native_address).hex() + '488902')
            t.raw('4c894620')
        if change_range:
            t.raw('31c031d24531c0')
            t.rel('488905', mapped)
            t.rel('8905', ram + 0x4018)  # overwrite end too, after argument capture
        t.raw('b8' + struct.pack('<I', result).hex() + 'c3')
        put(rva, t.code)

    def bounce(rva, tag, *, factory=False):
        t = _Thunk(rva)
        t.rel('4c8d1d', cap_at(7))
        t.raw('49890349894b08498953104d8943184d896b20')
        t.raw('9c415a4d895328')
        t.raw('41c74330' + struct.pack('<I', tag).hex())
        if factory:
            # Re-execute only the original stack adjustment; the failure
            # diagnostic touches guest TLS, which the fixture does not spawn.
            t.raw('4883c4204883ec20')
        t.rel('e9', leave)
        put(rva, t.code)

    encodings = {
        'rax': '48b8', 'rcx': '48b9', 'rdx': '48ba', 'rbx': '48bb',
        'rsi': '48be', 'rdi': '48bf', 'r8': '49b8', 'r9': '49b9',
        'r10': '49ba', 'r12': '49bc', 'r13': '49bd', 'r14': '49be', 'r15': '49bf',
    }
    distinct = (0x0100000011, 0x0200000022, 0x0300000033, 0x0400000044,
                0x0500000055, 0x0600000066, 0x0700000077, 0x0800000088)
    unwind = '4881c4a8000000415f415e415d415c5f5e5b5dc3'

    def run_site(site, registers=None, *, close=False, tls=False, owner_ret=0x25cf03f,
                 row_ret=0x64d3d9d):
        put(cap, b'\0' * 0x900)
        t = _Thunk(entry)
        t.raw('5553565741544155415641574881eca8000000')
        if tls:
            # Install a synthetic static TLS vector just for the naked machine
            # code calls; restore it before returning to Windows/Python.
            t.raw('65488b0425580000004889442450')
            t.rel('488d05', gs)
            t.raw('654889042558000000')
        t.raw('488d6c2460488d44247048894500')
        for offset, ret in ((0x68, owner_ret), (0x78, row_ret)):
            t.rel('488d05', ret + 0x10000)
            t.raw(f'48894424{offset:02x}')
        for index, value in enumerate(distinct[5:]):
            t.raw('48b8' + struct.pack('<Q', value).hex() + f'48894424{8 * index:02x}')
        for reg, value in ({'rax': 0xaaaabbbbccccddff, 'rdi': shell,
                             **dict(zip(('rsi', 'rdx', 'rcx', 'r8', 'r9'), distinct[:5])),
                             **(registers or {})}).items():
            t.raw(encodings[reg] + struct.pack('<Q', value).hex())
        t.raw('4839c0')                  # ZF sentinel for flag-neutral replay
        t.rel('e9', site + 0x10000 - 11 if close else site_targets[site])
        put(entry, t.code)
        put(leave, bytes.fromhex(('488b442450654889042558000000' if tls else '') + unwind))
        C.CFUNCTYPE(C.c_uint64)(base + entry)()
        return captured(7)

    try:
        put(scene_rva, scene)
        for i, name in enumerate(mode7.EXPORTS):
            q(iats[name], base + stubs + 0x200 * i)
        code = {key: read(iats[name]) - base for key, name in mode7._SYMBOLS.items()}
        stock_factory, stock_map, stock_close = (i + 0x10000 for i in (0x2f3fb60, 0x133e600, 0x8740000))
        stub(stock_factory, 6, 213)
        stub(stock_map, 6, 0)
        stub(stock_close, 6, 215)
        q(owner, shell)
        put(ram + 0x2000, b'\0' * 0x40)
        put(ram + 0x4000, b'\0' * 0x40)
        # Minimal PE32+ header + TLS directory advertise nonzero TLS index.
        put(0x3c, struct.pack('<I', 0x100))
        put(0x1d0, struct.pack('<I', ram + 0x3800))
        q(ram + 0x3810, base + ram + 0x3820)
        q(ram + 0x3820, 2)
        q(gs + 16, base + gs_data)
        q(gs_data + 0x1250, 0)
        q(0x0a3e9c98 + 0x10000, 0)
        q(0x0e7c53bc + 0x10000, 0xa2b3c4d5)
        q(0x0e7c53c8 + 0x10000, base + ram + 0x3040)
        q(ram + 0x3040, 0x11223344)

        # Execute each actual caller AL-test and rejoin without executing
        # an accidental legacy child dereference on native success.
        fact = mode7._FACTORY[0]
        bounce(fact + 0x10005, 0x11, factory=True)
        for site, _, success in mode7._MAPS:
            ret = site + 5
            false = 0x622159c if site == 0x6221529 else success
            put(ret + 0x10000, read_elf(ret + 0x10000, success - ret))
            if success == false:
                # Use the saved ZF bit to distinguish success from false;
                # the false AL test is executed exactly as in the PE.
                bounce(success + 0x10000, 0x55)
            else:
                bounce(false + 0x10000, 0x22)
                bounce(success + 0x10000, 0x55)
        for site, original in mode7._CLOSES:
            clear = site + 0x10000 - 11
            rel = _Thunk(site + 0x10000)
            rel.rel('e9', site_targets[site])
            put(clear, read_elf(clear, 11) + rel.code)
            bounce(site + 0x10005, 0x66)
        for site, original in (*mode7._CACHE, *mode7._INGRESS,
                               *((a, b) for a, b, _, _ in mode7._CHILDREN)):
            bounce(site + 0x10000 + len(original) // 2, 0x77)
        # Run the real title destruction chain over synthetic cold children;
        # the called stock destructor and allocator are test doubles.
        put(0x64ee823, read_elf(0x64ee823, 0x64ee872 - 0x64ee823))
        t = _Thunk(0x64ee872)
        t.rel('e9', 0x64ee882)  # unrelated CPU tail does not affect owner clear
        put(t.base, t.code)
        put(0x64ee882, read_elf(0x64ee882, 11))
        bounce(0x64ee88d, 0x88)
        stub(0x8551dc0, 8, 0)
        stub(0x3b4ca0, 6, 219)
        # Run through the actual range arithmetic and stop before package
        # writes, proving preserved pointer + count, not just ABI marshalling.
        end_rva = 0x8b48b41 + 0x10000
        put(0x8b48b2c + 0x10000, read_elf(0x8b48b2c + 0x10000, 0x15))
        t = _Thunk(end_rva)
        t.rel('4c8d1d', cap_at(7))
        t.raw('4989334d894308')
        t.rel('e9', leave)
        put(end_rva, t.code)

        for status, al in ((1, 1), (3, 0), (0, 213)):
            stub(code['prepare'], 0, status, prepare=True)
            result = run_site(fact)
            abi = captured(0)
            assert abi[:2] == (base, shell)
            assert abi[3:5] == (base + 0x25df03f, base + 0x64e3d9d)
            assert abi[7:15] == distinct
            assert result[0] & 0xff == al
            assert result[6] == 0x11
        for owner_ret, row_ret in ((0x25cf040, 0x64d3d9d), (0x25cf03f, 0x64d3d9e)):
            stub(code['prepare'], 0, 0, prepare=True)
            assert run_site(fact, owner_ret=owner_ret, row_ret=row_ret)[0] == 213
            abi = captured(6)
            assert abi[:6] == (shell, *distinct[:5])
            assert abi[6:10] == (base + fact + 0x10005, *distinct[5:])
            assert abi[15] == 0xaaaabbbbccccddff
            assert bool(captured(0)[0]) == (row_ret == 0x64d3d9e)

        stub(code['owner'], 1, 1)
        for i, (site, _, _) in enumerate(mode7._MAPS):
            q(gs_data + 0x1250, i * 6)
            frame = (0xa2b3c4d5, 0x11223344)[i]
            regs = {'rsi': base + mapped, 'rbx': shell}
            for status in (1, 3):
                q(mapped, 0)
                q(mapped + 8, 0x5050)
                q(mapped + 0x18, 0x1234)
                q(mapped + 0x3c, 0)
                stub(code['map'], 2, status, publish=status == 1)
                result = run_site(site, regs, tls=True)
                assert captured(2)[:5] == (base, shell, base + mapped, base + site + 0x10005, frame)
                assert result[0] & 0xff == (status == 1)
                assert result[6] == (0x55 if status == 1 or i else 0x22)
                if status == 1:
                    assert read(mapped) == native_address and read(mapped + 0x3c, 1) == 2
                    assert read(mapped + 0x18, 4) == mode7._LANE_BYTES
                    assert read(mapped + 8, 4) == read(mapped + 12, 4) == mode7._LANE_BYTES
                    assert read(mapped + 0x30) == 0
                    assert read(ram + 0x2020) == frame
                else:
                    assert (read(mapped), read(mapped + 8), read(mapped + 0x18)) == (0, 0x5050, 0x1234)
            stub(code['owner'], 1, 0)
            stub(stock_map, 6, 0)
            assert run_site(site, regs)[0] & 0xff == 0
            assert captured(6)[6] == base + site + 0x10005
            q(ram + 0x2000, title_data)
            q(ram + 0x4008, 23 | (16 << 32))
            stub(stock_map, 6, 1)
            assert run_site(site, regs)[6] == 0x55
            assert read(mapped + 8, 4) == read(mapped + 12, 4) == 23 * 16
            q(ram + 0x2000, 0)
            stub(code['owner'], 1, 3)
            assert run_site(site, regs)[0] & 0xff == 0
            assert captured(2)[0] == captured(6)[0] == 0
            stub(code['owner'], 1, 1)

        q(mapped, native_address)
        q(ram + 0x4000 + 4 * 3 + 0xc, 17)
        range_regs = {'r9': title_data, 'r8': 3, 'r10': 13, 'rsi': 13}
        stub(code['range'], 3, 1, change_range=True)
        result = run_site(mode7._RANGE[0], range_regs)
        assert captured(3)[:5] == (base, shell, native_address, 13, 17)
        assert result[:2] == (native_address + 16 * 13, 4)
        for site, _ in mode7._CLOSES:
            q(mapped, native_address)
            stub(code['close'], 4, 1)
            result = run_site(site, {'rdi': title_data}, close=True)
            assert read(mapped) == 0 and captured(4)[:3] == (base, shell, base + site + 0x10005)
            assert captured(6)[0] == title_data and captured(6)[6] == base + site + 0x10005
            assert result[0] == 215
        for status in (0, 1):
            q(owner, shell)
            stub(code['retire'], 5, status)
            result = run_site(mode7._RETIRE[0], {'r14': shell})
            assert captured(5)[:2] == (base, shell)
            assert captured(8)[0] == captured(6)[0] == shell
            assert captured(8)[6] == base + 0x64ee865
            assert captured(6)[1] == 0x40 and captured(6)[6] == base + 0x64ee872
            assert result[0] == 219 and result[6] == 0x88 and read(owner) == 0
        q(owner, shell)

        # Stock replay at the cached-load guard preserves incoming flags.
        stub(code['owner'], 1, 0)
        q(0xbf032d0 + 0x10000, title_data)
        result = run_site(mode7._CACHE[0][0])
        assert result[1] == title_data and result[5] & 0x40
        q(ram + 0x2008, title_data)
        q(ram + 0x4028, native_address)
        for site, reg, index in ((0x50f73, 'r14', 'rdx'), (0x523ff, 'r13', 'rax'),
                                 (0x32fa5d, 'rax', 'rdx'), (0x3e8d87, 'r13', 'rdx'),
                                 (0x3e8ef6, 'r10', 'rax'), (0x2604691, 'r15', 'rdx'),
                                 (0x628a9b2, 'rbx', 'rdx')):
            result = run_site(site, {reg: shell, index: 1})
            assert captured(1)[:2] == (base, shell)
            assert result[0] == (native_address if site == 0x628a9b2 else title_data)
            assert result[6] == 0x77 and result[5] & 0x40
        q(ram + 0x2008, 0)

        # Trap only on an expected thunk UD2 (never swallow an AV or INT3).
        indices = sorted(site_targets, key=site_targets.__getitem__)
        ends = [site_targets[site] for site in indices[1:]] + [scene_rva + len(scene)]
        traps = {site: base + end - 2 for site, end in zip(indices, ends, strict=True)}
        caught = []
        handler_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

        @handler_ty
        def handler(pointers):
            record, context = pointers[:2]
            pc = C.c_uint64.from_address(context + 0xf8)
            if C.c_uint32.from_address(record).value != 0xc000001d or pc.value not in traps.values():
                return 0
            caught.append(pc.value)
            pc.value = base + leave
            return -1

        k.AddVectoredExceptionHandler.argtypes = C.c_ulong, handler_ty
        k.AddVectoredExceptionHandler.restype = C.c_void_p
        k.RemoveVectoredExceptionHandler.argtypes = (C.c_void_p,)
        handler_token = k.AddVectoredExceptionHandler(1, handler)
        assert handler_token
        try:
            stub(code['prepare'], 0, 2, prepare=True)
            stub(code['owner'], 1, 1)
            stub(code['range'], 3, 2)
            stub(code['close'], 4, 2)
            stub(code['retire'], 5, 2)
            run_site(fact)
            run_site(mode7._RANGE[0], range_regs)
            expected_traps = [fact, mode7._RANGE[0]]
            for site, _, _ in mode7._MAPS:
                run_site(site, {'rsi': base + mapped + 8})  # wrong output rejected before TLS
                expected_traps.append(site)
                q(0x0a3e9c98 + 0x10000, 1)                # nonzero alternate mapper callback
                run_site(site, {'rsi': base + mapped})
                assert captured(2)[0] == 0
                expected_traps.append(site)
                q(0x0a3e9c98 + 0x10000, 0)
            for site, _ in mode7._CLOSES:
                run_site(site, close=True)
                expected_traps.append(site)
            run_site(mode7._RETIRE[0], {'r14': shell})
            expected_traps.append(mode7._RETIRE[0])
            candidate_regs: dict[str, str] = {
                '4c89f6': 'r14', '4c89ee': 'r13', '4889c6': 'rax',
                '4c89d6': 'r10', '4c89fe': 'r15', '4889de': 'rbx',
            }
            for site, _, candidate, _ in mode7._CHILDREN:
                run_site(site, {candidate_regs[candidate]: shell})
                assert captured(1)[:2] == (base, shell)
                expected_traps.append(site)
            for site, _ in (*mode7._CACHE, *mode7._INGRESS):
                run_site(site)
                expected_traps.append(site)
            assert caught == [traps[site] for site in expected_traps]
        finally:
            assert k.RemoveVectoredExceptionHandler(handler_token)
        print('synthetic x64: exact constructor/closure return words, full-width SysV arguments, '
              'both map success/false continuations, range arithmetic and exact pre-load traps passed')
    finally:
        assert free(base, 0, 0x8000)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path)
    parser.add_argument('staged_pe', type=Path)
    args = parser.parse_args()
    with args.elf.open('rb') as a, args.staged_pe.open('rb') as b:
        with mmap.mmap(a.fileno(), 0, access=mmap.ACCESS_READ) as elf, mmap.mmap(b.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            run(*readers(elf, pe))
