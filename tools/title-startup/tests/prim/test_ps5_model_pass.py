"""Check staged 0009B250 and 00301320 material steps against the retail ELF and PE.

py -3.12 tools/title-startup/tests/prim/test_ps5_model_pass.py --staged <retail.exe>
"""

import argparse
import struct
import sys
from pathlib import Path

import capstone

START = Path(__file__).resolve().parents[2]
ROOT = START.parents[1]
sys.path[:0] = [str(START), str(START / "tests/post")]
from installers.prim.attach_ps5_world_material import model_step_thunk  # noqa: E402
from installers.prim.attach_ps5_txd_views import _SAVE, _RESTORE  # noqa: E402
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes  # noqa: E402

PE = 0x10000
EXPORT = b"skylinevice_model_material_step"
STEPS = (
    (0x09B44A, "498b8e680c0000", 0x09BB00, "4489bd98fdffff"),
    (0x09BB48, "488b9088f5ffff", 0x0A4C84, "4c899d28feffff"),
    (0x0A4CDF, "4584e40f8427140000", 0x0A615D, ""),
    (0x301545, "498b8e680c0000", 0x301AD0, "4489bc2424010000"),
    (0x301C5F, "488b9088f5ffff", 0x3059F1, "4c895c2430"),
    (0x305A50, "4584c00f84ca090000", 0x30646F, ""),
)
# FS:0 loads may have converter stubs. Check the first consumer after each.
ANCHORS = (
    (0x09B451, "be0f090000498b96780c0000"),
    (0x09B4FD, "4489bd98fdffff"),
    (0x09BB00, "48833d50612e0e00488b8d88fdffff"),
    (0x09BB4F, "4c899d28feffff498b4b38"),
    (0x0A1B69, "48c78080f5ffff"),
    (0x0A4C8D, "80b890f5ffff00"),
    (0x0A4CD3, "e8089322004c8b9d28feffff"),
    (0x0A4CE8, "48833dd04f340a004d8b7340"),
    (0x0A610F, "48833da93b340a00"),
    (0x0A615D, "48833d5b3b340a00"),
    (0x301359, "4889942430010000488b420848898c2438010000"),
    (0x30154C, "be0f090000498b96780c0000"),
    (0x3015F8, "4489bc2424010000"),
    (0x301AD0, "488b84243001000041bc100a0000"),
    (0x301C66, "4c895c2430498b4b38"),
    (0x3057F9, "48c78080f5ffff00000000"),
    (0x305804, "48833db4440e0a00448bbc2424010000"),
    (0x3059FA, "80b890f5ffff00"),
    (0x305A43, "e89885fcff4c8b5c24304189d8"),
    (0x305A59, "48833d5f420e0a004d8b7340"),
    (0x306423, "48833d95380e0a00"),
    (0x30646F, "48833d49380e0a00"),
)


def target(ins):
    return int(ins.op_str, 0)


def verify(staged, stock, elf):
    def original(va, raw):
        assert elf_bytes(elf, va, len(raw)) == raw, f"ELF {va:x}"
        assert pe_bytes(stock, va + PE, len(raw)) == raw, f"stock {va:x}"

    for va, text in ANCHORS:
        raw = bytes.fromhex(text)
        original(va, raw)
        assert pe_bytes(staged, va + PE, len(raw)) == raw, f"anchor {va:x}"

    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    iat = import_slot(staged, EXPORT)
    for phase, (va, text, handled, spill) in enumerate(STEPS):
        raw = bytes.fromhex(text)
        original(va, raw)
        site = va + PE
        jump = pe_bytes(staged, site, len(raw))
        assert jump[:1] == b"\xe9" and jump[5:] == b"\x90" * (len(raw) - 5)
        base = site + 5 + struct.unpack_from("<i", jump, 1)[0]
        expected = model_step_thunk(base, phase, iat)
        code = pe_bytes(staged, base, len(expected))
        assert code == expected and code.startswith(_SAVE), hex(va)
        ins = list(md.disasm(code, base))
        assert ins[-1].mnemonic == "ud2" and ins[-1].address + 2 == base + len(code)
        calls = [j for j, op in enumerate(ins) if op.mnemonic == "call"]
        assert len(calls) == 1
        j = calls[0]
        call = ins[j]
        assert call.bytes[:2] == b"\xff\x15"
        assert call.address + call.size + struct.unpack_from("<i", call.bytes, 2)[0] == iat
        frame = [("mov", "rcx, rbp")]
        if phase >= 3:
            # The guest RSP recovery depends on the red zone, ten pushes
            # and location of the saved unaligned stack pointer in _SAVE.
            assert code.startswith(bytes.fromhex(
                "488d6424809c505152565741504151415241534989e34883e4e04881ec20020000"
                "4c899c2400020000"
            ))
            frame = [("mov", "rcx, qword ptr [rsp + 0x200]"), ("lea", "rcx, [rcx + 0xd0]")]
        args = [
            ("mov", "rdx, rax"), *frame, ("mov", "r8, r13"),
            ("mov", "r9d, r15d"), ("mov", f"esi, {phase}"),
        ]
        assert [(op.mnemonic, op.op_str) for op in ins[j-2-len(args):j-2]] == args
        image = ins[j-2]
        assert image.bytes[:3] == b"\x48\x8d\x3d"
        assert image.address + 7 + struct.unpack_from("<i", image.bytes, 3)[0] == 0
        assert ins[j-1].mnemonic == "vzeroupper"
        assert bytes.fromhex("65488b042558000000") in code[:call.address-base]
        assert ins[j+1].op_str == "eax, eax" and ins[j+2].mnemonic == "je"
        stock_target = target(ins[j+2])
        by_pc = {op.address: op for op in ins}

        def restored(pc):
            assert code[pc-base:pc-base+len(_RESTORE)] == _RESTORE
            return pc + len(_RESTORE)

        def native(pc, dest):
            pc = restored(pc)
            if phase < 3:
                zero = by_pc[pc]
                assert zero.mnemonic == "vxorps" and zero.op_str == "xmm11, xmm11, xmm11"
                pc += zero.size
            if spill:
                assert by_pc[pc].bytes == bytes.fromhex(spill)
                pc += by_pc[pc].size
            assert by_pc[pc].mnemonic == "jmp" and target(by_pc[pc]) == PE + dest

        j += 3
        if phase in (1, 4):
            assert ins[j].op_str == "eax, 2" and ins[j+1].mnemonic == "je"
            native(target(ins[j+1]), 0x0A1B60 if phase == 1 else 0x3057F0)
            j += 2
        assert ins[j].op_str == "eax, 1" and ins[j+1].mnemonic == "jne"
        assert restored(target(ins[j+1])) == ins[-1].address
        native(ins[j+2].address, handled)
        replay = restored(stock_target)
        assert by_pc[replay].bytes == (raw[:3] if phase in (2, 5) else raw)
        after = replay + by_pc[replay].size
        if phase in (2, 5):
            branch = 0x0A610F if phase == 2 else 0x306423
            assert by_pc[after].mnemonic == "je" and target(by_pc[after]) == PE + branch
            after += by_pc[after].size
        assert by_pc[after].mnemonic == "jmp" and target(by_pc[after]) == site + len(raw)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--staged", required=True, type=Path)
    ap.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    ap.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = ap.parse_args()
    verify(args.staged.read_bytes(), args.stock_pe.read_bytes(), args.elf.read_bytes())
    print("Verified six model material thunks, stock replays and native continuations")
