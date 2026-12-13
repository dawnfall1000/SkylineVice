"""Verify the staged 0093C1CC selection, stock branch and CPU continuations."""

import argparse
from pathlib import Path
import struct
import sys

import capstone

START = Path(__file__).resolve().parents[2]
ROOT = START.parents[1]
sys.path[:0] = [str(START), str(START / "tests/post")]
from installers.sched.attach_ps5_top_down import ANCHORS, ORIGINAL, SITE, top_down_thunk
from installers.prim.attach_ps5_txd_views import _SAVE, _RESTORE
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes

PE = 0x10000


def rel(op):
    return op.address + op.size + struct.unpack("<i", op.bytes[-4:])[0]


def verify(staged, stock, elf):
    for va, text in ((SITE, ORIGINAL), *ANCHORS):
        raw = bytes.fromhex(text)
        assert elf_bytes(elf, va, len(raw)) == raw, hex(va)
        assert pe_bytes(stock, va + PE, len(raw)) == raw, hex(va)
        if va != SITE:
            assert pe_bytes(staged, va + PE, len(raw)) == raw, hex(va)
    site = 0x0093C1CC + PE
    jump = pe_bytes(staged, site, 9)
    assert jump[0] == 0xe9 and jump[5:] == b"\x90" * 4
    base = site + 5 + struct.unpack_from("<i", jump, 1)[0]
    iat = import_slot(staged, b"skylinevice_top_down_pair")
    expected = top_down_thunk(base, iat)
    code = pe_bytes(staged, base, len(expected))
    assert code == expected and code.startswith(_SAVE)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    ops = list(md.disasm(code, base))
    call, = [op for op in ops if op.mnemonic == "call"]
    assert call.bytes[:2] == b"\xff\x15" and rel(call) == iat
    i = ops.index(call)
    clear, test, choose, image, upper = ops[i-5:i]
    assert clear.address == base + len(_SAVE)
    assert (clear.mnemonic, clear.op_str) == ("xor", "esi, esi")
    assert (test.mnemonic, test.op_str) == ("test", "dil, cl")
    assert (choose.mnemonic, choose.op_str) == ("cmovne", "rsi, rax")
    assert image.bytes[:3] == b"\x48\x8d\x3d" and rel(image) == 0
    assert upper.mnemonic == "vzeroupper"
    cmp, reject, live, zero, default = ops[i+1:i+6]
    assert (cmp.mnemonic, cmp.op_str) == ("cmp", "eax, 2")
    assert reject.mnemonic == "ja" and live.mnemonic == "je"
    assert (zero.mnemonic, zero.op_str) == ("test", "eax, eax")
    assert default.mnemonic == "jne"
    fall = default.address + default.size
    for address in (fall, rel(default), rel(live), rel(reject)):
        assert code[address-base:].startswith(_RESTORE)
    replay = fall + len(_RESTORE)
    original, taken, back = list(md.disasm(code[replay-base:], replay, count=3))
    assert original.bytes == bytes.fromhex("4084cf")
    assert taken.mnemonic == "jne" and rel(taken) == PE + 0x0093CE02
    assert back.mnemonic == "jmp" and rel(back) == PE + 0x0093C1D5
    for branch, target in ((default, 0x0093CDEB), (live, 0x0093CE3A)):
        resume, = [op for op in ops if op.address == rel(branch) + len(_RESTORE)]
        assert resume.mnemonic == "jmp" and rel(resume) == PE + target
    assert ops[-1].address == rel(reject) + len(_RESTORE) and ops[-1].mnemonic == "ud2"


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--staged", required=True, type=Path)
    ap.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    ap.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = ap.parse_args()
    verify(args.staged.read_bytes(), args.stock_pe.read_bytes(), args.elf.read_bytes())
    print("Verified top-down texture selection, stock replay and both CPU continuations")
