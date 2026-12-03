"""keyedtarget preflight + executed AMD64 entry thunks.

1. Byte-check both entry windows against the original ELF and both PEs.
2. Execute the emitted thunks in a synthetic image (ctypes, VirtualAlloc) from
   synthetic callers with a machine-code stand-in for the Rust export:
   status 0 replays the original prologue (stock body runs, argument registers
   and stack arguments intact), status 1 returns the RAX the owner stored, a
   status-1 owner that calls the trampoline runs the stock body exactly once
   without re-entering the hook, status 2 stops at the focused UD2.
"""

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
import sys
from pathlib import Path

from installers.prim.attach_ps5_prim_keyedtarget import ENTRY_WINDOWS, BUFFER, TEXTURE, entry_thunk
from installers.sched.attach_ps5_row188_189 import _pe

ROOT = _SV_ROOT


def read_windows(path, elf):
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        maps = []
        if elf:
            phoff, = struct.unpack_from('<Q', data, 32)
            step, n = struct.unpack_from('<HH', data, 54)
            for i in range(n):
                typ, _, off, va, _, size, _, _ = struct.unpack_from('<II6Q', data, phoff + i * step)
                if typ == 1:
                    maps.append((va, size, off))
        else:
            pe, = struct.unpack_from('<I', data, 60)
            n, = struct.unpack_from('<H', data, pe + 6)
            opt, = struct.unpack_from('<H', data, pe + 20)
            for i in range(n):
                _, va, size, off = struct.unpack_from('<IIII', data, pe + 24 + opt + i * 40 + 8)
                maps.append((va, size, off))
        out = []
        for ea, original in ENTRY_WINDOWS:
            key = ea if elf else _pe(ea)
            size = len(bytes.fromhex(original))
            off = next(off + key - va for va, avail, off in maps if va <= key and key + size <= va + avail)
            out.append(bytes(data[off:off + size]))
        return out


def preflight(extra=()):
    stock = [bytes.fromhex(h) for _, h in ENTRY_WINDOWS]
    paths = [('_decomp/ps5-retail/eboot.elf', True), ('target/ps5-boot-current/retail.exe', False),
             ('target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe', False)]
    paths += [(p, False) for p in extra]
    for path, is_elf in paths:
        actual = read_windows(ROOT / path, is_elf)
        assert actual == stock, (path, [x.hex() for x in actual])
        print('preflight ok', path, [x.hex() for x in actual])


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    span = 0x0400_0000
    image = k32.VirtualAlloc(None, span, 0x2000, 0x04)
    assert image

    def emit(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image + rva, len(data), 0x1000, prot)
        c.memmove(image + rva, bytes(data), len(data))

    # Low RVAs stand in for the title: entries live at their real PE RVAs.
    code, iat, mock, cells, callers = 0x10000, 0x12000, 0x13000, 0x14000, 0x15000
    for elf, _ in ENTRY_WINDOWS:
        # Stock body after the 8-byte prologue: record RDI/RSI/RDX/RCX/R8/R9 and
        # [rbp+0x10] (first stack arg), bump a call counter, return RDI+0x1000.
        body = bytes.fromhex(
            '48b8' + struct.pack('<Q', image + cells + 0x100).hex() +  # mov rax, rec
            '488938' '48897008' '48895010' '48894818' '4c894020' '4c894828'
            '4c8b5510' '4c895030'  # mov r10,[rbp+0x10]; mov [rax+0x30], r10
            '48ff4038'  # inc qword [rax+0x38]
            '488d870010000041' '5e415f5dc3')  # lea rax,[rdi+0x1000]; pop r14; pop r15; pop rbp; ret
        page = _pe(elf) & ~0xfff
        emit(page, bytes(0x1000))
        emit(_pe(elf), bytes.fromhex(ENTRY_WINDOWS[0][1]) + body)
    thunks = {}
    offset = code
    for elf, _ in ENTRY_WINDOWS:
        t = entry_thunk(offset, elf, iat)
        assert t.endswith(b'\x0f\x0b')
        emit(offset, t)
        thunks[elf] = offset
        jmp = b'\xe9' + struct.pack('<i', offset - _pe(elf) - 5) + b'\x90' * 3
        c.memmove(image + _pe(elf), jmp, len(jmp))
        offset += (len(t) + 0xff) & ~0xff
    emit(iat, struct.pack('<Q', image + mock), 0x04)
    emit(cells, bytes(0x200), 0x04)
    status = image + cells
    # Mock owner (SysV in, SysV out): records its own arguments, then by status:
    # 0/2/3 return as is; 1 store 0x5150 to spill RAX; 4 call the trampoline
    # (RCX) with the spill's guest RDI..R9 + one stack arg and store its result.
    head = bytes.fromhex(
        '48b8' + struct.pack('<Q', image + cells + 0x40).hex() +
        '488938' '48897008' '48895010' '48894818' '4c894020'
        '4c8b92d0000000' '4c895028'  # record the guest return word while it is live
        '48b8' + struct.pack('<Q', status).hex() + '8b00')  # eax = status
    native = bytes.fromhex('48c7424050510000' 'b801000000' 'c3')  # spill RAX = 0x5150
    via_stock = bytes.fromhex(
        '53' '4889d3' '4989ca' '4883ec08' 'ffb3d8000000'  # push rbx; rbx=spill; r10=tramp; align; push arg0
        '488b7b20' '488b7328' '488b5330' '488b4b38' '4c8b4318' '4c8b4b10'
        '41ffd2' '4883c410' '48894340' '5b' 'b801000000' 'c3')
    mock_code = (head + bytes.fromhex('83f801') + b'\x75' + bytes([len(native)]) + native
                 + bytes.fromhex('83f804') + b'\x75' + bytes([len(via_stock)]) + via_stock + b'\xc3')
    emit(mock, mock_code)
    # The thunk runs the owner from a thunk-aligned stack; the stand-in above
    # assumes RSP % 16 == 8 on entry (normal call).

    hits = []

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def handle(info):
        exception, context = info[0], info[1]
        code_ = c.c_uint32.from_address(exception).value
        rip = c.c_uint64.from_address(context + 0xF8)
        if code_ != 0xc000001d:
            return 0
        hits.append(rip.value)
        rip.value = image + callers + 0x800  # -> "ret 0xdead" landing
        return -1

    # Synthetic SysV caller: Win64 entry from ctypes, then SysV call of the hooked
    # entry with six register args and one stack arg; returns RAX.
    def caller_for(elf, slot):
        target = image + _pe(elf)
        body = bytes.fromhex(
            '53565741544155415641575548' '83ec08'  # save Win64 nonvolatiles, align
            '6a00' '68' + struct.pack('<I', 0x77665544).hex() +  # stack arg (2 qwords pushed)
            'bf' + struct.pack('<I', 0x0021_0020).hex() +  # edi = key
            'be11000000' 'ba22000000' 'b933000000'
            '41b844000000' '41b955000000'
            '48b8' + struct.pack('<Q', target).hex() + 'ffd0' +
            '4883c418' '5d415f415e415d415c5f5e5b' 'c3')
        emit(callers + slot * 0x100, body)
        return c.WINFUNCTYPE(c.c_uint64)(image + callers + slot * 0x100)

    # UD2 sits after _RESTORE: RSP points at the caller's return word again.
    emit(callers + 0x800, bytes.fromhex('b8addeed0b' 'c3'))
    cookie = k32.AddVectoredExceptionHandler(1, handle)
    assert cookie
    rec = image + cells + 0x100
    owner = image + cells + 0x40
    try:
        for slot, (elf, _) in enumerate(ENTRY_WINDOWS):
            call = caller_for(elf, slot)
            c.c_uint32.from_address(status).value = 0
            c.memset(rec, 0, 0x40)
            assert call() == 0x0021_0020 + 0x1000
            got = [c.c_uint64.from_address(rec + 8 * i).value for i in range(8)]
            assert got[:7] == [0x210020, 0x11, 0x22, 0x33, 0x44, 0x55, 0x77665544], [hex(x) for x in got]
            assert got[7] == 1
            o = [c.c_uint64.from_address(owner + 8 * i).value for i in range(6)]
            assert o[0] == image and o[1] == elf, [hex(x) for x in o]
            tramp = c.string_at(o[3], 9)
            assert tramp == bytes.fromhex(ENTRY_WINDOWS[0][1]) + b'\xe9' and image + thunks[elf] < o[3], tramp.hex()
            ret_word = o[5]
            assert image + callers <= ret_word < image + callers + 0x100 * 2, hex(ret_word)
            print(f'{elf:08x}: status 0 replays stock with exact args, owner got image/entry/spill/trampoline/rbp')
            c.c_uint32.from_address(status).value = 1
            c.memset(rec, 0, 0x40)
            assert call() == 0x5150 and c.c_uint64.from_address(rec + 0x38).value == 0
            print(f'{elf:08x}: status 1 returns owner RAX, stock body not run')
            c.c_uint32.from_address(status).value = 4
            assert call() == 0x0021_0020 + 0x1000
            assert c.c_uint64.from_address(rec + 0x38).value == 1
            got = [c.c_uint64.from_address(rec + 8 * i).value for i in range(7)]
            assert got == [0x210020, 0x11, 0x22, 0x33, 0x44, 0x55, 0x77665544], [hex(x) for x in got]
            print(f'{elf:08x}: owner-called trampoline runs stock once with exact args, no re-entry')
        # status 2 -> UD2 inside the thunk (fault reported once, before any stock).
        c.c_uint32.from_address(status).value = 2
        c.memset(rec, 0, 0x40)
        before = len(hits)
        assert caller_for(TEXTURE, 3)() == 0x0beddead
        assert len(hits) == before + 1 and c.c_uint64.from_address(rec + 0x38).value == 0
        print('status 2: focused UD2 before stock')
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)


if __name__ == '__main__':
    preflight(sys.argv[1:])
    fixture()
