"""Check p12's installed producer edges and execute the real probe detour on x64.

Usage (Windows x64): py -3.12 test_ps5_display_output.py ELF STOCK_PE ATTACHED_PE
"""

import ctypes as ct
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from tests.prim.test_ps5_prim_agcdirect import observations


def rel32(code, offset, target):
    struct.pack_into('<i', code, offset, target - (offset + 4))


def target(ea, code, offset):
    return ea + offset + 4 + struct.unpack_from('<i', code, offset)[0]


def preflight(elf, stock, attached):
    calls = [(0x417C050, 'e83bb8de04'), (0x417C090, 'e80bb8de04'),
             (0x417C785, 'e836b1de04'), (0x854399C, 'e8ff42fdff'),
             (0x851C6DD, 'e8ce170000'), (0x851DF74, 'e867390000'),
             (0x851E031, 'e8aa380000')]
    for path, is_elf in [(elf, True), (stock, False)]:
        assert observations(path, is_elf, [(ea, 5) for ea, _ in calls]) == [
            bytes.fromhex(raw) for _, raw in calls], path
    probe, close, device, bridge = observations(attached, False, [
        (0x417C020, 0xF4), (0x417C77F, 11), (0x854399C, 11), (0x417C103, 17)])
    assert close == b'\x90' * 11
    assert device[0] == 0xE8 and target(0x854399C, device, 1) == 0x417C103
    assert device[5:] == bytes.fromhex('84c07502cd41')
    assert bridge[:3] == bytes.fromhex('488d3d')
    assert target(0x417C103, bridge, 3) == 0xE7BB970
    assert bridge[7:13] == bytes.fromhex('488b75d8ff25')
    assert target(0x417C103, bridge, 13) - target(0x417C020, probe, 0x27) == 16
    return probe, observations(attached, False, [(0x417C791, 27)])[0]


def probe_fixture(probe, epilogue):
    k32 = ct.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [ct.c_void_p, ct.c_size_t, ct.c_ulong, ct.c_ulong]
    k32.VirtualAlloc.restype = ct.c_void_p
    k32.VirtualFree.argtypes = [ct.c_void_p, ct.c_size_t, ct.c_ulong]
    k32.FlushInstructionCache.argtypes = [ct.c_void_p, ct.c_void_p, ct.c_size_t]
    base = k32.VirtualAlloc(None, 0x2000, 0x3000, 0x40)
    if not base:
        raise ct.WinError(ct.get_last_error())
    try:
        # Preserve Windows nonvolatiles, route RCX to the original SysV RDI.
        prefix = bytes.fromhex('57564883ec084889cfe8000000004883c4085e5fc3')
        memory = bytearray(0x2000)
        memory[:len(prefix)] = prefix
        rel32(memory, 10, 0x100)
        memory[0x100:0x100 + len(probe)] = probe
        assert target(0x417C020, probe, 0x30) == 0x417C791
        rel32(memory, 0x100 + 0x17, 0x1B00)  # relocated stack guard cell
        rel32(memory, 0x100 + 0x27, 0x1B08)  # relocated IAT
        # Keep the actual conditional displacement and production epilogue.
        no_probe = 0x100 + (0x417C791 - 0x417C020)
        memory[no_probe:no_probe + len(epilogue)] = epilogue
        # Witness the registers at the stock CPU continuation, then return via its epilogue.
        rejoin = 0x100 + len(probe)
        tail = bytes.fromhex('488b8550ffffff4489704044895044e900000000')
        memory[rejoin:rejoin + len(tail)] = tail
        rel32(memory, rejoin + len(tail) - 4, no_probe)
        struct.pack_into('<QQQ', memory, 0x1B00, base + 0x1B10, base + 0x1B20, 0x777777)
        # The mocked SysV callee also asserts its incoming stack alignment.
        mock = bytes.fromhex('4889e083e00f83f80874020f0b48b8')
        memory[0x1B20:0x1B20 + len(mock)] = mock
        imm = 0x1B20 + len(mock)
        memory[imm + 8] = 0xC3
        fn = ct.WINFUNCTYPE(None, ct.c_void_p)(base)
        for width, height in [(2560, 1440), (0, 0)]:
            struct.pack_into('<Q', memory, imm, height << 32 | width)
            ct.memmove(base, bytes(memory), len(memory))
            assert k32.FlushInstructionCache(ct.c_void_p(-1), base, len(memory))
            owner = ct.create_string_buffer(b'\xA5' * 0x520)
            fn(ct.addressof(owner))
            if width:
                assert struct.unpack_from('<II', owner.raw, 0x40) == (width, height)
                assert struct.unpack_from('<I', owner.raw, 0x154) == (1,)
                assert owner.raw[0x158:0x298] == b'\0' * 0x140
                assert owner.raw[0x298] == 0xA5
            else:
                assert owner.raw[:0x520] == b'\xA5' * 0x520
    finally:
        assert k32.VirtualFree(base, 0, 0x8000)


if __name__ == '__main__':
    probe_fixture(*preflight(*map(Path, sys.argv[1:])))
    print('p12 display producer edges and x64 success/failure continuations passed')
