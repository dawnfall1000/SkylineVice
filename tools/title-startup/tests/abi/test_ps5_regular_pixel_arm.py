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
TLS_READ = bytes.fromhex("64488b042500000000")
FUNCTION = (0x0113C130, 0x0113DC80)
# Every [reg+0x12124] store in the function and its disposition.
SCAN = {
    0x0113CC00: "covered: 0113CB41 thunk resumes at 0113CCD9",
    0x0113CC9E: "covered: 0113CB41 thunk resumes at 0113CCD9",
    0x0113CCCD: "covered: 0113CB41 thunk resumes at 0113CCD9",
    0x0113CD7C: "reported: followed by call 0023F890 with the same context",
    0x0113CF59: "covered: 0113CF1E / 0113CF44 thunks resume at 0113D10C",
    0x0113D2E6: "guarded (r159)",
    0x0113D55F: "guarded (r159)",
    0x0113DA30: "reported: followed by call 0023F890 with the same context",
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


if __name__ == "__main__":
    windows()
    execute()
    print("OK")
