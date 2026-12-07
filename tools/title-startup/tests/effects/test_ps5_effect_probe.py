"""GPU-free check of the 025D00E0 miss-tail owner (attach_ps5_effect_probe).

    py -3.12 tools/title-startup/tests/effects/test_ps5_effect_probe.py STAGED_PE [ELF]

* ELF and staged PE: every anchor is stock in the ELF; in the PE the miss tail ``025D01A1`` is a
  JMP into the thunk, the rest of ``025D00E0`` is stock and the thunk's IAT slot imports
  ``skylinevice_effect_registry_probe_miss``.
* Unicorn: the real staged bytes of ``025D00E0`` and the thunk run with an empty set
  ``E3F2000`` (capacity 0) and a stub at the IAT slot. Checked: enrolled return + owner object
  returns the object with every other GPR intact; owner 0, FXDB not ready and key 0 return the
  stock 0 (the stub is not called for the last two); the stub receives
  (image, key, guest return word) in RDI/RSI/RDX.
"""

import struct
import sys
from pathlib import Path

import pefile
from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_RAX, UC_X86_REG_RBX, UC_X86_REG_RCX, UC_X86_REG_RDI,
                               UC_X86_REG_RDX, UC_X86_REG_RSI, UC_X86_REG_RSP, UC_X86_REG_R8,
                               UC_X86_REG_R12, UC_X86_REG_R15)

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from installers.effects.attach_ps5_effect_probe import ANCHORS, EXPORTS, MISS, MISS_STOCK, READY  # noqa: E402

PE_SHIFT = 0x10000
BASE = 0x1_4000_0000


def elf_bytes(elf, va, n):
    data = Path(elf).read_bytes()
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    for i in range(struct.unpack_from("<H", data, 0x38)[0]):
        p_type, _, off, vaddr, _, filesz, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + i * 56)
        if p_type == 1 and vaddr <= va < vaddr + filesz:
            return data[off + va - vaddr:off + va - vaddr + n]
    raise KeyError(hex(va))


def main():
    staged = sys.argv[1]
    elf = sys.argv[2] if len(sys.argv) > 2 else str(ROOT / "_decomp/ps5-retail/eboot.elf")
    if not Path(elf).exists():
        elf = "D:/SkylineVice/_decomp/ps5-retail/eboot.elf"
    for va, text in ((MISS, MISS_STOCK),) + ANCHORS:
        assert elf_bytes(elf, va, len(text) // 2).hex() == text, f"ELF {va:#x}"
    pe = pefile.PE(staged, fast_load=True)
    pe.parse_data_directories()
    for va, text in ANCHORS:
        assert pe.get_data(va + PE_SHIFT, len(text) // 2).hex() == text, f"PE anchor {va:#x}"
    tail = pe.get_data(MISS + PE_SHIFT, 5)
    assert tail[0] == 0xE9, tail.hex()
    thunk = MISS + PE_SHIFT + 5 + struct.unpack("<i", tail[1:])[0]
    slots = {i.address - pe.OPTIONAL_HEADER.ImageBase: i.name
             for e in pe.DIRECTORY_ENTRY_IMPORT for i in e.imports}
    code = pe.get_data(thunk, 0x400)
    # IAT slot used by the thunk's `call [rip+disp]`.
    at = code.find(bytes.fromhex("c5f877ff15"))
    assert at > 0
    slot = thunk + at + 9 + struct.unpack_from("<i", code, at + 5)[0]
    assert slots.get(slot) == EXPORTS[0], slots.get(slot)

    # Unicorn has no AVX: blank the _SAVE/_RESTORE ymm spills and vzeroupper (YMM state is
    # not under test here; GPRs, flags, MXCSR and the stack are).
    code = bytearray(code)
    for k in range(len(code) - 9):
        if code[k] == 0xC5 and code[k + 1] in (0xFE, 0x7E) and code[k + 2] in (0x7F, 0x6F) \
                and code[k + 4] == 0x24:
            code[k:k + 9] = b"\x90" * 9
    code = bytes(code).replace(bytes.fromhex("c5f877"), b"\x90" * 3)
    probe = pe.get_data(0x025D00E0 + PE_SHIFT, 0xD0)
    stub_rva = 0x0100_0000
    ret_enrolled = 0x029A0E27 + PE_SHIFT

    def run(ready, key, answer):
        mu = Uc(UC_ARCH_X86, UC_MODE_64)
        mu.mem_map(BASE, 0x1100_0000)
        mu.mem_write(BASE + 0x025D00E0 + PE_SHIFT, probe)
        mu.mem_write(BASE + thunk, code)
        mu.mem_write(BASE + slot, struct.pack("<Q", BASE + stub_rva))
        mu.mem_write(BASE + stub_rva, b"\xc3")
        mu.mem_write(BASE + READY + PE_SHIFT, bytes([ready]))
        mu.mem_write(BASE + 0x0E3F2000 + PE_SHIFT, b"\0" * 16)  # empty set: capacity 0
        stack = BASE + 0x0F00_0000
        mu.mem_write(stack, struct.pack("<Q", BASE + ret_enrolled))
        mu.mem_write(BASE + ret_enrolled, b"\xf4")
        regs = {UC_X86_REG_RBX: 0x1111, UC_X86_REG_RCX: 0x2222, UC_X86_REG_R8: 0x3333,
                UC_X86_REG_R12: 0x4444, UC_X86_REG_R15: 0x5555, UC_X86_REG_RSI: 0x6666,
                UC_X86_REG_RDX: 0x7777}
        for r, v in regs.items():
            mu.reg_write(r, v)
        mu.reg_write(UC_X86_REG_RDI, key)
        mu.reg_write(UC_X86_REG_RSP, stack)
        seen = []

        def hook(uc, address, size, _):
            if address == BASE + stub_rva:
                seen.append((uc.reg_read(UC_X86_REG_RDI), uc.reg_read(UC_X86_REG_RSI),
                             uc.reg_read(UC_X86_REG_RDX)))
                uc.reg_write(UC_X86_REG_RAX, answer)
            if address == BASE + ret_enrolled:
                uc.emu_stop()
        mu.hook_add(UC_HOOK_CODE, hook)
        mu.emu_start(BASE + 0x025D00E0 + PE_SHIFT, 0, count=20000)
        assert mu.reg_read(UC_X86_REG_RSP) == stack + 8
        for r, v in regs.items():
            assert mu.reg_read(r) == v, (r, hex(mu.reg_read(r)))
        assert mu.reg_read(UC_X86_REG_RDI) == key
        return mu.reg_read(UC_X86_REG_RAX), seen

    rax, seen = run(1, 0x8DB442BB, 0xFD_4817_0000)
    assert rax == 0xFD_4817_0000 and seen == [(BASE, 0x8DB442BB, BASE + ret_enrolled)], (hex(rax), seen)
    assert run(1, 0x8DB442BB, 0) == (0, [(BASE, 0x8DB442BB, BASE + ret_enrolled)])
    assert run(0, 0x8DB442BB, 0xDEAD) == (0, [])
    assert run(1, 0, 0xDEAD) == (0, [])
    print(f"effect probe: thunk PE {thunk:#x}, IAT {slot:#x}; served, owner-0, not-ready and key-0 arms ok")


if __name__ == "__main__":
    main()
