#!/usr/bin/env python3
"""GPU-free static check of the `014CCAA0` contract that `startup_grid_sampled` relies on (r23-p7).

Original ELF only (default `_decomp/ps5-retail/eboot.elf`, or argv[1]). Verifies the bytes the Rust owner
assumes: aux layout and vtable, the in-place range clamp before the cut, the `call 014CA270` cut window
(shared with `attach_ps5_row180_c08_post`), the failure arm that releases the aux, and the install
dependencies (the 014CCBB9 cut is installed by the C08 post installer; this change adds no installer).

    py -3.12 tools/title-startup/tests/prim/test_ps5_grid_sampled_static.py [eboot.elf]
"""

import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
ELF = sys.argv[1] if len(sys.argv) > 1 else str(ROOT / "_decomp/ps5-retail/eboot.elf")

f = Path(ELF).read_bytes()
po = struct.unpack_from("<Q", f, 0x20)[0]
n = struct.unpack_from("<H", f, 0x38)[0]
loads = []
for i in range(n):
    t, _fl, off, va, _pa, fs, _ms, _al = struct.unpack_from("<IIQQQQQQ", f, po + i * 56)
    if t == 1:
        loads.append((va, fs, off))


def rd(va, size):
    for v, fs, off in loads:
        if v <= va < v + fs:
            return f[off + va - v : off + va - v + size]
    raise ValueError(hex(va))


def expect(va, hexbytes, what):
    got = rd(va, len(hexbytes) // 2)
    assert got == bytes.fromhex(hexbytes), f"{what} at {va:#x}: {got.hex()} != {hexbytes}"


expect(0x014CCAA0, "554889e541574156415453", "prologue push rbp..rbx")
expect(0x014CCAAB, "4989d7" + "4889f3" + "4989fe", "r15=rdx(prior) rbx=rsi(range) r14=rdi(root)")
expect(0x014CCB21, "6641c747101402", "aux +0x10 word 0x214")
expect(0x014CCB42, "41c6471014", "aux +0x10 byte = 0x14 (type)")
expect(0x014CCB3E, "4d897708", "aux +8 = root (mov [r15+8], r14)")
# vtable: lea rcx,[rip+0x8ecc2c5] at 014CCB14 -> 0A398DE0
rel = struct.unpack_from("<i", rd(0x014CCB14, 7), 3)[0]
assert 0x014CCB14 + 7 + rel == 0x0A398DE0, hex(0x014CCB14 + 7 + rel)
# range clamp stores the clamped count back to the caller's record before the cut
expect(0x014CCB9E, "894304", "mov [rbx+4], eax (clamped count)")
# cut window and its failure arm
expect(0x014CCBB9, "e8b2d6ffff", "call 014CA270 (cut window of attach_ps5_row180_c08_post)")
expect(0x014CCBBE, "84c00f8401010000", "test al,al; je 014CCCC7")
expect(0x014CCCC7, "498b074c89ff", "failure arm: release aux, return null")
# the call target is the validation + pool pop
target = 0x014CCBB9 + 5 + struct.unpack_from("<i", rd(0x014CCBBA, 4))[0]
assert target == 0x014CA270, hex(target)
# the pool-empty assertion stays reachable on a stock replay
expect(0x014CA5DB, "cd41", "INT 41 pool-empty assertion")
# 014CCAA0's prior arm resets the reused aux through 01BCBAB0 (jne 014CCC9C -> call 01BCBAB0)
expect(0x014CCC9C, "4c89ffe8", "prior arm: mov rdi, r15; call ...")
t2 = 0x014CCCA4 + struct.unpack_from("<i", rd(0x014CCCA0, 4))[0]
assert t2 == 0x01BCBAB0, hex(t2)
print("ok: 014CCAA0 sampled alias contract bytes verified")
