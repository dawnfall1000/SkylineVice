"""Offline C26 cut preflight and execution of emitted x64 against synthetic state."""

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

import ctypes as c
import mmap
import struct

from tests.sched.test_ps5_row180_c26 import PE, REPO, elf_reader, pe_reader
from installers.sched.attach_ps5_row180_c26_readers3 import EXPORTS, install_row180_c26_readers3

SCENE = 0x10000000
IAT = SCENE + 0x8000
SINK = SCENE + 0x9000
DISPATCH = SCENE + 0xA000
LUT = 0x0D6FF3F8
SLOT = 0x0BF1B02C
BIND = 0x06491FAC
ACCESS = (0x02D74551, 0x064768ED)


def preflight():
    results = []
    for path, factory in (
        (REPO / '_decomp/ps5-retail/eboot.elf', elf_reader),
        (REPO / 'target/ps5-boot-current/retail.exe', pe_reader),
        (REPO / 'target/ps5-boot-native-menu-graph-g345/retail.exe', pe_reader),
    ):
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
            read = factory(data)
            code, patches = bytearray(), []
            args = (code, SCENE, {EXPORTS[0]: IAT}.__getitem__, lambda *p: patches.append(p))
            assert install_row180_c26_readers3(*args, read) == 0 and not patches and not code
            assert install_row180_c26_readers3(*args, read, enable=True) == 3
            results.append((code, patches))
            for site in (*ACCESS, BIND, 0x929C60, 0x02D745BF, 0x06476957):
                def corrupt(rva, n, site=site):
                    seq = bytearray(read(rva, n))
                    off = site + PE - rva
                    if 0 <= off < len(seq):
                        seq[off] ^= 0xff
                    return seq
                before = bytes(code), tuple(patches)
                try:
                    install_row180_c26_readers3(*args, corrupt, enable=True)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f'accepted corrupted {site:x}')
                assert before == (bytes(code), tuple(patches))
            print(f'{path.parent.name}: three windows and anchors verified')
    assert results[0] == results[1] == results[2]
    return results[0]


def execute(code, patches):
    k = c.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32, c.c_uint32]
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32]
    image = k.VirtualAlloc(None, SCENE + 0x10000, 0x2000, 4)
    assert image
    def put(rva, data):
        page = rva & -4096
        assert k.VirtualAlloc(image + page, rva - page + len(data), 0x1000, 0x40)
        c.memmove(image + rva, bytes(data), len(data))
    def jmp(at, target):
        return b'\xe9' + struct.pack('<i', target - at - 5)
    q = lambda n: struct.pack('<Q', n)
    def ret(n):
        return b'\x48\xb8' + q(n) + b'\xc3'
    try:
        put(SCENE, code)
        for rva, original, entry, op in patches:
            assert op == b'\xe9'
            put(rva, jmp(rva, entry).ljust(len(bytes.fromhex(original)), b'\x90'))
        put(IAT, q(image + DISPATCH))
        put(SLOT + PE, struct.pack('<H', 0x4711))
        stock = (c.c_uint64 * 2)(0, 0x12345678)
        put(LUT + PE, q(c.addressof(stock)))
        put(0x0BEFBC70 + PE, q(c.addressof(stock)))
        # Give each callee a distinct receipt and check the exact return PC.
        for target, marker in ((0x92A310, 0x11), (0x929C60, 0x22)):
            put(target + PE, bytes.fromhex('4889f84831f0483304244883f0') + bytes([marker, 0xc3]))
        def bridge(site, result):
            # SysV ABI: RDI=image base, ESI=ELF site. Any mismatch returns 1.
            checks = (b'\x49\xbb' + q(image) + bytes.fromhex('4c39df7508')
                      + b'\x81\xfe' + struct.pack('<I', site) + b'\x74\x06')
            put(DISPATCH, checks + bytes.fromhex('b801000000c3') + ret(result))
        invoke = c.CFUNCTYPE(c.c_uint64)(image + SINK)
        put(SINK, bytes.fromhex('57564883ec08') + jmp(SINK + 6, BIND + PE))
        # Restore Win64 nonvolatiles on the original guest return path.
        put(BIND + PE + 23, bytes.fromhex('4883c4085e5fc3'))
        for result, operand, marker in ((0, stock[1], 0x11), (0x123456ABC, 0x123456ABC, 0x22)):
            bridge(BIND, result)
            assert invoke() == (0x4711 ^ operand ^ (image + BIND + PE + 23) ^ marker)
        # Only the emitted bind refusal is recoverable in this fixture.
        trap_ip = image + patches[1][2] - 2
        assert c.string_at(trap_ip, 2) == b'\x0f\x0b'
        witnessed = []
        handler_type = c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))

        @handler_type
        def on_exception(p):
            record, context = p[0], p[1]
            if (c.c_uint32.from_address(record).value != 0xc000001d
                    or c.c_uint64.from_address(record + 16).value != trap_ip):
                return 0
            witnessed.append(trap_ip)
            c.c_uint64.from_address(context + 0xf8).value = image + BIND + PE + 23
            return -1

        k.AddVectoredExceptionHandler.argtypes = [c.c_ulong, handler_type]
        k.AddVectoredExceptionHandler.restype = c.c_void_p
        k.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
        handle = k.AddVectoredExceptionHandler(1, on_exception)
        assert handle
        try:
            bridge(BIND, 1)
            invoke()
            assert witnessed == [trap_ip]
        finally:
            assert k.RemoveVectoredExceptionHandler(handle)
        # Give each access route distinct stock and native continuations. The
        # LUT stock route's first post-cut instruction reads the bound from RIP.
        entries = ((ACCESS[0], 0x02D74558, 0x02D745C4), (ACCESS[1], 0x064768F4, 0x0647695C))
        for site, stock_pc, native_pc in entries:
            put(stock_pc + PE, bytes.fromhex('5fc3'))
            put(native_pc + PE, bytes.fromhex('4c89e85f415dc3') if site == ACCESS[1] else bytes.fromhex('4889f85fc3'))
            if site == ACCESS[0]:
                # Native branch must preserve the stock context read from [rax-28h].
                ctx = (c.c_uint64 * 6)(0x31415926)
                prefix = b'\x57\x48\xb8' + q(c.addressof(ctx) + 40)
                expected = 0x31415926
                stock_expected = c.addressof(ctx) + 40
            else:
                # The stock first instruction does not change RAX. The native
                # arm must preserve EAX into R13D before reaching the loop.
                prefix = bytes.fromhex('415557b8efbeadde')
                put(stock_pc + PE, bytes.fromhex('5f415dc3'))
                expected = stock_expected = 0xdeadbeef
            put(SINK, prefix + jmp(SINK + len(prefix), site + PE))
            bridge(site, 0)
            assert invoke() == stock_expected
            bridge(site, 2)
            assert invoke() == expected
        print('x64: exact stock/semantic bind ABI and both access continuations')
    finally:
        assert k.VirtualFree(image, 0, 0x8000)


if __name__ == '__main__':
    execute(*preflight())
