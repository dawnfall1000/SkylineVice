"""r390: stock 0649AA30 creates the decoration manager's images through the shared factories.

The dedicated owner used to cut 0649ABB3 (CreateRetailDecorationColorMipFamilies) and 0649AD32
(CreateRetailDecorationDepthHiZFamilies) and skip both stock loops, leaving the manager's records
at +0xE8.. null. After attach both former cut windows must hold the ELF bytes and the whole body
0649AA30..0649AEE8 must be byte-identical to the baseline PE (which already carries the converter's
FS/TLS rewrites at 0649AA52 / 0649AA68, so it is not compared with the ELF there);
only 0649AEE8 (the loop exit's stack-guard load, reached solely by the jmp at 0649AEDF) jumps to a
thunk that calls skylinevice_publish_decoration_resources(image, rbx), replays the guard load to
the same slot and rejoins at 0649AEEF. Independent ELF literals below.

usage: py -3.12 tools/title-startup/tests/abi/test_ps5_decoration_images_stock.py [--stock-pe PE] [--elf ELF]
"""

import argparse
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
PE_DELTA = 0x10000

FUNCTION = 0x0649AA30
PUBLISH = 0x0649AEE8
# Former cut sites (ELF VA, stock bytes).
CUTS = (
    (0x0649ABB3, "8a93d0000000b10cc5f9efc0c5fa7f45"),  # mov dl, [rbx+0xD0]: colour loop
    (0x0649AD32, "41beb0050000be6005000041bf9c0000"),  # mov r14d, 0x5B0: depth/HiZ loop
)
# mov rax, [rip+0x3F4F0B9] -> slot___stack_chk_guard 0A3E9FA8
GUARD_LOAD = "488b05b9f0f403"
GUARD_SLOT = 0x0A3E9FA8


def elf_bytes(data, va, size):
    phoff, = struct.unpack_from("<Q", data, 0x20)
    ent, num = struct.unpack_from("<HH", data, 0x36)
    for i in range(num):
        t, _, off, v, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + ent * i)
        if t == 1 and v <= va < v + fs:
            return data[off + va - v:off + va - v + size]
    raise ValueError(hex(va))


def pe_bytes(data, rva, size):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count, = struct.unpack_from("<H", data, pe + 6)
    first = pe + 24 + struct.unpack_from("<H", data, pe + 20)[0]
    for i in range(count):
        vsize, va, rawsize, raw = struct.unpack_from("<IIII", data, first + 40 * i + 8)
        if va <= rva < va + max(vsize, rawsize):
            return data[raw + rva - va:raw + rva - va + size]
    raise ValueError(hex(rva))


def check_publish_thunk(staged):
    site = PUBLISH + PE_DELTA
    head = pe_bytes(staged, site, 7)
    assert head[0] == 0xE9 and head[5:] == b"\x90\x90", f"0649AEE8 not a jmp: {head.hex()}"
    thunk = site + 5 + struct.unpack_from("<i", head, 1)[0]
    # Prologue (flags, volatile GPRs, fxsave), ymm spill (16 x 10 bytes), mov rsi,rbx,
    # lea rdi,[image], call [iat], ymm restore, fxrstor/pops/popf, guard load, jmp.
    prefix = bytes.fromhex("9c505756525141504151415241534881ec00040000480fae0424")
    epilogue = bytes.fromhex("480fae0c244881c400040000415b415a41594158595a5e5f589d")
    size = len(prefix) + 160 + 3 + 7 + 6 + 160 + len(epilogue) + 7 + 5
    body = pe_bytes(staged, thunk, size)
    assert body.startswith(prefix), body[:32].hex()
    at = len(prefix) + 160
    assert body[at:at + 3] == bytes.fromhex("4889de"), "first argument is not the manager in RBX"
    lea = body[at + 3:at + 10]
    assert lea[:3] == bytes.fromhex("488d3d"), lea.hex()
    assert thunk + at + 10 + struct.unpack_from("<i", lea, 3)[0] == 0, "lea rdi does not load the image base"
    assert body[at + 10:at + 12] == b"\xff\x15", "no indirect call through the IAT"
    at += 16 + 160
    assert body[at:at + len(epilogue)] == epilogue, body[at:at + len(epilogue)].hex()
    at += len(epilogue)
    load = body[at:at + 7]
    assert load[:3] == bytes.fromhex("488b05"), load.hex()
    target = thunk + at + 7 + struct.unpack_from("<i", load, 3)[0]
    assert target == GUARD_SLOT + PE_DELTA, f"guard load replays {target:#x}"
    at += 7
    assert body[at] == 0xE9
    rejoin = thunk + at + 5 + struct.unpack_from("<i", body, at + 1)[0]
    assert rejoin == PUBLISH + 7 + PE_DELTA, f"rejoin {rejoin:#x}"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path,
                    default=Path(os.environ.get("SKYLINEVICE_BASELINE_PE", "D:/SkylineVice/target/ps5-boot-current/retail.exe")))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    for va, hexed in CUTS:
        want = bytes.fromhex(hexed)
        assert elf_bytes(elf, va, len(want)) == want, f"ELF {va:#x}"
    assert elf_bytes(elf, PUBLISH, 7) == bytes.fromhex(GUARD_LOAD)
    # 0649AEDF: jmp 0649AEE8, the loop exit.
    assert elf_bytes(elf, 0x0649AEDF, 2) == bytes.fromhex("eb07")
    for va, hexed in CUTS:
        want = bytes.fromhex(hexed)
        assert pe_bytes(stock, va + PE_DELTA, len(want)) == want, f"baseline PE {va:#x}"
    body = pe_bytes(stock, FUNCTION + PE_DELTA, PUBLISH - FUNCTION)
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "attached.exe"
        subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                        str(args.stock_pe), str(out)], check=True, cwd=ROOT)
        staged = out.read_bytes()
    got = pe_bytes(staged, FUNCTION + PE_DELTA, len(body))
    for i, (a, b) in enumerate(zip(got, body)):
        assert a == b, f"ELF {FUNCTION + i:#010x} patched after attach"
    for va, hexed in CUTS:
        want = bytes.fromhex(hexed)
        assert pe_bytes(staged, va + PE_DELTA, len(want)) == want, f"cut left at ELF {va:#x}"
    check_publish_thunk(staged)
    print("0649AA30 colour/depth/HiZ loops stock after attach; owner published at 0649AEE8")


if __name__ == "__main__":
    main()
