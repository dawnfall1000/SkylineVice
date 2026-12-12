"""Check the staged Scaleform rectangle publication, submit and live call."""

import argparse
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/sched"))
from test_ps5_hair_region_cuts import (
    BASE, SCRATCH, SHIFT, STACK, Emu, base_regs, check_window, jump_target, pe_bytes, preserved)
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE
from unicorn.x86_const import UC_X86_REG_RSP


def verify(elf, stock, staged):
    site = 0x01A1F2CD
    original = "e8ee1df0fe"
    tail = "488b034889df42ff94f8380300004501f64889df438d3476e801010000"
    resume = "4c8b6598b8180000004589e64529ee"
    check_window(elf, stock, site, original + tail + resume)
    for va, raw in ((0x01A1F0C8, "488975a0"), (0x01A1F175, "e83647000080bba812000000")):
        check_window(elf, stock, va, raw)
        assert pe_bytes(staged, va + SHIFT, len(raw) // 2).hex() == raw
    stock_ret, done = SHIFT + 0x01A1F2D2, SHIFT + 0x01A1F2EF
    assert pe_bytes(staged, stock_ret, len(tail + resume) // 2).hex() == tail + resume
    thunk = jump_target(staged, site, 5)
    code = pe_bytes(staged, thunk, 0x800)
    assert code.startswith(_SAVE)
    reject = thunk + code.index(_RESTORE + b"\x0f\x0b") + len(_RESTORE)
    export = b"skylinevice_ordered_sf_surface_fill"
    regs = base_regs()
    regs.update(rbx=BASE + SCRATCH, r13=0x100000006, r14=0xAA5500000003)
    callee = SHIFT + 0x009210C0
    stops = {callee, done, reject, stock_ret}
    for answer in (1, 0, 2, 0x100000001):
        emu = Emu(staged, thunk, {export: answer}, exports=(export,))
        assert emu.run(regs, stops, flags=0x243) == (done if answer == 1 else reject)
        assert emu.calls == [(export, BASE, regs["rbx"], regs["rbp"], 2, regs["r13"], 3, 8)]
        preserved(emu, regs)
        assert emu.flags() == 0x243

    emu = Emu(staged, thunk, exports=(export,))
    emu.mu.mem_write(regs["rbx"] + 0x9BA0, struct.pack("<Q", BASE + SCRATCH + 0x10000))
    assert emu.run(regs, stops, flags=0x243) == callee
    assert not emu.calls and emu.flags() == 0x243
    assert all(emu.reg(name) == value for name, value in regs.items())
    assert emu.mu.reg_read(UC_X86_REG_RSP) == BASE + STACK - 8
    assert emu.mem(STACK - 8, 8) == struct.pack("<Q", BASE + stock_ret)
    print("Scaleform rectangle native success, refusal and live call verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.stock_pe.read_bytes(), args.staged.read_bytes())
