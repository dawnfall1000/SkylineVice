"""GPU-free x64 test of the r122 legacy-context guards in PrepareRetailUiTextureBinding 01A22D20.

    py -3.12 tools/title-startup/tests/ui/test_ps5_sf_texture_bind_guards.py

Each guard is cut on the stock instruction(s) right after the block's fs:[0]
read (the baseline PE holds the converter's TLS shim at the read itself, and the
stage audit only admits ELF stock bytes in retarget windows). RAX = fs:[0] there.
Executes each guard natively and checks both arms: a null legacy context
[fs:0 - 0x28] lands on the block's stock exit with every register intact; a live
one lands after the cut with only the replayed instruction's effect. Also checks
the ELF/baseline windows.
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

import ctypes as C
import struct

import installers.ui.attach_ps5_sf_publish as sf
from tests.ui.test_ps5_prim_menugaps import ELF, PES, elf_reader, pe_reader

# Independent ELF literals (disassembly of 01A22D20, r122): (TLS read, cut, cut bytes, exit).
GUARDS = (
    (0x01A22E67, 0x01A22E70, "48b9ffffffffffff0000", 0x01A22E95),   # movabs rcx, 0xFFFFFFFFFFFF
    (0x01A22EAD, 0x01A22EB6, "4189df41c1ef02", 0x01A22EFD),         # mov r15d,ebx; shr r15d,2
    (0x01A22F2F, 0x01A22F38, "4189df41c1ef02", 0x01A22EFD),
)
TLS_READ = bytes.fromhex("64488b042500000000")

# Register order for the in/out cells (rsp is out-only).
REGS = ("rax", "rcx", "rdx", "rbx", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r12", "r13", "r14", "r15", "r11")
CODE = {"rax": 0, "rcx": 1, "rdx": 2, "rbx": 3, "rsp": 4, "rbp": 5, "rsi": 6, "rdi": 7,
        "r8": 8, "r9": 9, "r10": 10, "r11": 11, "r12": 12, "r13": 13, "r14": 14, "r15": 15}
PATTERN = 0x5A5A_1234_5678_A5A5


def windows():
    assert GUARDS == tuple(sf.CONTEXT_GUARDS), sf.CONTEXT_GUARDS
    elf = elf_reader()
    for read_va, cut, raw, _ in GUARDS:
        assert elf(read_va, 9) == TLS_READ, (hex(read_va), elf(read_va, 9).hex())
        assert elf(cut, len(raw) // 2).hex() == raw, hex(cut)
    for name, path in PES.items():
        read = pe_reader(path)
        for read_va, cut, raw, _ in GUARDS:
            got = read(read_va, 9)
            assert got == TLS_READ or (got[0] == 0xE9 and got[5:] == b"\x90" * 4), (name, hex(read_va), got.hex())
            sf.guard_windows(lambda rva, n: read(rva - 0x10000, n), read_va, cut, raw)
    # The anchors inside 01A22D20 that the guards must not overlap.
    for va, raw in ((0x01A22ECB, "4f8964fd40"), (0x01A22FCD, "49c7809800000000000000")):
        assert elf(va, len(raw) // 2).hex() == raw
        n = len(raw) // 2
        assert all(not (c <= va < c + len(r) // 2 or va <= c < va + n) for _, c, r, _ in GUARDS)
    print(f"windows: {len(GUARDS)} TLS reads (ELF / baseline shim) and stock cuts; anchors 01A22ECB / 01A22FCD disjoint")


def store(reg, disp):   # mov [r11+disp8], reg
    c = CODE[reg]
    return bytes([0x49 | (0x04 if c >= 8 else 0), 0x89, 0x40 | ((c & 7) << 3) | 3, disp])


def load(reg, disp):    # mov reg, [r11+disp8]
    c = CODE[reg]
    return bytes([0x49 | (0x04 if c >= 8 else 0), 0x8B, 0x40 | ((c & 7) << 3) | 3, disp])


def thunk_fixture():
    k = C.windll.kernel32
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    base = k.VirtualAlloc(None, 0x10000, 0x3000, 0x40)
    assert base
    harness, thunk, land, block = base, base + 0x1000, base + 0x2000, base + 0x6000
    spy, spy_cells, iat_cell, frame = base + 0x3000, base + 0x3100, base + 0x3200, base + 0x8000
    cells_in, cells_out, save, red, jmpcell = base + 0x9000, base + 0x9100, base + 0x9200, base + 0x9300, base + 0x9400

    def put(at, data):
        C.memmove(at, bytes(data), len(data))

    def q(at, value=None):
        cell = C.c_uint64.from_address(at)
        if value is not None:
            cell.value = value & (2**64 - 1)
        return cell.value

    # Landing pads: 1 = continue (site+9), 2 = block exit.
    common = land + 0x400

    def landing(at, ident):
        code = bytearray()
        code += bytes.fromhex("4c899c2400ffffff")                 # mov [rsp-0x100], r11
        code += b"\x49\xbb" + struct.pack("<Q", cells_out)         # movabs r11, OUT
        for i, reg in enumerate(REGS[:-1]):
            code += store(reg, 8 * i)
        code += store("rsp", 0x78)
        code += bytes.fromhex("488b842400ffffff")                 # mov rax, [rsp-0x100]
        code += store("rax", 0x70)                                 # r11 value
        code += bytes.fromhex("41c68380000000") + bytes([ident])   # mov byte [r11+0x80], id
        code += bytes.fromhex("488d742480")                        # lea rsi, [rsp-0x80]
        code += b"\x48\xbf" + struct.pack("<Q", red)               # movabs rdi, RED
        code += bytes.fromhex("b910000000f348a5")                  # mov ecx,16; rep movsq
        code += b"\xe9" + struct.pack("<i", common - (at + len(code) + 5))
        put(at, code)

    landing(land, 1)
    landing(land + 0x200, 2)
    c = bytearray()
    c += b"\x49\xbb" + struct.pack("<Q", save)                     # movabs r11, SAVE
    c += bytes.fromhex("498b6300")                                 # mov rsp, [r11]
    c += bytes.fromhex("4881c408010000")                           # add rsp, 0x108
    c += bytes.fromhex("415f415e415d415c5f5e5d5bc3")               # pops, ret
    put(common, c)

    h = bytearray()
    h += bytes.fromhex("5355565741544155415641574881ec08010000")  # pushes; sub rsp,0x108
    h += b"\x49\xbb" + struct.pack("<Q", save)                     # movabs r11, SAVE
    h += bytes.fromhex("49896300")                                 # mov [r11], rsp
    h += bytes.fromhex("488d7c2480b910000000")                     # lea rdi,[rsp-0x80]; mov ecx,16
    h += b"\x48\xb8" + struct.pack("<Q", PATTERN) + bytes.fromhex("f348ab")  # rep stosq
    h += b"\x49\xbb" + struct.pack("<Q", cells_in)                 # movabs r11, IN
    for i, reg in enumerate(REGS):
        h += load(reg, 8 * i)                                      # r11 last
    h += b"\xff\x25" + struct.pack("<i", jmpcell - (harness + len(h) + 6))
    put(harness, h)
    run = C.CFUNCTYPE(None)(harness)

    # r124 bridge spy: records (rdi, rsi, rdx, rcx, r8, r9) and a call count.
    sp = bytearray(b"\x48\xb8" + struct.pack("<Q", spy_cells))   # movabs rax, CELLS
    for i, reg in enumerate(("rdi", "rsi", "rdx", "rcx", "r8", "r9")):
        c = CODE[reg]
        sp += bytes([0x48 | (0x04 if c >= 8 else 0), 0x89, 0x40 | ((c & 7) << 3), 8 * i])  # mov [rax+8i], reg
    sp += bytes.fromhex("48ff4030c3")                              # inc qword [rax+0x30]; ret
    put(spy, sp)
    q(iat_cell, spy)
    WRAPPER = 0x11_15B8_0F20

    # Guest fs:[0] = block + 0x1340; the legacy context is [fs:0 - 0x28] = block + 0x1318.
    fs0 = block + 0x1340
    sentinels = {reg: 0x1111_0000_0000_0000 + 0x0101 * (i + 1) for i, reg in enumerate(REGS)}
    sentinels["rax"] = fs0
    sentinels["rbx"] = 0x0000_0000_0000_04FD     # live r122 slot word (slot 0x13F)
    sentinels["rbp"] = frame                     # 01A22D20 frame: [rbp-0x30] = wrapper
    sentinels["r12"] = 0x10_2351_5460            # live r123a plane record
    sentinels["r14"] = 0                         # plane index
    q(frame - 0x30, WRAPPER)
    for i, reg in enumerate(REGS):
        q(cells_in + 8 * i, sentinels[reg])

    for index, (read_va, cut, raw, exit_va) in enumerate(sf.CONTEXT_GUARDS):
        kind = sf.GUARD_PLANE_KIND.get(index)
        assert kind == {0: None, 1: 1, 2: 2}[index]
        t = sf.build_context_guard(thunk, cut, raw, exit_va, kind, {"plane": 0x7FFF_0000})
        remap = {sf._pe(exit_va): land + 0x200, sf._pe(cut) + len(raw) // 2: land, 0x7FFF_0000: iat_cell, 0: base}
        targets = {target for _, target in t.fixups}
        assert {sf._pe(exit_va), sf._pe(cut) + len(raw) // 2} <= targets and ((0x7FFF_0000 in targets) == (kind is not None)), (hex(cut), t.fixups)
        t.fixups = [(offset, remap.get(target, target)) for offset, target in t.fixups]
        put(thunk, t.finish())
        q(jmpcell, thunk)
        for ctx, want in ((0, 2), (0x1004_d7d2_00, 1)):
            q(block + 0x1318, ctx)
            C.c_uint8.from_address(cells_out + 0x80).value = 0
            q(spy_cells + 0x30, 0)
            run()
            calls = q(spy_cells + 0x30)
            if want == 2 and kind is not None:
                args = [q(spy_cells + 8 * i) for i in range(6)]
                assert calls == 1 and args[0] == base and args[1] & 0xFFFFFFFF == kind and args[2:] == [
                    WRAPPER, sentinels["r12"], sentinels["rbx"], sentinels["r14"]], (hex(cut), [hex(a) for a in args])
            else:
                assert calls == 0, (hex(cut), ctx, "bridge called")
            got = C.c_uint8.from_address(cells_out + 0x80).value
            assert got == want, (hex(cut), ctx, got)
            out = {reg: q(cells_out + 8 * i) for i, reg in enumerate(REGS[:-1])}
            out["r11"] = q(cells_out + 0x70)
            expect = dict(sentinels)
            if want == 1:  # the replayed cut
                if raw.startswith("48b9"):
                    expect["rcx"] = 0xFFFF_FFFF_FFFF
                else:
                    expect["r15"] = 0x4FD >> 2
            for reg in REGS:
                assert out[reg] == expect[reg], (hex(cut), ctx, reg, hex(out[reg]), hex(expect[reg]))
            assert q(cells_out + 0x78) == q(save), (hex(cut), "rsp moved")
            assert all(q(red + 8 * i) == PATTERN for i in range(16)), (hex(cut), "red zone written")
        print(f"guard {cut:08X} (read {read_va:08X}): null context -> exit {exit_va:08X}"
              f"{f' after reporting plane kind {kind} (wrapper, r12, rbx, r14)' if kind else ''}, live -> "
              f"{cut + len(raw) // 2:08X} after replaying {raw}; registers, rsp and red zone intact")


if __name__ == "__main__":
    windows()
    thunk_fixture()
    print("all Scaleform texture-bind context guard fixtures passed")
