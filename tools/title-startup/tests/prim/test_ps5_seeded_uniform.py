"""Offline byte checks and Win64 fixture for the actual emitted SysV cuts."""

import argparse
import ctypes as C
from pathlib import Path
import struct
import sys

import pefile

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.prim import attach_ps5_seeded_uniform as mod

PE = mod._pe
U64 = struct.Struct('<Q')
REL = struct.Struct('<i')


def pe_bytes(path):
    return pefile.PE(str(path), fast_load=True).get_data


def check_installer(read):
    scene, patches = bytearray(), []
    apply = lambda *patch: patches.append(patch)
    symbol = lambda name: 0x8100000 if name == mod.EXPORTS[0] else None
    assert mod.install_seeded_uniform(scene, 0x8000000, symbol, apply, read) == 0
    assert not scene and not patches
    specs = mod.WINDOWS + mod.ANCHORS
    for va, raw in specs:
        for byte in range(len(bytes.fromhex(raw))):
            def corrupt(rva, size):
                b = bytearray(read(rva, size))
                if rva == PE(va):
                    b[byte] ^= 1
                return bytes(b)
            try:
                mod.install_seeded_uniform(scene, 0x8000000, symbol, apply, corrupt, enable=True)
            except ValueError as exc:
                assert f'{va:#010x}' in str(exc)
            else:
                raise AssertionError((va, byte))
            assert not patches and not scene
    assert mod.install_seeded_uniform(scene, 0x8000000, symbol, apply, read, enable=True) == 3
    assert tuple(p[0] for p in patches) == tuple(PE(va) for va, _ in mod.WINDOWS)
    return scene, patches


def run(read):
    code, patches = check_installer(read)
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    base = k.VirtualAlloc(None, 0x0B000000, 0x2000, 0x40)
    assert base

    def put(rva, data):
        data = bytes.fromhex(data) if isinstance(data, str) else bytes(data)
        for page in range(rva & ~0xFFF, ((rva + len(data) - 1) & ~0xFFF) + 1, 0x1000):
            assert k.VirtualAlloc(base + page, 0x1000, 0x1000, 0x40) == base + page
        C.memmove(base + rva, data, len(data))

    scene, iat, bridge, entry, landing = 0x8000000, 0x8100000, 0x8200000, 0x8300000, 0x8400000
    put(scene, code)
    for rva, raw, target, opcode in patches:
        put(rva, (opcode + REL.pack(target - rva - 5)).ljust(len(bytes.fromhex(raw)), b'\x90'))
    put(iat, U64.pack(base + bridge))
    put(PE(mod.PRODUCE) + 7, '4c89f0c3')  # return replayed r14
    put(PE(mod.REJOIN), '4489e0c3')        # return stock success carrier
    put(PE(0x02C1F63A), '4531e44489e0c3') # w2-12: stock clears r12d on failure
    put(PE(mod.RETIRE) + 7, 'c3')          # return relocated vtable
    put(PE(mod.GUARD) + 7, '4889f0c3')    # return replayed rsi = record+18
    put(landing, 'b8adde0000c3')

    witness = (C.c_uint64 * 11)()
    trap_pcs = []
    veh_t = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))

    @veh_t
    def veh(info):
        record, context = info[0], info[1]
        if C.c_uint32.from_address(record).value != 0xC000001D:
            return 0
        rip = C.c_uint64.from_address(context + 0xF8)
        if not base + scene <= rip.value < base + scene + len(code):
            return 0
        assert C.string_at(rip.value, 2) == b'\x0f\x0b'
        trap_pcs.append(rip.value - base)
        rip.value = base + landing
        return -1

    cookie = k.AddVectoredExceptionHandler(1, veh)
    assert cookie
    try:
        def execute(site, status, op):
            # SysV ABI witness: image, record, op, frozen args and guest frame.
            q = b'\x48\xb8' + U64.pack(C.addressof(witness))
            q += bytes.fromhex('4889384889700848895010488948184c894020')
            for i, off in enumerate((0x20, 0x28, 0x30, 0x38, 0x18, 0x10)):
                q += bytes.fromhex(f'4c8b59{off:02x}4c8958{(i+5)*8:02x}')
            q += b'\xb8' + struct.pack('<I', status) + b'\xc3'
            put(bridge, q)
            # Preserve Windows nonvolatiles; make a synthetic guest RBP area.
            p = bytes.fromhex('5556574154415641574883ec284889e5c645106d')
            pairs = [('48bf', 0x114422), ('48be', 0x331122), ('48ba', 0x553322),
                     ('48b9', 0x775522), ('49b8', 0x997722), ('49b9', 0xbb9922)]
            for key, value in pairs:
                p += bytes.fromhex(key) + U64.pack(value)
            p += b'\xe8' + REL.pack(PE(site) - (entry + len(p) + 5))
            p += bytes.fromhex('4883c428415f415e415c5f5e5dc3')
            put(entry, p)
            value = C.WINFUNCTYPE(C.c_uint64)(base + entry)()
            assert witness[0] == base
            assert witness[1] == (pairs[2 if op == 2 else 0][1])
            assert witness[2] == op and witness[3] < witness[4]
            assert list(witness[5:]) == [value for _, value in pairs]
            return value

        assert execute(mod.PRODUCE, 0, 0) == 0x114422
        assert execute(mod.PRODUCE, 1, 0) == 1
        assert execute(mod.PRODUCE, 3, 0) == 0  # w2-12: no false success on exhaustion
        assert execute(mod.RETIRE, 0, 1) == base + PE(0x0A3DB2B0)
        assert execute(mod.GUARD, 0, 2) == 0x55333A
        assert execute(mod.PRODUCE, 2, 0) == 0xDEAD
        assert execute(mod.GUARD, 2, 2) == 0xDEAD
        assert execute(mod.RETIRE, 2, 1) == 0xDEAD
        assert len(set(trap_pcs)) == 3
    finally:
        assert k.RemoveVectoredExceptionHandler(cookie)
        assert k.VirtualFree(base, 0, 0x8000)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('stock_pe', type=Path)
    parser.add_argument('base_arena_pe', type=Path)
    args = parser.parse_args()
    check_installer(pe_bytes(args.stock_pe))
    run(pe_bytes(args.base_arena_pe))
    print('seeded uniform: stock/base PE byte checks, ABI and original continuations, 3 exact traps passed')
