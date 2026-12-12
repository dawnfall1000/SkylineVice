"""Unicorn checks of the staged Scaleform mask depth reads and original joins."""

import argparse
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/sched"))
from test_ps5_hair_region_cuts import (
    BASE, SCRATCH, SHIFT, ZF, Emu, base_regs, check_window, jump_target, pe_bytes, preserved)


def verify(elf, stock, staged):
    hal = BASE + SCRATCH
    ctx, end, rt, holder = (hal + i * 0x20000 for i in range(1, 5))
    live_depth, native_depth = 0x10_2300_1100, 0x10_2400_2200
    for va, original, join, test, dest, top in (
        (0x02588ACE, "488b8ba09b0000488b8910250100", 0x02588ADC, "4885c97426", "rcx", "rdi"),
        (0x025896FD, "488b93a09b0000488b9210250100", 0x0258970B, "4885d2741e", "rdx", "rax"),
        (0x01A1DEA9, "488b93a09b0000488b9210250100", 0x01A1DEB7, "4885d27428", "rdx", "r14"),
    ):
        check_window(elf, stock, va, original + test)
        thunk = jump_target(staged, va, 14)
        resume = join + SHIFT
        assert pe_bytes(staged, resume, 5) == bytes.fromhex(test)
        for context, target, link, record, expected in (
            (ctx, rt, holder, native_depth, live_depth),
            (ctx, rt, holder, native_depth, 0),
            (0, rt, holder, native_depth, native_depth),
            (0, 0, holder, native_depth, 0),
            (0, rt, 0, native_depth, 0),
            (0, rt, holder, 0, 0),
        ):
            emu = Emu(staged, thunk, exports=())
            regs = base_regs()
            regs["rbx"] = hal
            regs[top] = end
            regs["rax" if dest == "rcx" else "rcx"] = 0xABCDEF00
            for address, value in (
                (hal + 0x9BA0, context), (ctx + 0x12510, expected if context else live_depth),
                (end - 0x340, target), (rt + 0x18, link), (holder + 0x28, record),
            ):
                emu.mu.mem_write(address, struct.pack("<Q", value))
            # Execute the original TEST up to the JE to verify provisioning flags.
            emu.mu.mem_write(BASE + resume, bytes.fromhex(test))
            assert emu.run(regs, {resume + 3}) == resume + 3
            regs[dest] = expected
            preserved(emu, regs)
            assert bool(emu.flags() & ZF) == (expected == 0)
        print(f"{va:08X} live and retained depth reads rejoin stock at {join:08X}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.stock_pe.read_bytes(), args.staged.read_bytes())
