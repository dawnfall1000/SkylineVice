"""Check the staged instance-culling image observations and stock replay."""

import argparse
import struct
import sys
from pathlib import Path

STARTUP = Path(__file__).resolve().parents[2]
ROOT = STARTUP.parents[1]
sys.path.insert(0, str(STARTUP / "tests/sched"))
from test_ps5_hair_region_cuts import (
    BASE, SCRATCH, SHIFT, Emu, base_regs, check_window, jump_target, pe_bytes, preserved)
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


def verify(elf, stock, staged):
    begin = b"skylinevice_begin_cull_phase_images"
    capture = b"skylinevice_capture_cull_phase_images"
    for va, original, export, route in (
        (0x0645C53E, "31f6498d7c2408", begin, None),
        (0x064488FA, "488b4028488b4018", capture, 2),
        (0x06448A08, "488b4028488b5018", capture, 0x1234),
    ):
        check_window(elf, stock, va, original)
        raw = bytes.fromhex(original)
        thunk = jump_target(staged, va, len(raw))
        done = va + SHIFT + len(raw)
        # Unicorn blanks AVX moves. Check all YMM spills and restores on the
        # actual staged path, including the restore immediately before replay.
        code = pe_bytes(staged, thunk, 0x800)
        assert code.startswith(_SAVE)
        call = code.index(bytes.fromhex("c5f877ff15"), len(_SAVE))
        assert code[call + 9:].startswith(_RESTORE + raw + b"\xe9")
        emu = Emu(staged, thunk, exports=(begin, capture))
        regs = base_regs()
        primary, sampled, record = BASE + SCRATCH, BASE + SCRATCH + 0x100, 0x10_5432_1080
        regs.update(rax=primary, r12=BASE + SCRATCH + 0x500, r14=0xABC000001234)
        emu.mu.mem_write(primary + 0x28, struct.pack("<Q", sampled))
        emu.mu.mem_write(sampled + 0x18, struct.pack("<Q", record))
        assert emu.run(regs, {done}, flags=0x203) == done
        assert len(emu.calls) == 1
        call = emu.calls[0]
        assert call[:2] == (export, BASE) and call[7] == 8
        expected = regs.copy()
        if route is None:
            expected.update(rsi=0, rdi=regs["r12"] + 8)
            assert emu.flags() == 0x246  # xor esi,esi
        else:
            assert call[2:5] == (regs["r12"], primary, route)
            if va == 0x064488FA:
                expected.update(rax=record)
            else:
                expected.update(rax=sampled, rdx=record)
            assert emu.flags() == 0x203
        preserved(emu, expected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.stock_pe.read_bytes(), args.staged.read_bytes())
    print("ok")
