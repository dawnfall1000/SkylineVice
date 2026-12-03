"""Run exact detours with the real Rust owner in a synthetic Windows image."""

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

import installers.sched.attach_ps5_row180_named_scopes as named
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.sched.test_ps5_row180_nested_subsurface import readers

PE = named._pe
ROOT = _SV_ROOT


def run(elf, stage, dll):
    scene, iat, entry, shells, trace = (0x10100000, 0x10110000, 0x10120000,
                                         0x10130000, 0x10140000)
    code, imports, patches = bytearray(), {}, {}

    def read(rva, size):
        data = elf(rva, size)
        assert stage(rva, size) == data, f"stage differs at PE {rva:#x}"
        return data

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = target, bytes.fromhex(original)

    named.install_row180_named_scopes(code, scene,
        lambda name: imports.setdefault(name, iat + 8 * len(imports)), patch, read)
    assert len(patches) == 24
    assert [stage(PE(addr), 1) for addr in (0x02533686, 0x025336A1)] == [b'\xe9'] * 2
    for addr in patches:
        def damaged(rva, size):
            good = read(rva, size)
            return bytes((good[0] ^ 1,)) + good[1:] if rva == addr else good
        try:
            named.install_row180_named_scopes(bytearray(), scene, imports.__getitem__,
                                              lambda *_: (_ for _ in ()).throw(AssertionError()), damaged)
        except ValueError:
            pass
        else:
            raise AssertionError(f'accepted damaged window {addr:#x}')

    dll = C.WinDLL(str(dll))
    mask = C.c_uint32.in_dll(dll, named._SYMBOLS['mask'].decode())
    kernel = C.WinDLL('kernel32', use_last_error=True)
    va = kernel.VirtualAlloc
    va.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    va.restype = C.c_void_p
    vf = kernel.VirtualFree
    vf.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong)
    vf.restype = C.c_int
    base = va(None, 0x10160000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, body):
        body = bytes.fromhex(body) if isinstance(body, str) else bytes(body)
        for page in range(rva & -0x1000, (rva + len(body) + 0xfff) & -0x1000, 0x1000):
            if not va(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, body, len(body))

    def copy(va, end):
        put(PE(va), read(PE(va), end - va))

    def memory(rva, fmt='<Q'):
        return struct.unpack(fmt, C.string_at(base + rva, struct.calcsize(fmt)))

    def value(rva, n, fmt='<Q'):
        put(rva, struct.pack(fmt, n))

    def run_at(rva, args=''):
        t = _Thunk(entry)
        # Save Win64 nonvolatiles used by the synthetic SysV guest. At an
        # instruction (rather than a function entry) push a synthetic RET.
        t.raw('5657535541544155415641574883ec28' + args)
        t.rel('e8', rva)
        t.raw('4883c428415f415e415d415c5d5b5f5ec3')
        put(entry, t.code)
        return C.CFUNCTYPE(C.c_uint64)(base + entry)()

    trap_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    add_handler, remove_handler = kernel.AddVectoredExceptionHandler, kernel.RemoveVectoredExceptionHandler
    add_handler.argtypes, add_handler.restype = (C.c_ulong, trap_ty), C.c_void_p
    remove_handler.argtypes = (C.c_void_p,)
    ends = sorted(addr for addr, _ in patches.values())[1:] + [scene + len(code)]
    known_traps = dict(zip(sorted(addr for addr, _ in patches.values()), ends, strict=True))
    expected = None
    caught = []

    @trap_ty
    def handler(p):
        record, context = p[:2]
        pc = C.c_uint64.from_address(context + 0xf8)
        if C.c_uint32.from_address(record).value != 0xc000001d or pc.value != expected:
            return 0
        caught.append(pc.value)
        pc.value = base + entry + 0x400  # only synthetic callers with a guest RET
        return -1

    def trap_at(elf_site, rva=None, args=''):
        nonlocal expected
        expected = base + known_traps[patches[PE(elf_site)][0]] - 2
        before = len(caught)
        assert run_at(PE(elf_site) if rva is None else rva, args) == 0xdead
        assert len(caught) == before + 1 and caught[-1] == expected
        expected = None

    token = add_handler(1, handler)
    assert token
    try:
        put(entry + 0x400, 'b8adde0000c3')
        put(scene, code)
        for name, addr in imports.items():
            address = C.addressof(mask) if name == named._SYMBOLS['mask'] else \
                      C.cast(getattr(dll, name.decode()), C.c_void_p).value
            value(addr, address)
        project = C.CFUNCTYPE(C.c_uint32, C.c_uint64, C.c_uint64)(base + entry + 0x500)
        t = _Thunk(entry + 0x500)
        t.raw('56574883ec284889cf4889d6')
        t.rel('ff15', imports[named._SYMBOLS['project']])
        t.raw('4883c4285f5ec3')
        put(entry + 0x500, t.code)

        for start, end in ((0x02F38D00, 0x02F38D60), (0x0647CEB7, 0x0647CEED),
                        (0x02F38E24, 0x02F38E61), (0x02F38EC5, 0x02F38EDE),
                        (0x064DEDDA, 0x064DEFB5), (0x030F299B, 0x030F29BD),
                        (0x0628A6C2, 0x0628A6D1), (0x0628A8F0, 0x0628A903),
                        (0x01989163, 0x01989192),
                        (0x000B4511, 0x000B4546), (0x044A42ED, 0x044A4307),
                        (0x04F5135D, 0x04F5137B)):
            copy(start, end)
        for addr, (target, raw) in patches.items():
            put(addr, b'\xe9' + struct.pack('<i', target - addr - 5) + b'\x90' * (len(raw) - 5))
        put(PE(0x0647CEED), 'b8edce4706c3')
        put(PE(0x064DEFB5), 'b8b5ef4d06c3')
        put(PE(0x030F6000), 'b800600f03c3')
        put(PE(0x0628A903), 'b803a92806c3')
        put(PE(0x01989192), 'b892919801c3')
        put(PE(0x000B4546), 'b846450b00c3')
        put(PE(0x044A4320), 'b820434a04c3')
        put(PE(0x04F513FC), 'b8fc13f504c3')
        value(PE(0x0E3BEF00), 0)
        value(PE(0x0E3BF110), 0x7766554433221100)
        put(PE(0x0E63D8A8), b'\0' * 16)
        cells = [PE(row[1]) for row in named._CTORS]
        put(cells[0], b'\0' * 0x30)
        put(shells, b'\0' * 0x400)
        put(trace, b'\0' * 0x100)
        for i in range(7):
            value(shells + 0x80 * i + 0x50, 0xcafef00d)

        # Stub only the allocator call: reproduce original constructor frame
        # and four captures, then run original shell initialization and suffix.
        t = _Thunk(PE(0x02F38DC0))
        t.raw('554889e54157415641554154535089cb4189d74189f44989fe')
        t.rel('488d05', cells[0])
        t.raw('4889fa4829c248c1e204')  # (cell - cell0)*16 -> distinct shell
        t.rel('488d05', shells)
        t.raw('4801d0')
        t.rel('e9', PE(0x02F38E24))
        put(PE(0x02F38DC0), t.code)
        # On an unrelated caller, check the exact replay of the freelist-head
        # load and leave without invoking a stock GPU-address allocation.
        t = _Thunk(PE(0x02F38E61))
        t.raw('4889d0')
        t.rel('e9', PE(0x02F38ECF))
        put(PE(0x02F38E61), t.code)
        # A live stock namespace (backing present) keeps every unrelated caller on
        # the exact stock path: the freelist-head load is replayed, nothing claims.
        value(PE(0x0E3BEF00), base + trace + 0x200)
        for call in (0x02533686, 0x025336A1):
            put(PE(call), elf(PE(call), 5))
            put(PE(call + 5), 'c3')
            args = '48bf' + struct.pack('<Q', base + cells[0]).hex()
            assert run_at(PE(call), args) == 0x7766554433221100
        assert mask.value == 0 and not any(memory(cell)[0] for cell in cells)
        value(PE(0x0E3BEF00), 0)

        value(PE(0x0BF00080), 0xaaaa, '<H')
        run_at(PE(0x02F38D00))
        assert memory(PE(0x0BF00080), '<H') == (0,) and mask.value == 7
        assert run_at(PE(0x0647CEB7)) == 0x0647CEED and mask.value == 31
        live = [memory(cell)[0] for cell in cells]
        assert len(set(live)) == 5
        for i, (_, _, name, kind, policy, _) in enumerate(named._CTORS):
            shell_rva = live[i] - base
            assert memory(shell_rva + 8, '<I') == (name,)
            assert memory(shell_rva + 0x48, '<BB') == (kind, policy)
            assert memory(shell_rva + 0x50) == (0,)
            assert project(base, live[i]) == 0x100 | i
        assert project(base, base + shells + 0x380) == 0
        assert memory(PE(0x0E3BF110)) == (0x7766554433221100,)

        # Execute real absence predicates and stock sentinel exits, not a
        # forced success shim. Then demand the first nonempty operation.
        mask_global, hair_enable = PE(0x0E676600), PE(0x0BF032F6)
        value(PE(0x0E676594), 0, '<I')
        value(mask_global, 0xa5)
        value(mask_global + 8, 0x5a)
        assert run_at(PE(0x0628A6C2)) == 0x0628A903
        assert memory(mask_global, '<QQ') == (0, 0)
        value(hair_enable, 1, '<B')
        assert run_at(PE(0x030F299B)) == 0x030F6000
        value(mask_global, 4)
        value(hair_enable, 0, '<B')
        assert run_at(PE(0x030F299B)) == 0x030F6000
        value(hair_enable, 1, '<B')
        trap_at(0x030F29B6, PE(0x030F299B))
        for addr, *_ in [*named._CONSUMERS, *named._NONEMPTY, named._RESET]:
            trap_at(addr)
        ctx = base + shells + 0x380
        assert run_at(PE(0x000B4511), '48bf' + struct.pack('<Q', ctx).hex()) == 0x000B4546
        value(shells + 0x380 + 0x28, live[0])
        value(PE(0x0E3BF190), base + trace + 0x80)
        trap_at(0x000B4528, PE(0x000B4511), '48bf' + struct.pack('<Q', ctx).hex())
        assert memory(trace + 0x80) == (0,)
        # A stock chain still appends its original byte index. This synthetic
        # backing is only in the fixture; production never allocates one.
        stock = base + shells + 0x300
        stock_bank = base + trace + 0x200
        value(shells + 0x380 + 0x28, stock)
        value(shells + 0x300 + 0x50, stock_bank + 3 * 32)
        put(trace + 0x200, b'\0' * 128)
        value(PE(0x0E3BEF00), stock_bank)
        assert run_at(PE(0x000B4511), '48bf' + struct.pack('<Q', ctx).hex()) == 0x000B4546
        assert memory(trace + 0x80, '<B') == (3,)
        assert memory(PE(0x0E3BF190)) == (base + trace + 0x81,)
        value(PE(0x0E3BEF00), 0)
        phase = PE(0x0E3BF1D0)
        put(phase, b'\0' * 256)
        # EAX=1 selects phase 1; YMM0 is the stock all-ones sentinel.
        assert run_at(PE(0x01989163), 'b801000000c5fd76c0') == 0x01989192
        assert memory(PE(0x0E3BF190)) == (base + phase + 128,)
        assert C.string_at(base + phase, 256) == b'\0' * 128 + b'\xff' * 128
        bptr = struct.pack('<Q', base + phase + 128).hex()
        for start, cut, end, args in (
            (0x044A42ED, 0x044A42FE, 0x044A4320, '48ba' + bptr + '31ff31f6'),
            (0x04F5135D, 0x04F51372, 0x04F513FC, '48b9' + bptr + '31f631d2'),
        ):
            assert run_at(PE(start), args) == end
            value(phase + 128, 0, '<B')
            trap_at(cut, PE(start), args)
            value(phase + 128, 0xff, '<B')

        # Reject a linked shell before calling the guest destructor. Run the
        # full stock retire block once quiescent and capture real call PCs.
        value(live[0] - base + 0x28, live[1])
        trap_at(0x064DEDDA)
        assert mask.value == 31 and memory(cells[0]) == (live[0],)
        value(live[0] - base + 0x28, 0)
        t = _Thunk(PE(0x03E11690))
        t.rel('4c8d15', trace)
        t.raw('498b0249ff0248c1e0044c01d048897808488b0c2448894810c3')
        put(PE(0x03E11690), t.code)
        assert run_at(PE(0x064DEDDA)) == 0x064DEFB5
        assert memory(trace) == (5,)
        for i, (_, _, ordinal, guest_dtor_call) in enumerate(named._RETIRE):
            assert memory(trace + 8 + 16 * i, '<QQ') == (live[ordinal], base + PE(guest_dtor_call + 5))
        assert mask.value == 0 and not any(memory(cell)[0] for cell in cells)
        assert not any(project(base, shell) for shell in live)
        assert memory(PE(0x0E3BF110)) == (0x7766554433221100,)
        # Compute-graph ancestry: run the real 02F38D60 wrapper and the real
        # constructor from owners whose frames/returns mirror 038701F0,
        # 02997010 and 02F365B0. A different caller must replay stock.
        def jc(op, at, target):
            return bytes((op,)) + struct.pack('<i', target - (at + 5))

        counter = trace + 0xe0
        t = _Thunk(PE(0x02F38DC0))
        t.raw('554889e54157415641554154535089cb4189d74189f44989fe')
        t.rel('488d05', counter)
        t.raw('488b1048810080000000')
        t.rel('488d05', shells + 0x800)
        t.raw('4801d0')
        t.rel('e9', PE(0x02F38E24))
        put(PE(0x02F38DC0), t.code)
        put(counter, b'\0' * 8)
        put(shells + 0x800, b'\0' * 0x400)
        put(PE(0x02F38D60), read(PE(0x02F38D60), 0x55))
        obj1, obj2 = shells + 0x600, shells + 0x640
        put(shells + 0x600, b'\0' * 0x80)
        for stub, obj, head, ret_site, tail in (
            (entry + 0x600, obj1, 0x038715F5, 0x064D3DAC, 0x03871607),
            (entry + 0x680, obj2, 0x029972E6, 0x064D7EFB, 0x029972F8),
        ):
            code_ = bytes.fromhex('554889e55348bb') + struct.pack('<Q', base + obj)
            put(stub, code_ + jc(0xe9, stub + len(code_), PE(head)))
            put(PE(head), read(PE(head), 0x12))
            put(PE(tail), '5b5dc3')
            put(PE(ret_site), jc(0xe8, PE(ret_site), stub))
            put(PE(ret_site) + 5, 'b8efbe0000c3')

        def graph_state(obj):
            return memory(obj + 0x10)[0], memory(obj + 0x18)[0]

        # Negative first: the same wrapper call from another return address.
        neg = entry + 0x780
        put(neg, jc(0xe8, neg, entry + 0x600) + b'\xc3')
        value(PE(0x0E3BF110), 0x7766554433221100)
        value(PE(0x0E3BEF00), base + trace + 0x200)  # live stock namespace: stock replay
        run_at(neg)
        value(PE(0x0E3BEF00), 0)
        assert graph_state(obj1) == (0, 0) and mask.value == 0

        for stub, obj, site, hashes in (
            (entry + 0x600, obj1, 0x064D3DAC, (0x59994470, 0x1EF94FC0)),
            (entry + 0x680, obj2, 0x064D7EFB, (0x5019564C, 0x60257299)),
        ):
            assert run_at(PE(site)) == 0xbeef
            first, second = (c - base for c in graph_state(obj))
            for shell, name, kind_policy in zip((first, second), hashes, ((1, 2), (2, 1))):
                assert memory(shell + 8, '<I') == (name,)
                assert memory(shell + 0x48, '<BB') == kind_policy
                assert memory(shell + 0x50) == (0,)
                assert project(base, base + shell) & 0x100
            assert mask.value == 0
        assert memory(PE(0x0E3BEF00)) == (0,) and memory(PE(0x0E3BF110)) == (0x7766554433221100,)

        # 02F365B0 global pair: first shell via a real CALL, second via the real tail JMP.
        put(PE(0x02F3690C), read(PE(0x02F3690C), 0x1b))
        put(PE(0x02F36927), b'\x48\x8d\x3d' + struct.pack('<i', PE(0x0BEFBC68) - PE(0x02F36927) - 7)
            + b'\xbe\xc3\x20\x7e\xf8\xba\x02\x00\x00\x00\xb9\x01\x00\x00\x00\x5d'
            + jc(0xe9, PE(0x02F36927) + 23, PE(0x02F38DC0)))
        stub = entry + 0x700
        put(stub, '554889e5' + jc(0xe9, stub + 4, PE(0x02F3690C)).hex())
        put(PE(0x0BEFBC60), b'\0' * 16)
        put(PE(0x064D7EE7), jc(0xe8, PE(0x064D7EE7), stub))
        put(PE(0x064D7EEC), 'b8efbe0000c3')
        assert run_at(PE(0x064D7EE7)) == 0xbeef
        first, second = memory(PE(0x0BEFBC60), '<QQ')
        assert memory(first - base + 8, '<I') == (0x56A22F7A,) and memory(second - base + 8, '<I') == (0xF87E20C3,)
        assert project(base, first) & 0x100 and project(base, second) & 0x100 and mask.value == 0
        # Generic admission: any other caller of the constructor in the native
        # regime (stock backing null) and with an observed key pair is claimed.
        big = 0x10150000
        put(big, b'\0' * 0x80 * 160)
        counter2 = trace + 0xf0
        put(counter2, b'\0' * 8)
        t = _Thunk(PE(0x02F38DC0))
        t.raw('554889e54157415641554154535089cb4189d74189f44989fe')
        t.rel('488d05', counter2)
        t.raw('488b1048810080000000')
        t.rel('488d05', big)
        t.raw('4801d0')
        t.rel('e9', PE(0x02F38E24))
        put(PE(0x02F38DC0), t.code)
        gcells = trace + 0x400
        put(gcells, b'\0' * 0x400)

        def ctor(cell_index, name, kind, policy):
            args = ('48bf' + struct.pack('<Q', base + gcells + 8 * cell_index).hex()
                    + 'be' + struct.pack('<I', name).hex() + 'ba' + struct.pack('<I', kind).hex()
                    + 'b9' + struct.pack('<I', policy).hex())
            return run_at(PE(0x02F38DC0), args)

        # Unobserved key pair: stock replay (no claim, cell untouched).
        assert ctor(0, 0x11111111, 1, 1) == 0x7766554433221100
        assert memory(gcells)[0] == 0 and not project(base, base + big)
        # A stock namespace appearing later also replays stock.
        value(PE(0x0E3BEF00), base + trace + 0x200)
        assert ctor(0, 0x22222222, 1, 2) == 0x7766554433221100 and memory(gcells)[0] == 0
        value(PE(0x0E3BEF00), 0)
        keys = ((0x2688A559, 1, 2), (0x0372E00C, 2, 1), (0xB5534D20, 2, 2))
        generic = []
        for i, (name, kind, policy) in enumerate(keys):
            ctor(i, name, kind, policy)
            shell = memory(gcells + 8 * i)[0]
            assert shell and shell - base >= big
            generic.append(shell)
            assert memory(shell - base + 8, '<I') == (name,)
            assert memory(shell - base + 0x48, '<BB') == (kind, policy)
            assert memory(shell - base + 0x50) == (0,)
            assert project(base, shell) & 0x100
        assert len({project(base, shell) for shell in generic}) == 3 and mask.value == 0
        assert memory(PE(0x0E3BEF00)) == (0,)

        # Retire through the shared stock destructor entry: restore the real
        # body (the earlier hair test recorded calls in its place), stub only
        # the guest free, and keep the checked patch.
        copy(0x03E11690, 0x03E116BF)
        target, raw = patches[PE(0x03E11690)]
        put(PE(0x03E11690), b'\xe9' + struct.pack('<i', target - PE(0x03E11690) - 5) + b'\x90' * (len(raw) - 5))
        put(PE(0x03A4CA0), 'c3')

        def dtor(shell):
            return run_at(PE(0x03E11690), '48bf' + struct.pack('<Q', shell).hex())

        dtor(base + shells + 0x7f0)  # unregistered shell: stock only
        assert all(project(base, shell) for shell in generic)
        # A shell that grew a completion address is never silently unlinked.
        value(generic[0] - base + 0x50, 0xcafef00d)
        trap_at(0x03E11690, PE(0x03E11690), '48bf' + struct.pack('<Q', generic[0]).hex())
        value(generic[0] - base + 0x50, 0)
        for shell in generic:
            dtor(shell)
            assert project(base, shell) == 0
        # Compute-graph shells retire through the same entry.
        for pair in ((obj1, ), (obj2, )):
            for field in (0x10, 0x18):
                shell = memory(pair[0] + field)[0]
                assert project(base, shell) & 0x100
                dtor(shell)
                assert project(base, shell) == 0
        # The two global graph shells are the only registrations left.
        for cell in (PE(0x0BEFBC60), PE(0x0BEFBC68)):
            shell = memory(cell)[0]
            assert project(base, shell) & 0x100
            dtor(shell)
            assert project(base, shell) == 0

        # Registry exhaustion takes the stock INT 41 (index >= 0x80) rather than
        # fabricating a claim: 128 live scopes, then the next constructor traps.
        claimed = 0
        int41 = []
        expected41 = base + PE(0x02F38EEC)

        @trap_ty
        def int41_handler(p):
            record, context = p[:2]
            pc = C.c_uint64.from_address(context + 0xf8)
            if C.c_uint32.from_address(record).value in (0xc0000005, 0xc000001d) and pc.value == expected41:
                int41.append(pc.value)
                pc.value = base + PE(0x02F38ECF)  # stock epilogue; never publishes
                return -1
            return 0
        token41 = add_handler(1, int41_handler)
        try:
            for i in range(128):
                put(gcells + 8 * (i % 16), b'\0' * 8)
                ctor(i % 16, 0x30000000 + i, 2, 1)
                assert memory(gcells + 8 * (i % 16))[0]
                claimed += 1
            assert claimed == 128 and not int41
            put(gcells, b'\0' * 8)
            ctor(0, 0x30000080, 2, 1)
            assert int41 == [expected41] and memory(gcells)[0] == 0
        finally:
            remove_handler(token41)
        # Exact stock fallback happened before any extra claim; free one and retry.
        victim = base + big + 0x80 * 10
        assert project(base, victim) & 0x100
        dtor(victim)
        assert project(base, victim) == 0
        put(gcells, b'\0' * 8)
        ctor(0, 0x30000081, 2, 1)
        assert project(base, memory(gcells)[0]) & 0x100
        print('generic arm: any other caller claimed in the native regime (3 observed key pairs), '
              'stock replay for a live backing or unobserved key, INT 41 on a full registry, '
              'retire through the shared destructor entry (generic and compute-graph shells)')
        print('graph ancestry: 038701F0, 02997010 and 02F365B0 pairs claimed natively; foreign caller replayed stock')
        print('23 cuts checked against ELF/stage; real five registrations, stock LOD routing, '
              'empty predicates, named guards, CPU index projection and quiescent title frees passed')
    finally:
        remove_handler(token)
        vf(base, 0, 0x8000)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('dll', type=Path, help='standalone Rust fixture DLL, built with rustc --crate-type cdylib')
    parser.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--stage', type=Path,
                        default=ROOT / 'target/ps5-boot-native-menu-regular-ui-post-depth/retail.exe')
    args = parser.parse_args()
    with args.elf.open('rb') as f, args.stage.open('rb') as g, \
         mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as e, \
         mmap.mmap(g.fileno(), 0, access=mmap.ACCESS_READ) as p:
        run(*readers(e, p), args.dll.resolve())
