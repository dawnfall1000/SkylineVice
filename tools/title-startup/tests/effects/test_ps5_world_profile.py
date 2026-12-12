"""Verify the staged 00329E30 SysV registrar bridge against the retail ELF."""
import argparse
import os
from pathlib import Path
import sys

import capstone
from capstone import x86_const as x86
import pefile

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from installers.symbols import pe_sym
from tests.prim.test_ps5_prim_agcdirect import observations


def verify(staged, elf):
    hook = pe_sym("LookupOrRegisterRetailTechniqueGroup")
    assert hook == 0x00329E30 + 0x10000
    stock, = observations(elf, True, [(0x00329E30, 15)])
    entry = stock[:10]
    assert entry == bytes.fromhex("55415741564155415453")
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True

    def direct(ins):
        assert ins.mnemonic == "jmp" and ins.bytes[0] == 0xE9 and ins.size == 5
        assert ins.operands[0].type == x86.X86_OP_IMM
        return ins.operands[0].imm

    def rip(ins):
        operand = ins.operands[-1]
        assert operand.type == x86.X86_OP_MEM
        assert operand.mem.base == x86.X86_REG_RIP and not operand.mem.index
        return ins.address + ins.size + operand.mem.disp

    with pefile.PE(str(staged), fast_load=True) as pe:
        pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]])
        slots = [
            item.address - pe.OPTIONAL_HEADER.ImageBase
            for dll in pe.DIRECTORY_ENTRY_IMPORT if dll.dll.lower() == b"skylinevice_arena.dll"
            for item in dll.imports if item.name == b"skylinevice_register_world_profile"
        ]
        assert len(slots) == 1, slots
        patch = pe.get_data(hook, len(stock))
        assert patch[5:10] == b"\x90" * 5 and patch[10:] == stock[10:]
        thunk = direct(next(md.disasm(patch, hook)))
        assert pe.get_section_by_rva(thunk).Name.rstrip(b"\0") == b".svtext"

        # Only the two argument LEAs and a tail jump precede the gateway.
        # Neither EDI nor the caller's stack can be disturbed by this sequence.
        image, gateway, tail = md.disasm(pe.get_data(thunk, 20), thunk)
        for ins, reg in [(image, x86.X86_REG_RSI), (gateway, x86.X86_REG_RDX)]:
            assert ins.mnemonic == "lea" and ins.size == 7
            assert ins.operands[0].reg == reg
        assert rip(image) == 0
        assert tail.mnemonic == "jmp" and tail.size == 6 and tail.bytes[:2] == b"\xff\x25"
        assert rip(tail) == slots[0]
        replay = rip(gateway)
        assert replay == tail.address + tail.size == thunk + 20
        body = pe.get_data(replay, 15)
        assert body[:10] == entry
        pushes = [(i.mnemonic, i.op_str) for i in md.disasm(body[:10], replay)]
        assert pushes == [("push", r) for r in ("rbp", "r15", "r14", "r13", "r12", "rbx")]
        assert direct(next(md.disasm(body[10:], replay + 10))) == hook + 10
        print(f"00329E30 registrar thunk={thunk:#x} gateway={replay:#x} IAT={slots[0]:#x} verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", required=True, type=Path)
    parser.add_argument("--elf", type=Path, default=Path(os.environ.get("SKYLINEVICE_FIXTURE_ROOT", ROOT))
                        / "_decomp/ps5-retail/eboot.elf")
    args = parser.parse_args()
    verify(args.staged, args.elf)
