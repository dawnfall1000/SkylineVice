"""GPU-free t_4d7717fa regression: hair 06F684C0 / decal 03180380 null-context region cuts,
08542A00 and 00933580 entries, 025FEB2F dirty-arm thunk, against the real ELF, the baseline PE and
a staged (attached) PE. Every thunk is executed under Unicorn for its null and live arms (AVX spills
blanked: GPRs, flags and the stack are under test, YMM state is not).

usage: py -3.12 -B test_ps5_hair_region_cuts.py --staged <armed.exe>
"""
import argparse
import struct
import sys
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes
from installers.sched.attach_ps5_hair_region_cuts import (
    BIND, BINDS, BOUND_CMP, CPU_ARRAY_BIND, CPU_ARRAY_BIND_BYTES, CPU_ARRAY_BIND_RESUME, CPU_ARRAY_BIND_RET,
    DIRTY_ARM, DIRTY_ARM_BYTES, DIRTY_ARM_CONTINUE, DIRTY_ARM_REJOIN, DIRTY_ARM_SLOT, DISPATCH_CALL,
    DISPATCH_CALL_BYTES, DISPATCH_REJOIN, DISPATCH_TAIL, DISPATCH_TARGET, EXPORTS, FLAG_DECLARATIONS,
    FLAG_DECLARATIONS_BYTES, FRAME_BEGIN_CALL, FRAME_BEGIN_CALL_BYTES, SELECT_PASS, SELECTS, STORE_1,
    null_skip_sites)
from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
from unicorn.x86_const import (
    UC_X86_REG_EFLAGS, UC_X86_REG_R8, UC_X86_REG_R9, UC_X86_REG_R10, UC_X86_REG_R11, UC_X86_REG_R12,
    UC_X86_REG_R13, UC_X86_REG_R14, UC_X86_REG_R15, UC_X86_REG_RAX, UC_X86_REG_RBP, UC_X86_REG_RBX,
    UC_X86_REG_RCX, UC_X86_REG_RDI, UC_X86_REG_RDX, UC_X86_REG_RIP, UC_X86_REG_RSI, UC_X86_REG_RSP)

SHIFT = 0x10000
BASE = 0x1_0000_0000
SPAN = 0x1100_0000
SCRATCH = 0x0F80_0000           # RVA of a fake renderer context / item object
STUB = 0x0FF0_0000              # RVA of the export stub (a `ret`)
STACK = 0x0FA0_0000
CALLER_RET = 0x0FB0_0000        # RVA of a `hlt` return address for entry thunks
ENTRY_SP = STACK - 8            # function entry: return address on top, rsp % 16 == 8
REG = {"rax": UC_X86_REG_RAX, "rbx": UC_X86_REG_RBX, "rcx": UC_X86_REG_RCX, "rdx": UC_X86_REG_RDX,
       "rsi": UC_X86_REG_RSI, "rdi": UC_X86_REG_RDI, "rbp": UC_X86_REG_RBP, "r8": UC_X86_REG_R8,
       "r9": UC_X86_REG_R9, "r10": UC_X86_REG_R10, "r11": UC_X86_REG_R11, "r12": UC_X86_REG_R12,
       "r13": UC_X86_REG_R13, "r14": UC_X86_REG_R14, "r15": UC_X86_REG_R15}
ZF = 1 << 6


def jump_target(staged, va, length):
    head = pe_bytes(staged, va + SHIFT, length)
    assert head[0] == 0xE9, f"{va:08X}: no jmp ({head.hex()})"
    assert head[5:] == b"\x90" * (length - 5), f"{va:08X}: window padding"
    return va + SHIFT + 5 + struct.unpack_from("<i", head, 1)[0]


def blank_avx(code):
    code = bytearray(code)
    for k in range(len(code) - 9):
        if code[k] == 0xC5 and code[k + 1] in (0xFE, 0x7E) and code[k + 2] in (0x7F, 0x6F) and code[k + 4] == 0x24:
            code[k:k + 9] = b"\x90" * 9
    return bytes(code).replace(bytes.fromhex("c5f877"), b"\x90" * 3)


class Emu:
    """One thunk run: GPR snapshot, IAT slots wired to a `ret` stub, stop at given RVAs."""

    def __init__(self, staged, thunk, answers=None):
        self.mu = Uc(UC_ARCH_X86, UC_MODE_64)
        self.mu.mem_map(BASE, SPAN)
        self.mu.mem_write(BASE + thunk, blank_avx(pe_bytes(staged, thunk, 0x800)))
        self.mu.mem_write(BASE + STUB, b"\xc3")
        self.mu.mem_write(BASE + CALLER_RET, b"\xf4")
        self.calls = []
        self.answers = answers or {}
        self.slots = {}
        for name in EXPORTS:
            slot = import_slot(staged, name)
            self.slots[slot] = name
            self.mu.mem_write(BASE + slot, struct.pack("<Q", BASE + STUB + 0x10 * EXPORTS.index(name)))
            self.mu.mem_write(BASE + STUB + 0x10 * EXPORTS.index(name), b"\xc3")
        self.thunk = thunk

    def run(self, regs, stops, rsp=STACK, flags=0x202, steps=20000):
        mu = self.mu
        for name, value in regs.items():
            mu.reg_write(REG[name], value)
        mu.reg_write(UC_X86_REG_RSP, BASE + rsp)
        mu.reg_write(UC_X86_REG_EFLAGS, flags)
        stops = {BASE + s for s in stops}
        stubs = {BASE + STUB + 0x10 * i: name for i, name in enumerate(EXPORTS)}
        hit = []

        def hook(uc, address, size, _):
            if address in stubs:
                name = stubs[address]
                self.calls.append((name, uc.reg_read(UC_X86_REG_RDI), uc.reg_read(UC_X86_REG_RSI),
                                   uc.reg_read(UC_X86_REG_RDX), uc.reg_read(UC_X86_REG_RCX),
                                   uc.reg_read(UC_X86_REG_R8), uc.reg_read(UC_X86_REG_R9),
                                   uc.reg_read(UC_X86_REG_RSP) % 16))
                uc.reg_write(UC_X86_REG_RAX, self.answers.get(name, 0xA5A5))
            if address in stops:
                hit.append(address - BASE)
                uc.emu_stop()
        mu.hook_add(UC_HOOK_CODE, hook)
        mu.emu_start(BASE + self.thunk, 0, count=steps)
        assert hit, f"thunk {self.thunk:#x} did not reach {sorted(s - BASE for s in stops)} (rip {mu.reg_read(UC_X86_REG_RIP) - BASE:#x})"
        return hit[0]

    def reg(self, name):
        return self.mu.reg_read(REG[name])

    def flags(self):
        return self.mu.reg_read(UC_X86_REG_EFLAGS)

    def mem(self, rva, n):
        return bytes(self.mu.mem_read(BASE + rva, n))


def base_regs():
    regs = {name: 0x1000 + 0x111 * i for i, name in enumerate(REG)}
    regs["rbp"] = BASE + STACK + 0x100
    return regs


def check_window(elf, stock, va, original):
    raw = bytes.fromhex(original)
    assert elf_bytes(elf, va, len(raw)) == raw, f"ELF {va:08X}"
    assert pe_bytes(stock, va + SHIFT, len(raw)) == raw, f"baseline {va:08X}"


def preserved(emu, regs, except_=()):
    for name, value in regs.items():
        if name not in except_:
            assert emu.reg(name) == value, (name, hex(emu.reg(name)), hex(value))
    assert emu.mu.reg_read(UC_X86_REG_RSP) == BASE + STACK, "stack balanced"


def verify_null_skips(elf, stock, staged):
    for va, original, reg in null_skip_sites():
        check_window(elf, stock, va, original)
        n = len(original) // 2
        thunk = jump_target(staged, va, n)
        resume = va + SHIFT + n
        # Null context: nothing written, every register kept.
        emu = Emu(staged, thunk)
        regs = base_regs()
        regs[reg] = 0
        assert emu.run(regs, {resume}) == resume
        preserved(emu, regs)
        # Live context: the stock store, same resume.
        emu = Emu(staged, thunk)
        regs = base_regs()
        regs[reg] = BASE + SCRATCH
        emu.mu.mem_write(BASE + SCRATCH + 0x125D8, b"\xff" * 8)
        assert emu.run(regs, {resume}) == resume
        preserved(emu, regs)
        if original in STORE_1.values():
            assert emu.mem(SCRATCH + 0x12124, 1) == b"\x01", f"{va:08X} live store"
        else:
            assert emu.mem(SCRATCH + 0x125D8, 8) == b"\0" * 8, f"{va:08X} live clear"
    print(f"{len(null_skip_sites())} null-context console byte windows: null skips, live replays stock")


def verify_selects(elf, stock, staged):
    for store, compare in SELECTS:
        check_window(elf, stock, store, SELECT_PASS)
        check_window(elf, stock, compare, BOUND_CMP)
        # 06F6E933 / 06F6E5ED: pass record -> skylinevice_hair_select_pass(rax).
        thunk = jump_target(staged, store, 7)
        emu = Emu(staged, thunk)
        regs = base_regs()
        regs["rdi"], regs["rax"] = 0, 0x7700_1234
        assert emu.run(regs, {store + SHIFT + 7}) == store + SHIFT + 7
        preserved(emu, regs)
        assert [c[:2] for c in emu.calls] == [(EXPORTS[0], 0x7700_1234)] and emu.calls[0][7] == 8, emu.calls
        emu = Emu(staged, thunk)
        regs["rdi"] = BASE + SCRATCH
        emu.run(regs, {store + SHIFT + 7})
        preserved(emu, regs)
        assert emu.calls == [] and struct.unpack("<Q", emu.mem(SCRATCH + 0x12198, 8))[0] == 0x7700_1234
        # 06F6E949 / 06F6E603: rcx = bound stage, cmp rcx,rax for the stock je.
        thunk = jump_target(staged, compare, 7)
        je = compare + SHIFT + 7
        for bound, stage in ((0x9000, 0x9000), (0, 0x9000), (0xA000, 0x9000)):
            emu = Emu(staged, thunk, {EXPORTS[1]: bound})
            regs = base_regs()
            regs["rdi"], regs["rax"] = 0, stage
            assert emu.run(regs, {je}) == je
            preserved(emu, regs, ("rcx",))
            assert emu.reg("rcx") == bound and bool(emu.flags() & ZF) == (bound == stage)
            assert [c[0] for c in emu.calls] == [EXPORTS[1]]
            emu = Emu(staged, thunk)
            regs["rdi"] = BASE + SCRATCH
            emu.mu.mem_write(BASE + SCRATCH + 0x10, struct.pack("<Q", bound))
            emu.run(regs, {je})
            assert emu.reg("rcx") == bound and bool(emu.flags() & ZF) == (bound == stage) and emu.calls == []
    for va in BINDS:
        check_window(elf, stock, va, BIND)
        thunk = jump_target(staged, va, 8)
        resume = va + SHIFT + 8
        emu = Emu(staged, thunk)
        regs = base_regs()
        regs["rdi"], regs["rax"], regs["rdx"] = 0, 0x9000, 0x2_1011
        assert emu.run(regs, {resume}) == resume
        preserved(emu, regs)
        assert [c[:4] for c in emu.calls] == [(EXPORTS[2], 0x9000, 0x2_1011, BASE)] and emu.calls[0][7] == 8, emu.calls
        emu = Emu(staged, thunk)
        regs["rdi"] = BASE + SCRATCH
        emu.mu.mem_write(BASE + SCRATCH + 0x20, struct.pack("<Q", 0x4))
        emu.run(regs, {resume})
        assert emu.calls == []
        assert struct.unpack("<QQ", emu.mem(SCRATCH + 0x10, 8) + emu.mem(SCRATCH + 0x20, 8)) == (0x9000, 0x2_1015)
    print("hair stage selection: select A 06F6E5ED/06F6E603, select B 06F6E933/06F6E949, binds 06F6EA64/06F6EB64 (null -> scope shadow exports, live -> stock)")


def verify_dispatch_tail(elf, stock, staged):
    check_window(elf, stock, DISPATCH_TAIL, STORE_1["r14"])
    check_window(elf, stock, DISPATCH_CALL, DISPATCH_CALL_BYTES)
    thunk = jump_target(staged, DISPATCH_TAIL, 8)
    target = DISPATCH_TARGET + SHIFT
    emu = Emu(staged, thunk)
    emu.mu.mem_write(BASE + target, b"\xf4")
    regs = base_regs()
    regs.update(r14=0, rdi=0, rsi=0x40, rdx=1, rcx=1)
    assert emu.run(regs, {target}) == target, "null context calls 00920B80"
    assert (emu.reg("rdi"), emu.reg("rsi"), emu.reg("rdx"), emu.reg("rcx")) == (0, 0x40, 1, 1)
    ret = struct.unpack("<Q", emu.mem(STACK - 8, 8))[0] - BASE
    assert emu.mu.reg_read(UC_X86_REG_RSP) == BASE + STACK - 8, "stock call depth"
    code = pe_bytes(staged, ret, 5)
    assert code[0] == 0xE9 and ret + 5 + struct.unpack_from("<i", code, 1)[0] == DISPATCH_REJOIN + SHIFT, "then 06F6EE1E"
    emu = Emu(staged, thunk)
    regs["r14"] = regs["rdi"] = BASE + SCRATCH
    assert emu.run(regs, {DISPATCH_CALL + SHIFT}) == DISPATCH_CALL + SHIFT
    assert emu.mem(SCRATCH + 0x12124, 1) == b"\x01"
    preserved(emu, regs)
    print("dispatch tail 06F6EDC6: null -> 00920B80 then 06F6EE1E; live -> store, stock call 06F6EDCE")


def verify_dirty_arm(elf, stock, staged):
    check_window(elf, stock, DIRTY_ARM, DIRTY_ARM_BYTES)
    thunk = jump_target(staged, DIRTY_ARM, 7)
    emu = Emu(staged, thunk)
    regs = base_regs()
    regs["rdi"] = 0
    assert emu.run(regs, {DIRTY_ARM_REJOIN + SHIFT, DIRTY_ARM_CONTINUE + SHIFT}) == DIRTY_ARM_REJOIN + SHIFT
    preserved(emu, regs)
    assert [c[:2] for c in emu.calls] == [(EXPORTS[3], BASE)]
    emu = Emu(staged, thunk)
    emu.mu.mem_write(BASE + DIRTY_ARM_SLOT + SHIFT, struct.pack("<H", 0x1234))
    regs["rdi"] = BASE + SCRATCH
    assert emu.run(regs, {DIRTY_ARM_REJOIN + SHIFT, DIRTY_ARM_CONTINUE + SHIFT}) == DIRTY_ARM_CONTINUE + SHIFT
    preserved(emu, regs, ("rax",))
    assert emu.reg("rax") == 0x1234 and emu.calls == []
    print("025FEB2F: null ctx -> log once, 025FE895; live -> movzx [E63A808], 025FEB36")


def verify_entries(elf, stock, staged):
    check_window(elf, stock, FLAG_DECLARATIONS, FLAG_DECLARATIONS_BYTES)
    thunk = jump_target(staged, FLAG_DECLARATIONS, 8)
    emu = Emu(staged, thunk)
    emu.mu.mem_write(BASE + ENTRY_SP, struct.pack("<Q", BASE + CALLER_RET))
    regs = base_regs()
    regs.update(rdi=BASE + SCRATCH, rsi=0x21)
    assert emu.run(regs, {CALLER_RET}, rsp=ENTRY_SP) == CALLER_RET
    assert [c[:4] for c in emu.calls] == [(EXPORTS[4], BASE + SCRATCH, 0x21, BASE)] and emu.calls[0][7] == 8, emu.calls
    print("08542A00 entry -> skylinevice_item_flag_declarations(item, mask, image)")

    check_window(elf, stock, CPU_ARRAY_BIND, CPU_ARRAY_BIND_BYTES)
    thunk = jump_target(staged, CPU_ARRAY_BIND, 5)
    stops = {CALLER_RET, CPU_ARRAY_BIND_RET + SHIFT, CPU_ARRAY_BIND_RESUME + SHIFT}
    for ctx, answer, esi, expected in ((0, 1, 0x29, CALLER_RET), (BASE + SCRATCH, 0, 0x29, CPU_ARRAY_BIND_RESUME + SHIFT),
                                       (BASE + SCRATCH, 0, 0, CPU_ARRAY_BIND_RET + SHIFT)):
        emu = Emu(staged, thunk, {EXPORTS[5]: answer})
        emu.mu.mem_write(BASE + ENTRY_SP, struct.pack("<Q", BASE + CALLER_RET))
        regs = base_regs()
        regs.update(rdi=ctx, rsi=esi, rdx=0x5000, rcx=0x34, r8=0x34)
        assert emu.run(regs, stops, rsp=ENTRY_SP) == expected, (hex(ctx), esi)
        call = emu.calls[0]
        assert call[:7] == (EXPORTS[5], ctx, esi, 0x5000, 0x34, 0x34, BASE) and call[7] == 8, call
        for name in ("rbx", "rbp", "r12", "r13", "r14", "r15", "rdi", "rsi", "rdx", "rcx", "r8"):
            assert emu.reg(name) == regs[name], name
        sp = emu.mu.reg_read(UC_X86_REG_RSP) - BASE
        assert sp == {CALLER_RET: ENTRY_SP + 8, CPU_ARRAY_BIND_RESUME + SHIFT: ENTRY_SP - 8, CPU_ARRAY_BIND_RET + SHIFT: ENTRY_SP}[expected]
    print("00933580 entry: null ctx -> skylinevice_item_bind_cpu_array, ret; live -> test/je/push replay")


def verify(elf, stock, staged):
    check_window(elf, stock, FRAME_BEGIN_CALL, FRAME_BEGIN_CALL_BYTES)
    assert pe_bytes(staged, FRAME_BEGIN_CALL + SHIFT, 5) == bytes.fromhex(FRAME_BEGIN_CALL_BYTES), "06F684EA stays the stock 0318C870 call"
    verify_null_skips(elf, stock, staged)
    verify_selects(elf, stock, staged)
    verify_dispatch_tail(elf, stock, staged)
    verify_dirty_arm(elf, stock, staged)
    verify_entries(elf, stock, staged)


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
