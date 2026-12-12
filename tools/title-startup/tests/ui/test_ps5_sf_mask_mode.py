"""Check the staged Scaleform mask mode leaf on native and stock paths."""

import argparse
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/sched"))
from test_ps5_hair_region_cuts import (
    BASE, CALLER_RET, ENTRY_SP, SCRATCH, SHIFT, Emu, base_regs, check_window,
    jump_target, pe_bytes, preserved,
)


def verify(elf, stock, staged):
    site = 0x08CF7C50
    check_window(elf, stock, site, "448b87f80100004439c6750c")
    check_window(elf, stock, 0x08CF7CA2, "4c8d0db7be1c01")
    assert 0x08CF7CA9 + 0x11CBEB7 == 0x09EC3B60
    thunk = jump_target(staged, site, 7)
    resume = site + SHIFT + 7
    assert pe_bytes(staged, resume, 3) == bytes.fromhex("4439c6")
    name = b"skylinevice_ordered_sf_child_begin"
    hal = BASE + SCRATCH
    for context, mode, reference in [(0, 0, 0), (0, 3, 0xFEDCBA98), (hal + 0x10000, 2, 1)]:
        emu = Emu(staged, thunk, answers={name: 1}, exports=(name,))
        regs = base_regs()
        regs.update(rdi=hal, rsi=0xABCDEF0000000000 | mode, rdx=0x1234567800000000 | reference)
        emu.mu.mem_write(hal + 0x9BA0, struct.pack("<Q", context))
        emu.mu.mem_write(hal + 0x1F8, struct.pack("<I", 7))
        emu.mu.mem_write(BASE + ENTRY_SP, struct.pack("<Q", BASE + CALLER_RET))
        # Substitute RET at the stock join to verify the replayed R8D and stack.
        emu.mu.mem_write(BASE + resume, bytes([0xC3]))
        assert emu.run(regs, {CALLER_RET}, rsp=ENTRY_SP) == CALLER_RET
        if context:
            assert not emu.calls
            regs["r8"] = 7
        else:
            assert len(emu.calls) == 1
            call = emu.calls[0]
            assert call[:5] == (name, BASE, hal, (reference << 32) | mode, 3), call
            assert call[-1] == 8
        preserved(emu, regs)
    for va, raw, join, tail, reg, op in (
        (0x01A1E1B6, "488b83a09b0000", 0x01A1E241, "8b83040200003b8308020000", "rax", 4),
        (0x01A1E31E, "488b8ba09b0000", 0x01A1E334, "898308020000", "rcx", 5),
    ):
        check_window(elf, stock, va, raw)
        check_window(elf, stock, join, tail)
        thunk = jump_target(staged, va, 7)
        resume = va + SHIFT + 7
        length = join - va - 7 + len(bytes.fromhex(tail))
        assert pe_bytes(staged, resume, length) == pe_bytes(stock, resume, length)
        for context in (0, hal + 0x10000):
            emu = Emu(staged, thunk, answers={name: 1}, exports=(name,))
            regs = base_regs()
            regs.update(rbx=hal, rax=2, rdx=0xABCDEF00FEDCBA98)
            emu.mu.mem_write(hal + 0x9BA0, struct.pack("<Q", context))
            stop = emu.run(regs, {resume, join + SHIFT})
            if context:
                assert stop == resume and not emu.calls
                regs[reg] = context
            else:
                assert stop == join + SHIFT and len(emu.calls) == 1
                expected = 0xFEDCBA9800000006 if op == 4 else 2
                call = emu.calls[0]
                assert call[:5] == (name, BASE, hal, expected, op) and call[-1] == 8, call
            preserved(emu, regs)
    print("Scaleform mask mode and end-mask stock replay and native ops 3..5 verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.stock_pe.read_bytes(), args.staged.read_bytes())
