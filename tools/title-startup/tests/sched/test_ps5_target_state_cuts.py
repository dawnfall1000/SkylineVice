"""GPU-free bc-targets entry/thunk regression against real ELF/baseline/staged PE.
Run attach_ps5_arena.py first, then this script --staged <attached.exe>.
"""
import argparse
import struct
import sys
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes
from installers.sched.attach_ps5_target_state_cuts import CUTS
from installers.symbols import sym


def verify(elf, stock, staged):
    for symbol, original, export, lea_hex in CUTS:
        entry = sym(symbol)
        original = bytes.fromhex(original)
        assert elf_bytes(elf, entry, len(original)) == original, f"ELF {entry:08X}"
        assert pe_bytes(stock, entry + 0x10000, len(original)) == original, f"baseline {entry:08X}"
        head = pe_bytes(staged, entry + 0x10000, len(original))
        assert head[0] == 0xE9
        assert head[5:] == b"\x90" * (len(original) - 5)
        thunk = entry + 0x10000 + 5 + struct.unpack_from("<i", head, 1)[0]
        code = pe_bytes(staged, thunk, 29)
        assert code[:3] == bytes.fromhex(lea_hex), "image argument register"
        assert thunk + 7 + struct.unpack_from("<i", code, 3)[0] == 0, "image base"
        assert code[7:11] == bytes.fromhex("4883ec08"), "SysV call alignment"
        assert code[11:13] == bytes.fromhex("ff15")
        slot = thunk + 17 + struct.unpack_from("<i", code, 13)[0]
        assert slot == import_slot(staged, export), export
        assert code[17:] == bytes.fromhex("4883c40883f80275020f0bc3"), "checked refusal and RET"
        print(f"{entry:08X} ELF/baseline bytes match; entry -> aligned checked {export.decode()}; no TLS shim")
    # The previously lowered UI arms stay retargeted; W1 does not overwrite their windows.
    for site in (0x018E47ED, 0x018E488A, 0x052521D5, 0x05210B5D):
        assert pe_bytes(staged, site + 0x10000, 5) != pe_bytes(stock, site + 0x10000, 5), f"UI precedence {site:08X}"
    print("4 existing pop call-site arms retain precedence")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock-pe", type=Path, default=Path("D:/SkylineVice/target/ps5-boot-current/retail.exe"))
    parser.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.stock_pe.read_bytes(), args.staged.read_bytes())


if __name__ == "__main__":
    main()
