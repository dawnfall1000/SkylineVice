"""Check the main-view water operation against the original ELF and a staged PE.

Run with py -3.12 -B tools/title-startup/tests/sched/test_ps5_main_view_water.py
--staged target/world66w-stage/retail.exe. Static evidence only. The native
main-view job owns the walk and does not execute this body directly.
"""
import argparse
import struct
import sys
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, pe_bytes  # noqa: E402

DELTA = 0x10000
VTABLE = 0x0A34E100


def verify(elf, staged):
    def stock(va, expected):
        assert elf_bytes(elf, va, len(expected)) == expected, f"ELF {va:08X}"
        assert pe_bytes(staged, va + DELTA, len(expected)) == expected, f"stage {va:08X}"

    def relative(va, opcode, target, suffix=b""):
        size = len(opcode) + 4 + len(suffix)
        stock(va, opcode + struct.pack("<i", target - va - size) + suffix)

    # The preceding conditional joins at the subpass call.
    stock(0x0369E9DD, b"\x74\x35")
    stock(0x0369E9F0, b"\x73\x22")
    for va, target in [
        (0x0369EA14, 0x06511AC0), (0x06489390, 0x062D5EE0),
        (0x06511B9D, 0x00227B60), (0x06511BC6, 0x0120ACB0),
        (0x06511BF8, 0x01202760), (0x06511C1B, 0x01202760),
    ]:
        relative(va, b"\xe8", target)
    stock(0x06511BBA, bytes.fromhex("be18000000"))
    for entry in (0x0120ACB0, 0x01202760):
        assert pe_bytes(staged, entry + DELTA, 1) == b"\xe9", f"missing shared cut {entry:08X}"

    # The caller and prefix join the declaration service. The callback
    # consumes the same rotating shell as the resource declaration.
    relative(0x0369EA0F, b"\xe8", 0x0023F890)
    relative(0x00227B7E, bytes.fromhex("4c8b35"), 0x0DC90B28)
    relative(0x0616FA42, bytes.fromhex("4c8b35"), 0x0DC90B28)
    stock(0x0120AD30, bytes.fromhex("42ff14e8"))
    relative(0x0120AF18, b"\xe8", 0x0120A6B0)
    relative(0x0648FB54, b"\xe8", 0x0616FA20)
    stock(0x0648FB59, bytes.fromhex("b0015dc3"))
    relative(0x0616FAA6, bytes.fromhex("0fb705"), 0x0B3BDCDA)
    stock(0x0616FAC7, bytes.fromhex("4a898cf340550000"))

    # Static object, vptr store, publication and the two early exits.
    relative(0x064892E0, bytes.fromhex("488d3d"), 0x0BF63EE0)
    relative(0x062D5EE7, bytes.fromhex("488d05"), VTABLE)
    stock(0x062D5F02, bytes.fromhex("488907"))
    relative(0x0650D30C, bytes.fromhex("488d1d"), 0x0BF63EE0)
    relative(0x0650D352, bytes.fromhex("48891d"), 0x0BF68970)
    relative(0x06511C4F, b"\x80\x3d", 0x0BF5F4DC, b"\x01")
    relative(0x06511C56, b"\x0f\x85", 0x06514478)
    relative(0x06511C5C, b"\xf6\x05", 0x0BF5F4DE, b"\x01")
    relative(0x06511C63, b"\x0f\x84", 0x06514478)
    stock(0x06511C3D, bytes.fromhex("ff5060"))
    stock(0x06514466, bytes.fromhex("ff5068"))
    stock(0x000012D0, b"\xc3")

    # The original table is zero-filled before ELF relative relocations.
    # Derive the mapped text base from the PE header and its ELF bias.
    nt = struct.unpack_from("<I", staged, 0x3C)[0]
    image_base = struct.unpack_from("<Q", staged, nt + 24 + 24)[0]
    row24 = 0x09ED2AE0 + 24 * 8
    assert struct.pack("<QQq", row24, 8, 0x0648FB50) in elf
    assert int.from_bytes(pe_bytes(staged, row24 + DELTA, 8), "little") == image_base + DELTA + 0x0648FB50
    for slot, target in [(0x50, 0x062D79C0), (0x60, 0x12D0), (0x68, 0x12D0),
                         (0x88, 0x062D9FD0), (0x90, 0x062DC700)]:
        address = VTABLE + slot
        assert struct.pack("<QQq", address, 8, target) in elf, f"ELF relocation {address:08X}"
        actual = int.from_bytes(pe_bytes(staged, address + DELTA, 8), "little")
        assert actual == image_base + DELTA + target, f"staged vtable {address:08X} -> {actual:x}"


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    parser.add_argument("--staged", type=Path, required=True)
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.staged.read_bytes())
    print("Verified row 10 prefix, row 24 callback, water gates, object publication and five virtual targets")
