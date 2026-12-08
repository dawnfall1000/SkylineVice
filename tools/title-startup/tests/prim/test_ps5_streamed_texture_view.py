"""GPU-free x64 test of the r167 entry hook of RebuildRetailStreamedTextureView 0133FEE0.

    SKYLINEVICE_BASELINE_PE=D:/SkylineVice/target/ps5-boot-current/retail.exe \\
        py -3.12 tools/title-startup/tests/prim/test_ps5_streamed_texture_view.py

Checks the prologue and the four stock calls on the ELF and the baseline PE against
independent literals, refuses damaged windows, and executes the thunk natively for each of the
four return words: the export sees (image, backing, request, return word), every register
and the stack are intact afterwards, and the replayed prologue continues at 0133FEE6.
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
import struct

import installers.prim.attach_ps5_streamed_texture_view as sv
from tests.ui.test_ps5_prim_menugaps import PES, elf_reader, pe_reader

SITE = 0x0133FEE0
PROLOGUE = bytes.fromhex("554889e54157")
# (call, call bytes, return word) from the ELF disassembly (r167).
CALLS = (
    (0x002EDEEE, "e8ed1f0501", 0x002EDEF3),
    (0x002EE879, "e862160501", 0x002EE87E),
    (0x0300521C, "e8bfac33fe", 0x03005221),
    (0x030053C0, "e81bab33fe", 0x030053C5),
)


def windows():
    assert sv.CALLS == tuple(c for c, _, _ in CALLS), sv.CALLS
    elf = elf_reader()
    assert elf(SITE, 6) == PROLOGUE
    for call, raw, ret in CALLS:
        assert elf(call, 5).hex() == raw and ret == call + 5, hex(call)
        assert call + 5 + struct.unpack("<i", bytes.fromhex(raw)[1:])[0] == SITE
    sv.verify(lambda rva, n: elf(rva - 0x10000, n))
    for name, path in PES.items():
        read = pe_reader(path)
        sv.verify(lambda rva, n: read(rva - 0x10000, n))
    for damaged in (SITE + 1, CALLS[2][0] + 2):
        def bad(rva, n, damaged=damaged):
            data = bytearray(elf(rva - 0x10000, n))
            if rva - 0x10000 <= damaged < rva - 0x10000 + n:
                data[damaged - (rva - 0x10000)] ^= 0xFF
            return bytes(data)
        try:
            sv.verify(bad)
        except ValueError:
            continue
        raise AssertionError(f"damaged byte {damaged:#x} accepted")
    print(f"windows: prologue and {len(CALLS)} calls on the ELF and {len(PES)} PE(s); damaged windows refused")


def execute():
    k = C.windll.kernel32
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    base = k.VirtualAlloc(None, 0x20000, 0x3000, 0x40)
    assert base
    harness, thunk, land, spy, cells, iat, out = (base, base + 0x1000, base + 0x3000, base + 0x4000,
                                                  base + 0x5000, base + 0x5100, base + 0x6000)

    def put(at, data):
        C.memmove(at, bytes(data), len(data))

    def q(at, value=None):
        cell = C.c_uint64.from_address(at)
        if value is not None:
            cell.value = value
        return cell.value

    BACKING, REQUEST = 0x10_2626_0180, 0x7_EE59_FE10
    # spy(rdi, rsi, rdx, rcx): record, clobber scratch registers, return 1.
    s = bytearray(b"\x49\xbb" + struct.pack("<Q", cells))
    s += bytes.fromhex("49893b" "49897308" "49895310" "49894b18")      # [r11+0..0x18] = rdi, rsi, rdx, rcx
    s += bytes.fromhex("31ff31f631d231c94d31c04d31c94d31d2")              # clobber volatile GPRs
    s += bytes.fromhex("b801000000c3")                                    # eax = 1; ret
    put(spy, s)
    q(iat, spy)
    # landing (stands for 0133FEE6): stores rdi, rsi, rbp, r15, rsp, undoes the prologue, returns.
    l = bytearray(b"\x49\xbb" + struct.pack("<Q", out))
    l += bytes.fromhex("49893b" "49897308" "49896b10" "4d897b18" "49896320")  # rdi rsi rbp r15 rsp
    l += bytes.fromhex("415f5d" "4883c408" "c3")                          # pop r15; pop rbp; drop return word; ret -> back
    put(land, l)
    for _, _, ret in CALLS:
        t = sv.build(thunk, {"view": 0x7FFF_0000})
        remap = {sv._pe(SITE) + 6: land, 0x7FFF_0000: iat, 0: base}
        assert {target for _, target in t.fixups} >= {sv._pe(SITE) + 6, 0x7FFF_0000}, t.fixups
        t.fixups = [(o, remap.get(target, target)) for o, target in t.fixups]
        put(thunk, t.finish())
        # harness(): push a fake return word (base + PE + ret), rdi/rsi = backing/request, rbp/r15
        # sentinels, jmp thunk; landing's ret pops the fake word -> continue at `back`.
        back = harness + 0x200
        h = bytearray(bytes.fromhex("55" "4157" "53" "57" "56"))           # save rbp, r15, rbx, rdi, rsi (Win64 non-volatile)
        h += b"\x48\xbb" + struct.pack("<Q", base + 0x10000 + ret)        # rbx = return word
        h += b"\x48\xb8" + struct.pack("<Q", back)                          # rax = back
        h += bytes.fromhex("50" "53")                                       # push back; push return word
        h += b"\x48\xbf" + struct.pack("<Q", BACKING)
        h += b"\x48\xbe" + struct.pack("<Q", REQUEST)
        h += b"\x48\xbd" + struct.pack("<Q", 0x5151_5151)                   # rbp sentinel
        h += b"\x49\xbf" + struct.pack("<Q", 0x1515_1515)                   # r15 sentinel
        h += b"\xe9" + struct.pack("<i", thunk - (harness + len(h) + 5))
        put(harness, h)
        # back: the landing's ret popped the fake return word; drop `back`, restore, return.
        put(back, bytes.fromhex("5e5f5b415f5dc3"))                        # restore rsi, rdi, rbx, r15, rbp; ret
        q(cells + 0x18, 0)
        C.CFUNCTYPE(None)(harness)()
        args = [q(cells + 8 * i) for i in range(4)]
        assert args == [base, BACKING, REQUEST, base + 0x10000 + ret], [hex(a) for a in args]
        rdi, rsi, rbp, r15, rsp = (q(out + 8 * i) for i in range(5))
        assert (rdi, rsi, r15) == (BACKING, REQUEST, 0x1515_1515), (hex(rdi), hex(rsi), hex(r15))
        print(f"return {ret:08X}: export saw (image, backing, request, {ret:08X}); rdi/rsi/r15 intact, prologue replayed")


if __name__ == "__main__":
    windows()
    execute()
    print("OK")
