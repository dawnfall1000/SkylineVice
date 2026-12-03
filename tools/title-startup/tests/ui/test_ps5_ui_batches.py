"""Package 11 offline byte proof, optionally on a freshly attached scratch PE."""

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
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from installers.ui.attach_ps5_ui_batches import ANCHORS, CALLS, SHIFT, verify_ui_batch_windows
from tests.ui.test_ps5_prim_menugaps import ELF, HERE, PES, ROOT, elf_reader, pe_reader


def verify(name, reader):
    verify_ui_batch_windows(lambda rva, n: reader(rva - SHIFT, n))
    print(f'{name}: {len(CALLS) + len(ANCHORS)} unchanged windows')


def negative_check():
    read = elf_reader()
    bad = CALLS[2][0]

    def modified(rva, length):
        data = read(rva - SHIFT, length)
        return b'\xe9' + data[1:] if rva == bad + SHIFT else data

    try:
        verify_ui_batch_windows(modified)
    except ValueError as err:
        assert f'{bad:08X}' in str(err)
    else:
        raise AssertionError('overlapping JMP unexpectedly accepted')


def x64_stock_fixture():
    """Replay original instructions with synthetic object memory, not retail."""
    read = elf_reader()
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualProtect.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.POINTER(C.c_ulong))
    k32.FlushInstructionCache.argtypes = (C.c_void_p, C.c_void_p, C.c_size_t)
    k32.VirtualAlloc.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong)
    code = bytearray(0x2000)
    def put(off, bytes_):
        code[off:off+len(bytes_)] = bytes_
    def val(blob, offset, fmt, value):
        struct.pack_into(fmt, blob, offset, value)
    def get(blob, offset, fmt='<Q'):
        return struct.unpack_from(fmt, blob, offset)[0]

    # Win64 (RCX=batch, RDX=entry) -> registers at each exact publish splice.
    # Preserve RSI (Win64 nonvolatile); the stock splice mutates it.
    hit = bytes.fromhex('564889ce4889d1488d5610')
    put(0, hit + read(0x5169c3, 0x5169e7-0x5169c3) + bytes.fromhex('5ec3'))
    miss = bytes.fromhex('56574989c8498d4010')  # R8=batch; RAX=batch+10; RDX=entry
    put(0x100, miss + read(0x2fe2711, 0x2fe2738-0x2fe2711) + bytes.fromhex('5f5ec3'))

    va = 0x1a2127b
    dispatch = 0x200
    def at(address):
        return dispatch + address - va
    # The code below also reads R15 and rollover writes RBX. Save them before
    # entering the original continuation. No external calls use a home area.
    put(dispatch - 8, bytes.fromhex('53415741564989ce'))
    put(at(va), read(va, 0x1a21290-va))
    put(at(0x1a213e1), read(0x1a213e1, 0x1a2143e-0x1a213e1))
    put(at(0x1a21e4c), read(0x1a21e4c, 13))
    put(at(0x1a213e1)+2, struct.pack('<i', 0x1f00-at(0x1a213e7)))
    put(at(0x1a21439)+1, struct.pack('<i', 0x1800-at(0x1a2143e)))
    put(at(0x1a21e4f)+1, struct.pack('<i', 0x1810-at(0x1a21e54)))
    done = bytes.fromhex('415e415f5bc3')
    put(at(0x1a21290), bytes.fromhex('b801000000') + done)
    put(at(0x1a2143e), done)  # rollover shim returns 2, then common return
    put(0x1800, bytes.fromhex('b802000000c3'))
    # Poll shim makes phase 2 available, so the real predicate must retry.
    put(0x1810, bytes.fromhex('c70700000002c3'))
    put(0x1f00, struct.pack('<I', 20))
    # Original CPU cache tail after the refcount branches: update cache+18,
    # unlink from previous accounting class and insert into class 2.
    tail_shim = bytes.fromhex('5541564154564889ce4989d6498da830010000')
    put(0x1900, tail_shim + read(0x1a2131e, 0x1a21394-0x1a2131e)
        + bytes.fromhex('5e415c415e5dc3'))
    base = k32.VirtualAlloc(None, len(code), 0x3000, 0x04)
    if not base:
        raise C.WinError(C.get_last_error())
    C.memmove(base, bytes(code), len(code))
    old = C.c_ulong()
    if not k32.VirtualProtect(base, len(code), 0x20, C.byref(old)):
        raise C.WinError(C.get_last_error())
    if not k32.FlushInstructionCache(C.c_void_p(-1), base, len(code)):
        raise C.WinError(C.get_last_error())
    for site in [0, 0x100]:
        batch, cache = C.create_string_buffer(0x60), C.create_string_buffer(0x90)
        b, c = C.addressof(batch), C.addressof(cache)
        for field in [0x20, 0x28]:
            val(cache, field, '<Q', c + 0x20)
        C.CFUNCTYPE(None, C.c_void_p, C.c_void_p)(base+site)(b, c)
        assert (get(batch, 0x10), get(batch, 0x18), get(batch, 0x20)) == (c+0x20, c+0x20, c)
        assert [get(cache, field) for field in [0x20, 0x28]] == [b+0x10, b+0x10]
    classify = C.CFUNCTYPE(C.c_uint32, C.c_void_p)(base+dispatch-8)
    ctx, cmd = C.create_string_buffer(0x12144), C.c_uint32()
    val(ctx, 0x12118, '<Q', C.addressof(cmd))
    val(ctx, 0x12138, '<I', 64)
    for flags, tail, head, result, after in [
        (0x0400ff00, 0, 50, 1, 0x0400ff00),  # bypass watermarks
        (0x02000a00, 60, 28, 1, 0x02000a00),  # wrap, exact half is admitted
        (0x02000a00, 60, 29, 2, 0x02000a00),  # wrap exceeds half
        (0x02000b00, 0, 0, 2, 0x02000b00),  # high byte exceeds threshold
        (0x00000b00, 0, 0, 2, 0x02000000),  # poll then rollover
    ]:
        cmd.value = flags
        val(ctx, 0x1213c, '<I', tail)
        val(ctx, 0x12140, '<I', head)
        assert classify(C.addressof(ctx)) == result
        assert cmd.value == after
    cache, source, owner, frame = [C.create_string_buffer(0x200) for _ in range(4)]
    c, s, o, f = map(C.addressof, (cache, source, owner, frame))
    old_sentinel, new_sentinel = o+0x18, o+0x30
    for offset, value in [(8, old_sentinel), (0x10, old_sentinel), (0x38, o), (0x48, 1), (0x50, 24)]:
        val(cache, offset, '<Q', value)
    for offset, value in [(0x20, c), (0x28, c), (0x30, 96), (0x38, new_sentinel), (0x40, new_sentinel), (0x48, 8)]:
        val(owner, offset, '<Q', value)
    val(source, 0x60, '<Q', 0x1234)
    C.CFUNCTYPE(None, C.c_void_p, C.c_void_p, C.c_void_p)(base+0x1900)(c, s, f)
    assert [get(cache, field) for field in [8, 0x10, 0x18, 0x48]] == [new_sentinel, new_sentinel, 0x1234, 2]
    assert [get(owner, field) for field in [0x20,0x28,0x30,0x38,0x40,0x48]] == [old_sentinel,old_sentinel,72,c,c,32]
    if not k32.VirtualFree(base, 0, 0x8000):
        raise C.WinError(C.get_last_error())
    print('x64 stock replay: cache hit + miss link publication; five watermark cases; class-2 cache promotion')


def sf_gpu_fixture(attach):
    """Compose the real SF thunks/provider/reader with stock CPU splices."""
    import tests.ui.test_ps5_sf_publish as sf
    sf.OUT = ROOT / 'target/wk-ui-batches2/sf'
    sf.OUT.mkdir(parents=True, exist_ok=True)
    stock = elf_reader()
    ranges = [(0x5169c3, 0x5169e7), (0x1a2131e, 0x1a21394)]
    install = ''
    for start, end in ranges:
        raw = stock(start, end-start)
        install += f'    commit(PE({start}), {len(raw)+1})\n'
        install += f'    put(PE({start}), bytes.fromhex({raw.hex()!r}))\n'
    install += '''    # Preserve the stand-in return receipt on a stop. When native, run the
    # stock header test and class-2 promotion; shim the refcount/vcall section.
    put(PE(0x5169E7), b'\\xc3')
    put(PE(0x1A21394), bytes.fromhex('b811110000c3'))
    tail = bytes.fromhex('3d111100007401c3418b07a90000000c7501cc488bb520ffffff4c8bb5d0feffffe9')
    put(PE(0x1A21282), tail + I32.pack(PE(0x1A2131E)-PE(0x1A21282)-len(tail)-4))
'''
    sf.INSTALL_FIXTURE = sf.INSTALL_FIXTURE.replace("    put(PE(0x01A21282), b'\\xc3')\n", install)
    assert '0x1A21394' in sf.INSTALL_FIXTURE
    sf.STOCK_OBJECTS = sf.STOCK_OBJECTS.replace('(BATCH+0x20, CACHE), ', '') + '''
    owner, source = D(0x7DA00), D(0x7DC00)
    for off in [0x20, 0x28]:
        writeptr(CACHE+off, CACHE+0x20)
    assert call(PE(0x5169C3), {'rsi': BATCH, 'rdx': BATCH+0x10, 'rcx': CACHE}) == 0x1111
    assert (dq(BATCH+0x10), dq(BATCH+0x18), dq(BATCH+0x20)) == (CACHE+0x20, CACHE+0x20, CACHE)
    assert dq(CACHE+0x20) == dq(CACHE+0x28) == BATCH+0x10
    for p, q in [(FRAME-0x130, source), (source+0x60, 0x1234), (CACHE+8, owner+0x18),
                 (CACHE+0x10, owner+0x18), (CACHE+0x38, owner), (CACHE+0x48, 1),
                 (CACHE+0x50, 24), (owner+0x20, CACHE), (owner+0x28, CACHE), (owner+0x30, 96),
                 (owner+0x38, owner+0x30), (owner+0x40, owner+0x30), (owner+0x48, 8),
                 (CPU_RECIPE+0x80, 0x04000000)]:
        writeptr(p, q)
'''
    sf.DRAW_FIXTURE = sf.DRAW_FIXTURE.replace('            return call(PE(entry),', '            result = call(PE(entry),') + '''
            if entry == 0x01A21276 and result == 0x1111 and not traps:
                assert dq(CACHE+0x18) == 0x1234
                assert dq(CACHE+0x48) == 2
                assert dq(owner+0x30) == 72 and dq(owner+0x48) == 32
            return result
'''
    sf.preflight()
    if attach:
        sf.attach()
    sf.run(sf.build_dll())
    print('SF pixel regression also exercised original cache hit and class-2 promotion')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--integrate', action='store_true')
    parser.add_argument('--gpu', action='store_true', help='also run SF publication/device fixture')
    args = parser.parse_args()
    verify(ELF.name, elf_reader())
    for name, pe in PES.items():
        verify(name, pe_reader(pe))
    negative_check()
    x64_stock_fixture()
    if args.integrate:
        scratch = Path.home() / 'AppData/Local/hermes/cache/scratch'
        with tempfile.TemporaryDirectory(prefix='ui-batches-', dir=scratch) as root:
            output = Path(root) / 'retail.exe'
            subprocess.run([sys.executable, HERE / "installers/abi/attach_ps5_arena.py",
                            PES['ps5-boot-current'], output], check=True, cwd=ROOT)
            verify('fresh scratch attach', pe_reader(output))
    if args.gpu:
        sf_gpu_fixture(args.integrate)
