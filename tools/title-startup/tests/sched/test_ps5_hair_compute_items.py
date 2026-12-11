"""GPU-free bc-hair compute-item entry regression against the real ELF/baseline/staged PE.

usage: py -3.12 -B test_ps5_hair_compute_items.py --staged <armed.exe>
"""
import argparse
import struct
import sys
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes
from installers.sched.attach_ps5_hair_compute_items import (
    ENTRY, EXPORTS, LIGHT, REGION, REGION_END, REGION_END_BYTES, REGION_ORIGINAL, SCALAR)
from installers.symbols import sym

SHIFT = 0x10000


def jump_target(staged, va, length):
    head = pe_bytes(staged, va + SHIFT, length)
    assert head[0] == 0xE9, f"{va:08X}: no jmp"
    assert head[5:] == b"\x90" * (length - 5), f"{va:08X}: window padding"
    return va + SHIFT + 5 + struct.unpack_from("<i", head, 1)[0]


def rel32(staged, at, code, offset):
    return at + offset + 4 + struct.unpack_from("<i", code, offset)[0]


def verify(elf, stock, staged):
    for symbol, original, export, lea in LIGHT:
        va, original = sym(symbol), bytes.fromhex(original)
        assert elf_bytes(elf, va, len(original)) == original, f"ELF {va:08X}"
        assert pe_bytes(stock, va + SHIFT, len(original)) == original, f"baseline {va:08X}"
        thunk = jump_target(staged, va, len(original))
        code = pe_bytes(staged, thunk, 29)
        assert code[:3] == bytes.fromhex(lea), "image argument register"
        assert rel32(staged, thunk, code, 3) == 0, "image base"
        assert code[7:11] == bytes.fromhex("4883ec08") and code[11:13] == bytes.fromhex("ff15")
        assert rel32(staged, thunk, code, 13) == import_slot(staged, export), export
        assert code[17:] == bytes.fromhex("4883c40883f80275020f0bc3"), "checked UD2 and RET"
        print(f"{va:08X} entry -> {export.decode()} (light thunk, no TLS shim)")
    for symbol in SCALAR:
        va = sym(symbol)
        assert elf_bytes(elf, va, 6) == bytes.fromhex(ENTRY) == pe_bytes(stock, va + SHIFT, 6)
        thunk = jump_target(staged, va, 6)
        code = pe_bytes(staged, thunk, 0x400)
        slot = import_slot(staged, EXPORTS[3])
        at = [i for i in range(len(code) - 6) if code[i:i + 2] == b"\xff\x15" and rel32(staged, thunk, code, i + 2) == slot]
        assert at, f"{va:08X}: scalar export call"
        assert bytes.fromhex(ENTRY) + b"\xe9" in code, "live-context stock replay"
        i = code.index(bytes.fromhex(ENTRY) + b"\xe9") + 6
        assert rel32(staged, thunk, code, i + 1) == va + SHIFT + 6, "replay resumes after the window"
        print(f"{va:08X} scalar entry -> {EXPORTS[3].decode()}; live ctx replays stock")
    va = sym(REGION)
    assert elf_bytes(elf, va, 8) == bytes.fromhex(REGION_ORIGINAL) == pe_bytes(stock, va + SHIFT, 8)
    assert elf_bytes(elf, sym(REGION_END), 8) == bytes.fromhex(REGION_END_BYTES)
    thunk = jump_target(staged, va, 8)
    code = pe_bytes(staged, thunk, 0x500)
    assert bytes.fromhex("4d85ff") in code and bytes.fromhex("4889df4c89f6488d15") in code, "r15 test, rdi=rbx, rsi=r14, rdx=image"
    slot = import_slot(staged, EXPORTS[4])
    assert any(code[i:i + 2] == b"\xff\x15" and rel32(staged, thunk, code, i + 2) == slot for i in range(len(code) - 6)), "region export call"
    end = sym(REGION_END) + SHIFT
    jumps = [rel32(staged, thunk, code, i + 1) for i in range(len(code) - 5) if code[i] == 0xE9]
    assert end in jumps and va + SHIFT + 8 in jumps, "native resume and stock replay resume"
    assert bytes.fromhex(REGION_ORIGINAL) + b"\xe9" in code, "stock window replay"
    print(f"{va:08X} 02499A20 mip region -> {EXPORTS[4].decode()}; resumes at {sym(REGION_END):08X}; live ctx replays stock")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock-pe", type=Path, default=Path("D:/SkylineVice/target/ps5-boot-current/retail.exe"))
    parser.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.stock_pe.read_bytes(), args.staged.read_bytes())
    print("ok")


if __name__ == "__main__":
    main()
