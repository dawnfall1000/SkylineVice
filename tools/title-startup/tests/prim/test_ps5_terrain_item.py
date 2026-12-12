"""Check both terrain callers, the four semantic cuts and stock replays."""

import argparse
from pathlib import Path
import struct
import sys

import capstone

START = Path(__file__).resolve().parents[2]
ROOT = START.parents[1]
sys.path[:0] = [str(START), str(START / "tests/post")]
from installers.prim.attach_ps5_terrain_item import ANCHORS, WINDOWS, item_thunk
from installers.prim.attach_ps5_txd_views import _SAVE, _RESTORE
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes

PE = 0x10000
CALLERS = (
    (0x0091FFDC, "e8bf0c00004885c00f84030400004889c7e8eee8ffff"),
    (0x028ACE28, "e8733e07fe4885c0740a4889c7e8a61a07feeb0731ffe85d2307fe"),
)


def rip(ins):
    return ins.address + ins.size + struct.unpack("<i", ins.bytes[-4:])[0]


def verify(staged, stock, elf):
    for va, text, *_ in (*ANCHORS, *CALLERS, *WINDOWS):
        raw = bytes.fromhex(text)
        assert elf_bytes(elf, va, len(raw)) == raw, hex(va)
        assert pe_bytes(stock, va + PE, len(raw)) == raw, hex(va)
        if (va, text) in (*ANCHORS, *CALLERS):
            assert pe_bytes(staged, va + PE, len(raw)) == raw, hex(va)

    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    iat = import_slot(staged, b"skylinevice_terrain_item_bind")
    assert [w[2] for w in WINDOWS] == [0, 0, 1, 2]
    for window in WINDOWS:
        va, _, section, continuation = window
        site = va + PE
        jump = pe_bytes(staged, site, 7)
        assert jump[0] == 0xe9 and jump[5:] == b"\x90\x90", hex(va)
        base = site + 5 + struct.unpack_from("<i", jump, 1)[0]
        expected = item_thunk(base, iat, *window)
        code = pe_bytes(staged, base, len(expected))
        assert code == expected and code.startswith(_SAVE)
        ops = list(md.disasm(code, base))
        call, = [op for op in ops if op.mnemonic == "call"]
        assert call.bytes[:2] == b"\xff\x15" and rip(call) == iat
        i = ops.index(call)
        assert ops[i - 4].op_str == "rsi, rbx"
        assert ops[i - 3].op_str == f"edx, {section}"
        assert ops[i - 2].bytes[:3] == b"\x48\x8d\x3d" and rip(ops[i - 2]) == 0
        cmp, reject, handled = ops[i+1:i+4]
        assert cmp.op_str == "eax, 1" and reject.mnemonic == "ja" and handled.mnemonic == "je"
        replay = handled.address + handled.size - base
        for offset in (replay, rip(handled) - base, rip(reject) - base):
            assert code[offset:].startswith(_RESTORE)
        load, back = list(md.disasm(code[replay+len(_RESTORE):], base+replay+len(_RESTORE), count=2))
        assert load.bytes[:3] == b"\x0f\xb7\x05" and rip(load) == PE + 0xC36C29A + 2 * section
        assert back.mnemonic == "jmp" and rip(back) == site + 7
        native, = [op for op in ops if op.address == rip(handled) + len(_RESTORE)]
        assert native.mnemonic == "jmp" and rip(native) == PE + continuation
        assert ops[-1].address == rip(reject) + len(_RESTORE) and ops[-1].mnemonic == "ud2"


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--staged", required=True, type=Path)
    ap.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    ap.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = ap.parse_args()
    verify(args.staged.read_bytes(), args.stock_pe.read_bytes(), args.elf.read_bytes())
    print("Verified both terrain callers, four semantic windows, native exits and stock replays")
