"""Check real ELF/PE windows and SysV entry/call/tail/return with Unicorn."""

import argparse
from pathlib import Path
import struct
import sys

from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_64, Uc
from unicorn import x86_const as x

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT / "tools/title-startup"), str(ROOT / "tools/title-startup/tests/post")]
from installers.sched.attach_ps5_resource_access import CUTS, PE_BIAS, PROLOGUE
from installers.symbols import sym
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes


def run_thunk(head, code, site, thunk, slot, tail, status):
    image = 0x900000000
    caller = image + 0x18000
    stub = caller + 0x100
    stack = 0x70000000
    rsp = stack + 0x800 - (8 if tail else 0)
    uc = Uc(UC_ARCH_X86, UC_MODE_64)
    for page in {caller, (image + site) & ~0xFFF, (image + thunk) & ~0xFFF, (image + slot) & ~0xFFF, stack}:
        uc.mem_map(page, 0x1000)
    uc.mem_write(image + site, head)
    uc.mem_write(image + thunk, code)
    uc.mem_write(image + slot, struct.pack("<Q", stub))
    uc.mem_write(stub, b"\xc3")
    uc.mem_write(caller, bytes([0xE9 if tail else 0xE8]) + struct.pack("<i", image + site - (caller + 5)))
    uc.mem_write(caller + 5, b"\x90")
    if tail:
        uc.mem_write(rsp, struct.pack("<Q", caller + 5))
    uc.reg_write(x.UC_X86_REG_RSP, rsp)
    preserved = (x.UC_X86_REG_RBX, x.UC_X86_REG_RBP, x.UC_X86_REG_R12,
                 x.UC_X86_REG_R13, x.UC_X86_REG_R14, x.UC_X86_REG_R15)
    args = (x.UC_X86_REG_RSI, x.UC_X86_REG_RDX, x.UC_X86_REG_RCX, x.UC_X86_REG_R8)
    for i, reg in enumerate(preserved + args):
        uc.reg_write(reg, 0xFEDCBA9876543200 + i)
    uc.reg_write(x.UC_X86_REG_RDI, 0xBADBAD)  # intentionally unmapped legacy context
    hits = []

    def witness(cpu, address, size, data):
        if address == stub:
            hits.append("host")
            assert cpu.reg_read(x.UC_X86_REG_RSP) % 16 == 8
            assert cpu.reg_read(x.UC_X86_REG_RDI) == image
            for i, reg in enumerate(args, len(preserved)):
                assert cpu.reg_read(reg) == 0xFEDCBA9876543200 + i
            cpu.reg_write(x.UC_X86_REG_RAX, status)
        elif address == caller + 5 or address == image + thunk + len(code) - 2:
            hits.append("return" if address == caller + 5 else "stop")
            assert cpu.reg_read(x.UC_X86_REG_RAX) == status
            assert cpu.reg_read(x.UC_X86_REG_RSP) == stack + (0x800 if status == 0 else 0x7F8)
            for i, reg in enumerate(preserved):
                assert cpu.reg_read(reg) == 0xFEDCBA9876543200 + i
            cpu.emu_stop()

    uc.hook_add(UC_HOOK_CODE, witness)
    uc.emu_start(caller, caller + 0x80, count=20)
    assert hits == ["host", "stop" if status else "return"], hits


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock", type=Path, default=Path("D:/SkylineVice/target/ps5-boot-current/retail.exe"))
    parser.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    args = parser.parse_args()
    elf, stock, staged = (path.read_bytes() for path in (args.elf, args.stock, args.staged))
    original = bytes.fromhex(PROLOGUE)
    for symbol, export in CUTS:
        va = sym(symbol)
        site = va + PE_BIAS
        assert elf_bytes(elf, va, 6) == pe_bytes(stock, site, 6) == original
        head = pe_bytes(staged, site, 6)
        assert head[0] == 0xE9 and head[5] == 0x90
        thunk = site + 5 + struct.unpack_from("<i", head, 1)[0]
        code = pe_bytes(staged, thunk, 28)
        slot = import_slot(staged, export)
        assert code[17:] == bytes.fromhex("4883c40885c07501c30f0b")
        for tail in (False, True):
            for status in (0, 2):
                run_thunk(head, code, site, thunk, slot, tail, status)
        print(f"{va:08X}: ELF and baseline match; staged call/tail ABI and success/stop verified")


if __name__ == "__main__":
    main()
