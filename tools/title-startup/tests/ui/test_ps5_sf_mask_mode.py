"""Check the staged Scaleform mask mode leaf on native and stock paths."""

import argparse
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/sched"))
from test_ps5_hair_region_cuts import (
    BASE, CALLER_RET, ENTRY_SP, SCRATCH, SHIFT, Emu, base_regs, check_window,
    elf_bytes, jump_target, pe_bytes, preserved,
)


def verify_pop(elf, stock, staged, name, hal):
    # Both inline colour decisions skip updates for exactly the class of modes 1 and 6.
    classes = [struct.unpack("<I", elf_bytes(elf, 0x09EC3B60 + 36 * m + 12, 4))[0] for m in range(10)]
    for mode in (1, 6):
        assert sum(1 << m for m, cls in enumerate(classes) if cls == classes[mode]) == 0x362
    join = 0x01A1DE94
    check_window(elf, stock, join, "4883c4085b415e415f5dc3")
    assert pe_bytes(staged, SHIFT + join, 11) == pe_bytes(stock, SHIFT + join, 11)
    for start, va, end, mode in (
        (0x01A1DDDC, 0x01A1DE04, join, 1),
        (0x01A1DF59, 0x01A1DF66, 0x01A1DFF6, 6),
    ):
        check_window(elf, stock, va, "488b93a09b0000")
        for a, b in ((start, va), (va + 7, end)):
            before = elf_bytes(elf, a, b - a)
            assert before == pe_bytes(stock, SHIFT + a, b - a) == pe_bytes(staged, SHIFT + a, b - a)
        thunk = jump_target(staged, va, 7)
        ref = 0 if mode == 1 else 0xFEDCBA98
        # Execute the stock choice as well. A cache hit must not call any owner.
        for context in (0, hal + 0x10000):
            for old, prior in ((mode, ref), (mode, ref ^ 1), (3, ref)):
                emu = Emu(staged, thunk, answers={name: 1}, exports=(name,))
                regs = base_regs()
                regs.update(rbx=hal, r14=hal + 0x20000)
                emu.mu.mem_write(hal + 0x9BA0, struct.pack("<Q", context))
                emu.mu.mem_write(hal + 0x1F8, struct.pack("<II", old, prior))
                emu.mu.mem_write(regs["r14"] - 0x2C, struct.pack("<I", ref))
                for a, b in ((0x01A1DDDC, 0x01A1DE04), (0x01A1DF59, 0x01A1DF66)):
                    emu.mu.mem_write(BASE + SHIFT + a, pe_bytes(staged, SHIFT + a, b + 7 - a))
                emu.thunk = SHIFT + 0x01A1DDDC
                stop = emu.run(regs, {SHIFT + join, SHIFT + va + 7})
                regs.update(rax=0, rcx=old, rdx=prior, rsi=ref if ref else (old ^ 1) | prior)
                if (old, prior) == (mode, ref):
                    assert stop == SHIFT + join and not emu.calls
                elif context:
                    assert stop == SHIFT + va + 7 and not emu.calls
                    regs["rdx"] = context
                else:
                    assert stop == SHIFT + join and len(emu.calls) == 1
                    call = emu.calls[0]
                    assert call[:5] == (name, BASE, hal, (ref << 32) | mode, 3) and call[-1] == 8, call
                preserved(emu, regs)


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
    verify_pop(elf, stock, staged, name, hal)
    print("Scaleform mask mode, pop and end-mask stock replay and native ops 3..5 verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.stock_pe.read_bytes(), args.staged.read_bytes())
