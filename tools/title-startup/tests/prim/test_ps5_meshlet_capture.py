"""Check 00312A10 capture windows and the unchanged stock profile branch."""

import argparse
from pathlib import Path
import struct
import sys

import capstone

START = Path(__file__).resolve().parents[2]
ROOT = START.parents[1]
sys.path[:0] = [str(START), str(START / "tests/post")]
from installers.prim.attach_ps5_meshlet_capture import SETUP, BLOCK, ANCHORS, capture_thunk
from installers.prim.attach_ps5_txd_views import _SAVE, _RESTORE
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes

PE = 0x10000


def rel(op):
    return op.address + op.size + struct.unpack("<i", op.bytes[-4:])[0]


def verify(staged, stock, elf):
    for va, text, *_ in (SETUP, BLOCK, *ANCHORS):
        raw = bytes.fromhex(text)
        assert elf_bytes(elf, va, len(raw)) == raw, hex(va)
        assert pe_bytes(stock, va + PE, len(raw)) == raw, hex(va)
        if (va, text) in ANCHORS:
            assert pe_bytes(staged, va + PE, len(raw)) == raw, hex(va)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    iat = import_slot(staged, b"skylinevice_meshlet_capture")
    for window, args, resume in ((SETUP, "4889c6", 0x31308F), (BLOCK, "31f6", 0x31384E)):
        va, original, _ = window
        site = va + PE
        size = len(bytes.fromhex(original))
        jump = pe_bytes(staged, site, size)
        assert jump[0] == 0xe9 and jump[5:] == b"\x90" * (size - 5)
        base = site + 5 + struct.unpack_from("<i", jump, 1)[0]
        expected = capture_thunk(base, iat, window)
        code = pe_bytes(staged, base, len(expected))
        assert code == expected and code.startswith(_SAVE + bytes.fromhex(args + "4889ea89d94589f0"))
        ops = list(md.disasm(code, base))
        call, = [op for op in ops if op.mnemonic == "call"]
        assert call.bytes[:2] == b"\xff\x15" and rel(call) == iat
        i = ops.index(call)
        assert ops[i - 2].bytes[:3] == b"\x48\x8d\x3d" and rel(ops[i - 2]) == 0
        cmp, reject, handled = ops[i+1:i+4]
        assert cmp.op_str == "eax, 1" and reject.mnemonic == "ja" and handled.mnemonic == "je"
        fall = handled.address + handled.size
        for address in (fall, rel(handled), rel(reject)):
            assert code[address-base:].startswith(_RESTORE)
        replay = fall + len(_RESTORE)
        original_op, back = list(md.disasm(code[replay-base:], replay, count=2))
        if window == SETUP:
            assert original_op.bytes[:3] == b"\x48\x83\x3d" and original_op.bytes[-1] == 0
            assert replay + 8 + struct.unpack_from("<i", original_op.bytes, 3)[0] == PE + 0xA3E9CC0
        else:
            assert original_op.bytes == bytes.fromhex("8d8300c4d344")
        assert back.mnemonic == "jmp" and rel(back) == site + size
        native, = [op for op in ops if op.address == rel(handled) + len(_RESTORE)]
        if window == BLOCK:
            assert native.bytes == bytes.fromhex("448b75b0")
            native = ops[ops.index(native) + 1]
        assert native.mnemonic == "jmp" and rel(native) == PE + resume
        assert ops[-1].address == rel(reject) + len(_RESTORE) and ops[-1].mnemonic == "ud2"


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--staged", required=True, type=Path)
    ap.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    ap.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = ap.parse_args()
    verify(args.staged.read_bytes(), args.stock_pe.read_bytes(), args.elf.read_bytes())
    print("Verified meshlet capture, original selector, counter loop and both stock replays")
