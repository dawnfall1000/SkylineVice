"""GPU-free x64 test of the r159 context-byte guards in RenderRetailRegularCallback 0113C130.

    py -3.12 tools/title-startup/tests/abi/test_ps5_regular_pixel_arm.py

Checks the ELF / baseline-PE windows against independent literals, the scan of
the whole function for `[reg+0x12124]` stores, and executes each guard
natively: a null context (RAX = 0) skips only the store, a live one performs
it; RAX and every other register are unchanged either way.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import ctypes as C
import re
import struct

import installers.abi.attach_ps5_regular_pixel_arm as arm
from tests.ui.test_ps5_prim_menugaps import PES, elf_reader, pe_reader

# Independent ELF literals (disassembly of 0113C130, r159): (TLS read, between, cut, resume)
GUARDS = (
    (0x0113D54F, "488b80d8ffffff", 0x0113D55F, 0x0113D566),
    (0x0113D2CF, "4c89bd60ffffff488b80d8ffffff", 0x0113D2E6, 0x0113D2ED),
)
STORE = bytes.fromhex("c6802421010001")
# r160 literals: (TLS read, cut, resume, callee) and the stock bytes of each window.
BOOK = (
    (0x0113CD53, 0x0113CD7C, 0x0113CD8B, 0x0023F890),
    (0x0113DA07, 0x0113DA30, 0x0113DA3F, 0x0023F890),
)
BOOK_BETWEEN = "488b8d60ffffff41b88300000031f6488bb8d8ffffff8b41188b491c48c1e120"
BOOK_CUT = {0x0113CD7C: "c68724210100014809c1e8052b10ff", 0x0113DA30: "c68724210100014809c1e8511e10ff"}
TLS_READ = bytes.fromhex("64488b042500000000")
FUNCTION = (0x0113C130, 0x0113DC80)
# Every [reg+0x12124] store in the function and its disposition.
SCAN = {
    0x0113CC00: "covered: 0113CB41 thunk resumes at 0113CCD9",
    0x0113CC9E: "covered: 0113CB41 thunk resumes at 0113CCD9",
    0x0113CCCD: "covered: 0113CB41 thunk resumes at 0113CCD9",
    0x0113CD7C: "guarded with its call 0023F890 (r160)",
    0x0113CF59: "covered: 0113CF1E / 0113CF44 thunks resume at 0113D10C",
    0x0113D2E6: "guarded (r159)",
    0x0113D55F: "guarded (r159)",
    0x0113DA30: "guarded with its call 0023F890 (r160)",
}


def windows():
    assert tuple((r, b, c, s) for r, b, c, s in arm.GUARDS) == GUARDS, arm.GUARDS
    elf = elf_reader()
    for read_va, between, cut, resume in GUARDS:
        assert elf(read_va, 9) == TLS_READ, hex(read_va)
        assert elf(read_va + 9, len(between) // 2).hex() == between, hex(read_va)
        assert elf(cut, 7) == STORE and resume == cut + 7, hex(cut)
        arm.guard_windows(lambda rva, n: elf(rva - 0x10000, n), read_va, between, cut, resume)
    for name, path in PES.items():
        read = pe_reader(path)
        for read_va, between, cut, resume in GUARDS:
            arm.guard_windows(lambda rva, n: read(rva - 0x10000, n), read_va, between, cut, resume)
    assert tuple(arm.BOOKKEEPING_GUARDS) == BOOK, arm.BOOKKEEPING_GUARDS
    for read_va, cut, resume, callee in BOOK:
        assert elf(read_va, 9) == TLS_READ, hex(read_va)
        assert elf(read_va + 9, len(BOOK_BETWEEN) // 2).hex() == BOOK_BETWEEN, hex(read_va)
        assert elf(cut, 15).hex() == BOOK_CUT[cut] == arm.bookkeeping_raw(cut, callee), hex(cut)
        assert resume == cut + 15 and elf(callee, 4) == bytes.fromhex("554889e5")
        arm.bookkeeping_windows(lambda rva, n: elf(rva - 0x10000, n), read_va, cut, resume, callee)
        for name, path in PES.items():
            read = pe_reader(path)
            arm.bookkeeping_windows(lambda rva, n: read(rva - 0x10000, n), read_va, cut, resume, callee)
        def bad(rva, n, cut=cut):
            data = bytearray(elf(rva - 0x10000, n))
            if rva - 0x10000 <= cut + 11 < rva - 0x10000 + n:
                data[cut + 11 - (rva - 0x10000)] ^= 0x01     # call rel32 to another callee
            return bytes(data)
        try:
            arm.bookkeeping_windows(bad, read_va, cut, resume, callee)
        except ValueError:
            pass
        else:
            raise AssertionError(f"foreign callee at {cut:#x} accepted")
    # Scan of the whole function on the ELF bytes.
    lo, hi = FUNCTION
    body = elf(lo, hi - lo)
    assert body[-1] == 0xCC and elf(hi, 4) == bytes.fromhex("554889e5")
    found = set()
    for m in re.finditer(rb"\x24\x21\x01\x00", body):
        i = m.start()
        if body[i - 2] == 0xC6:                      # mov byte [reg+0x12124], imm8
            found.add(lo + i - 2)
        elif body[i - 3:i - 1] == b"\x41\x88":      # mov byte [r15+0x12124], al
            found.add(lo + i - 3)
        else:
            raise AssertionError(f"unclassified +0x12124 reference at {lo + i:#x}")
    assert found == set(SCAN), sorted(hex(a) for a in found)
    # Damaged windows are refused.
    for read_va, between, cut, resume in GUARDS:
        def bad(rva, n, cut=cut):
            data = bytearray(elf(rva - 0x10000, n))
            if rva - 0x10000 <= cut < rva - 0x10000 + n:
                data[cut - (rva - 0x10000)] ^= 0xFF
            return bytes(data)
        try:
            arm.guard_windows(bad, read_va, between, cut, resume)
        except ValueError:
            continue
        raise AssertionError(f"damaged store {cut:#x} accepted")
    print(f"windows: {len(GUARDS)} guards (ELF + {len(PES)} PEs), {len(SCAN)} 0x12124 stores scanned in 0113C130")


def execute():
    k = C.windll.kernel32
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    base = k.VirtualAlloc(None, 0x40000, 0x3000, 0x40)
    assert base
    harness, thunk, land, ctx, out = base, base + 0x1000, base + 0x2000, base + 0x10000, base + 0x3000

    def put(at, data):
        C.memmove(at, bytes(data), len(data))

    # harness(rcx = context): save r15/rdi sentinels, rax = context, jmp thunk.
    h = bytearray(bytes.fromhex("4157"))                                  # push r15
    h += b"\x49\xbf" + struct.pack("<Q", 0x1515_1515_1515_1515)            # movabs r15
    h += bytes.fromhex("4889c8")                                           # mov rax, rcx
    h += b"\xe9" + struct.pack("<i", thunk - (harness + len(h) + 5))
    put(harness, h)
    # landing: [out] = rax, [out+8] = r15; pop r15; ret
    l = bytearray(b"\x49\xbb" + struct.pack("<Q", out))
    l += bytes.fromhex("4989034d897b08") + bytes.fromhex("415fc3")   # mov [r11],rax; mov [r11+8],r15
    put(land, l)
    run = C.CFUNCTYPE(None, C.c_uint64)(harness)
    for _, _, cut, resume in GUARDS:
        t = arm.build_guard(thunk, cut, resume)
        assert {target for _, target in t.fixups} == {arm._pe(resume)}, t.fixups
        t.fixups = [(o, land) for o, _ in t.fixups]
        put(thunk, t.finish())
        for value in (0, ctx):
            if value:
                C.c_uint8.from_address(ctx + 0x12124).value = 0
            C.c_uint64.from_address(out).value = 0xDEAD
            run(value)
            assert C.c_uint64.from_address(out).value == value, (hex(cut), value)
            assert C.c_uint64.from_address(out + 8).value == 0x1515_1515_1515_1515
            if value:
                assert C.c_uint8.from_address(ctx + 0x12124).value == 1, hex(cut)
        print(f"guard {cut:08X}: null context skips the store -> {resume:08X}; live context stores 1 at +0x12124")

    # r160: harness2(rcx = context): rdi = context, rax/rcx = range halves, jmp thunk.
    spy, cells, land2 = base + 0x4000, base + 0x4100, base + 0x5000
    h = bytearray(bytes.fromhex("4157"))                                  # push r15 (alignment as above)
    h += bytes.fromhex("4889cf")                                           # mov rdi, rcx
    h += b"\x48\xb8" + struct.pack("<Q", 0x0000_0000_1234_5678)            # movabs rax (low half)
    h += b"\x48\xb9" + struct.pack("<Q", 0x0000_00AB_0000_0000)            # movabs rcx (high half << 32)
    h += b"\xe9" + struct.pack("<i", thunk - (harness + 0x800 + len(h) + 5))
    put(harness + 0x800, h)
    # spy (0023F890 stand-in): [cells] = rdi, +8 = rcx, +0x10 = return word, +0x18 += 1; ret
    s = bytearray(b"\x49\xbb" + struct.pack("<Q", cells))
    s += bytes.fromhex("49893b") + bytes.fromhex("49894b08")               # mov [r11],rdi; mov [r11+8],rcx
    s += bytes.fromhex("4c8b1424") + bytes.fromhex("4d895310")             # mov r10,[rsp]; mov [r11+0x10],r10
    s += bytes.fromhex("49ff4318c3")                                       # inc qword [r11+0x18]; ret
    put(spy, s)
    # land2: [out] = rax, +8 = rcx, +0x10 = rdi; pop r15; ret
    l = bytearray(b"\x49\xbb" + struct.pack("<Q", out))
    l += bytes.fromhex("49890349894b0849897b10") + bytes.fromhex("415fc3")
    put(land2, l)
    run2 = C.CFUNCTYPE(None, C.c_uint64)(harness + 0x800)
    for _, cut, resume, callee in BOOK:
        t = arm.build_bookkeeping_guard(thunk, cut, resume, callee)
        assert {target for _, target in t.fixups} == {arm._pe(resume), arm._pe(callee)}, t.fixups
        remap = {arm._pe(resume): land2, arm._pe(callee): spy}
        t.fixups = [(o, remap[target]) for o, target in t.fixups]
        put(thunk, t.finish())
        for value in (0, ctx):
            C.c_uint8.from_address(ctx + 0x12124).value = 0
            C.c_uint64.from_address(cells + 0x18).value = 0
            run2(value)
            rax, rcx, rdi = (C.c_uint64.from_address(out + 8 * i).value for i in range(3))
            calls = C.c_uint64.from_address(cells + 0x18).value
            assert rax == 0x1234_5678 and rdi == value, (hex(cut), value)
            if value:
                assert C.c_uint8.from_address(ctx + 0x12124).value == 1
                assert calls == 1 and C.c_uint64.from_address(cells).value == ctx
                assert C.c_uint64.from_address(cells + 8).value == rcx == 0x0000_00AB_1234_5678
                assert C.c_uint64.from_address(cells + 0x10).value == land2, "exact return word = resume"
            else:
                assert calls == 0 and C.c_uint8.from_address(ctx + 0x12124).value == 0
                assert rcx == 0x0000_00AB_0000_0000, "or skipped with the call"
        print(f"bookkeeping guard {cut:08X}: null context -> {resume:08X} without store/or/call; "
              f"live -> store, or, 0023F890 with return word {resume:08X}")


if __name__ == "__main__":
    windows()
    execute()
    print("OK")
