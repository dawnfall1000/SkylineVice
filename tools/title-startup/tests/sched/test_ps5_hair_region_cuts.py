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
    LEAF_PENDING, PENDING_08542C60, VIEW_BINDS, WORLD_PENDING, null_skip_sites)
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

    def __init__(self, staged, thunk, answers=None, exports=EXPORTS):
        self.exports = exports
        self.mu = Uc(UC_ARCH_X86, UC_MODE_64)
        self.mu.mem_map(BASE, SPAN)
        self.mu.mem_write(BASE + thunk, blank_avx(pe_bytes(staged, thunk, 0x800)))
        self.mu.mem_write(BASE + STUB, b"\xc3")
        self.mu.mem_write(BASE + CALLER_RET, b"\xf4")
        self.calls = []
        self.answers = answers or {}
        self.slots = {}
        for index, name in enumerate(self.exports):
            slot = import_slot(staged, name)
            self.slots[slot] = name
            self.mu.mem_write(BASE + slot, struct.pack("<Q", BASE + STUB + 0x10 * index))
            self.mu.mem_write(BASE + STUB + 0x10 * index, b"\xc3")
        self.thunk = thunk

    def run(self, regs, stops, rsp=STACK, flags=0x202, steps=20000):
        mu = self.mu
        for name, value in regs.items():
            mu.reg_write(REG[name], value)
        mu.reg_write(UC_X86_REG_RSP, BASE + rsp)
        mu.reg_write(UC_X86_REG_EFLAGS, flags)
        stops = {BASE + s for s in stops}
        stubs = {BASE + STUB + 0x10 * i: name for i, name in enumerate(self.exports)}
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


def verify_key_transfer(elf, stock, staged):
    # The pending-store thunk rejoins before both stock records are built.
    # Only the copy CALL is redirected. Its return PC still clears BF13920.
    start, call, clear = 0x06F6C463, 0x06F6C49B, 0x06F6C4A0
    setup = elf_bytes(elf, start, call - start)
    assert pe_bytes(stock, start + SHIFT, len(setup)) == pe_bytes(staged, start + SHIFT, len(setup)) == setup
    check_window(elf, stock, call, "e860e42ff9")
    check_window(elf, stock, clear, "c6057974fa0400")
    assert pe_bytes(staged, clear + SHIFT, 7) == elf_bytes(elf, clear, 7)
    thunk = jump_target(staged, call, 5)
    name = b"skylinevice_crenderer_key_transfer"
    for ctx in (0, BASE + SCRATCH):
        for native in (0, 1):
            emu = Emu(staged, thunk, answers={name: native}, exports=(name,))
            regs = base_regs()
            regs.update(rdi=ctx, rsi=BASE + STACK + 0x280, rdx=BASE + STACK + 0x1B0)
            target = 0x0026A900 + SHIFT
            stop = emu.run(regs, {clear + SHIFT, target})
            assert len(emu.calls) == 1
            assert emu.calls[0][:5] == (name, BASE, ctx, regs["rsi"], regs["rdx"])
            if native:
                assert stop == clear + SHIFT
                preserved(emu, regs)
            else:
                assert stop == target
                assert emu.mu.reg_read(UC_X86_REG_RSP) == BASE + STACK - 8
                assert emu.mem(STACK - 8, 8) == struct.pack("<Q", BASE + clear + SHIFT)
                assert all(emu.reg(reg) == value for reg, value in regs.items())


def verify_world_cpu_copy(elf, stock, staged, thunk):
    start, call, target = 0x06F6F036, 0x06F6F079, 0x0026A900
    size = call + 5 - start
    code = elf_bytes(elf, start, size)
    assert code == pe_bytes(stock, start + SHIFT, size) == pe_bytes(staged, start + SHIFT, size)
    assert code[-5] == 0xe8 and call + 5 + struct.unpack("<i", code[-4:])[0] == target
    assert pe_bytes(staged, target + SHIFT, 1) == b"\xe9", "expected installed copy entry"
    # Unicorn lacks VEX support. Use same-length SSE equivalents for the
    # zero vector and two unaligned stores in the emulation copy only.
    for original, equivalent in (("c5f857c0", "0f57c090"), ("c5f8114620", "0f11462090"),
                                 ("c5f811462c", "0f11462c90")):
        assert code.count(bytes.fromhex(original)) == 1
        code = code.replace(bytes.fromhex(original), bytes.fromhex(equivalent))
    emu = Emu(staged, thunk)
    emu.mu.mem_write(BASE + start + SHIFT, code)
    dst, src = STACK + 0x280, STACK + 0x1b0
    emu.mu.mem_write(BASE + dst, bytes([0xcd]) * 0x3c)
    emu.mu.mem_write(BASE + src, bytes([0xcd]) * 0x20)
    regs = base_regs()
    regs.update(rdi=0, rax=0x1f40, rdx=BASE + SCRATCH, r13=BASE + SCRATCH + 0x400, rsi=BASE + dst)
    assert emu.run(regs, {target + SHIFT}) == target + SHIFT
    assert emu.reg("rdi") == emu.reg("r14") == 0
    assert emu.reg("rsi") == BASE + dst and emu.reg("rdx") == BASE + src
    assert emu.reg("rax") == 0x1f40 and emu.reg("r13") == regs["r13"]
    assert emu.mem(dst, 4) == bytes(4)
    assert emu.mem(dst + 8, 24) == struct.pack("<QQQ", regs["rdx"], 0, (1 << 64) - 1)
    assert emu.mem(dst + 0x20, 0x1c) == bytes(0x1c)
    assert emu.mem(src, 4) == struct.pack("<I", 1)
    assert emu.mem(src + 8, 24) == struct.pack("<QQQ", regs["r13"], 8000, 0)
    assert emu.mem(STACK - 8, 8) == struct.pack("<Q", BASE + SHIFT + call + 5)


def verify_null_skips(elf, stock, staged):
    sites = null_skip_sites()
    assert len(sites) == len({va for va, _, _ in sites}) == 44 + 14 + 3 + 5 + 5
    assert dict(LEAF_PENDING) == {0x00219C9B: "r14", 0x00219CDD: "r14", 0x00219D04: "r14",
                                  0x00219D23: "rbx", 0x00219D56: "r14"}
    assert len(PENDING_08542C60) == 5
    assert dict(PENDING_08542C60) == {
        0x08542CE2: "rdi", 0x08542D36: "rdi", 0x08542D94: "rdi",
        0x08542DE5: "rdi", 0x08542F57: "rdi",
    }
    assert {va for va, _ in WORLD_PENDING} == {
        0x06F6C45C, 0x06F6F02F,
        0x01328383, 0x013283C7, 0x0133607A, 0x01336258, 0x013362A2,
        0x01345197, 0x013451BA, 0x0134523B, 0x01345624, 0x0134564C, 0x01345674, 0x013457BF,
    }
    for va, original, reg in sites:
        check_window(elf, stock, va, original)
        n = len(original) // 2
        thunk = jump_target(staged, va, n)
        resume = va + SHIFT + n
        if va == 0x06F6C45C:
            assert reg == "rdi" and resume == 0x06F6C463 + SHIFT
            verify_key_transfer(elf, stock, staged)
        elif va == 0x06F6F02F:
            assert reg == "rdi" and resume == 0x06F6F036 + SHIFT
            verify_world_cpu_copy(elf, stock, staged, thunk)
        elif (va, reg) in WORLD_PENDING:
            # All eleven declaration calls immediately follow the byte store.
            # The copy builds its operands before the call. Check that the
            # entire intervening span stays stock on both paths.
            copy = va == 0x013451BA
            call = 0x01345209 if copy else va + n
            target = 0x0026A900 if copy else 0x0023F890
            size = call + 5 - (va + n)
            continuation = elf_bytes(elf, va + n, size)
            assert pe_bytes(stock, resume, size) == pe_bytes(staged, resume, size) == continuation
            assert continuation[-5] == 0xE8
            assert call + 5 + struct.unpack("<i", continuation[-4:])[0] == target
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


def verify_leaf_continuations(elf, stock, staged):
    # Exercise the original short branch and shared epilogue through the
    # tail jump, as well as each direct call, with and without a context.
    target = 0x0023F890 + SHIFT
    for va, reg in LEAF_PENDING:
        n = len(STORE_1[reg]) // 2
        thunk = jump_target(staged, va, n)
        resume = va + n
        tail = va in (0x00219C9B, 0x00219D23)
        spans = [(0x00219D2A, 0x00219D41)] if tail else [(resume, resume + 5)]
        if va == 0x00219C9B:
            spans.append((resume, 0x00219CB2))
        for ctx in (0, BASE + SCRATCH):
            emu = Emu(staged, thunk)
            for start, end in spans:
                code = elf_bytes(elf, start, end - start)
                assert code == pe_bytes(stock, start + SHIFT, len(code)) == pe_bytes(staged, start + SHIFT, len(code))
                emu.mu.mem_write(BASE + SHIFT + start, code)
            regs = base_regs()
            regs[reg] = ctx
            if va != 0x00219C9B:
                regs.update(rdi=ctx, rcx=0xFFFFFFFFFFFF)
            if not tail:
                regs.update(r8=0x81, rsi=0)
            assert emu.run(regs, {target}) == target
            assert (emu.reg("rdi"), emu.reg("rsi"), emu.reg("rdx"), emu.reg("rcx"), emu.reg("r8")) == (
                ctx, 0, regs["rdx"], 0xFFFFFFFFFFFF, 0x81)
            assert emu.mu.reg_read(UC_X86_REG_RSP) == BASE + STACK + (40 if tail else -8)
            if not tail:
                assert struct.unpack("<Q", emu.mem(STACK - 8, 8))[0] == BASE + SHIFT + resume + 5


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


def verify_view_binds(elf, stock, staged):
    # Independent stock rejoin and register inventory. Include a clear and a 64-bit view.
    expected = {0x06F6D897: 0x06F6D8B9, 0x06F6E539: 0x06F6E55B, 0x06F6E70A: 0x06F6E72E,
                0x06F6E828: 0x06F6E84A, 0x06F6E881: 0x06F6E8A3,
                0x08542E1F: 0x08542E41, 0x08542E56: 0x08542E78, 0x08542EA0: 0x08542EC2,
                0x08542EE3: 0x08542F05, 0x08542F99: 0x08542FBC}
    assert [va for va, _ in VIEW_BINDS] == list(expected)
    for va, window in VIEW_BINDS:
        check_window(elf, stock, va, window)
        thunk = jump_target(staged, va, 8)
        je, rejoin = va + SHIFT + 8, expected[va] + SHIFT
        assert pe_bytes(staged, je, rejoin - je) == bytes.fromhex(window[16:])
        for record in (0, 0x2_1234_5678):
            regs = base_regs()
            context = "rcx" if va == 0x06F6D897 else "rdi"
            regs[context] = 0
            semantic = 0x961 if va == 0x06F6D897 else 0x12B
            if va == 0x06F6D897:
                regs.update(rax=0xABCD0000 | semantic, rsi=0x258, rdx=record)
            elif va == 0x08542EE3:
                regs.update(rax=0xABCD0000 | semantic, r8=semantic >> 2, rdx=record)
            elif va == 0x08542F99:
                regs.update(rcx=0xABCD0000 | semantic, rdx=semantic >> 2, rax=record)
            elif va == 0x06F6E70A:
                regs.update(rsi=0xABCD0000 | semantic, rcx=semantic >> 2, rax=record)
            else:
                regs.update(rax=semantic, rdx=semantic >> 2, rcx=record)
            emu = Emu(staged, thunk, {EXPORTS[6]: 1})
            assert emu.run(regs, {je, rejoin}) == rejoin
            preserved(emu, regs)
            assert [c[:5] for c in emu.calls] == [(EXPORTS[6], semantic, record, BASE, va)]
            assert emu.calls[0][7] == 8
            regs[context] = BASE + SCRATCH
            for old in (record, record ^ 8):
                emu = Emu(staged, thunk)
                slot = BASE + SCRATCH + 0x39C0 + 8 * (semantic >> 2)
                emu.mu.mem_write(slot, struct.pack("<Q", old))
                assert emu.run(regs, {je, rejoin}) == je
                preserved(emu, regs)
                assert not emu.calls and bool(emu.flags() & ZF) == (old == record)
    print("hair C12 binds: native record/clear, live stock compare and continuation")


def verify_indirect_pass(elf, stock, staged):
    va, original = 0x08542FF1, "410fb6ce488bb8700c0000"
    check_window(elf, stock, va, original)
    thunk = jump_target(staged, va, 11)
    live, done = SHIFT + 0x08542FFC, SHIFT + 0x085431B1
    code = pe_bytes(staged, thunk, 0x800)
    reject = thunk + code.index(b"\x0f\x0b", code.index(bytes.fromhex(original)) + 16)
    stops = {live, done, reject}
    regs = base_regs()
    regs.update(rax=BASE + SCRATCH, r14=0xFF80D3, r15=BASE + SCRATCH + 0x1000)
    emu = Emu(staged, thunk)
    emu.mu.mem_write(regs["rax"] + 0xC70, struct.pack("<Q", 0x1020304050))
    assert emu.run(regs, stops) == live
    preserved(emu, regs, ("rcx", "rdi"))
    assert emu.flags() == 0x202
    assert not emu.calls and emu.reg("rcx") == 0xD3 and emu.reg("rdi") == 0x1020304050

    regs.update(rax=0, r15=0)  # null path must not issue the stock load
    export = b"skylinevice_item_dispatch_indirect"
    for answer in (1, 0, 2):
        emu = Emu(staged, thunk, {export: answer})
        assert emu.run(regs, stops) == (done if answer == 1 else reject)
        preserved(emu, regs)
        assert emu.flags() == 0x202
        assert [c[:5] for c in emu.calls] == [(export, regs["rbx"], 0xD3, regs["r12"], BASE)]
        assert emu.calls[0][7] == 8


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


def verify_deferred_order(elf, stock, staged):
    status = b"skylinevice_deferred_lighting_runtime_status"
    declare = b"skylinevice_deferred_lighting_declare_1c"
    exports = (status, declare)
    check_window(elf, stock, 0x06F68569, "488b80e87f0000488b58080f859a430000")
    check_window(elf, stock, 0x06F68675, "488b4328488b5008")
    first = jump_target(staged, 0x06F68569, 7)
    second = jump_target(staged, 0x06F68675, 8)
    jne = 0x06F68574 + SHIFT
    stock_load = 0x06F68570 + SHIFT
    assert pe_bytes(staged, stock_load, 10) == bytes.fromhex("488b58080f859a430000")
    child = BASE + SCRATCH
    wrapper, backing, view, body = (child + i * 0x100 for i in range(1, 5))
    for owned in (0, 1):
        for flags in (0x203, 0x242):
            emu = Emu(staged, first, {status: owned}, exports)
            emu.mu.mem_write(child + 0x7FE8, struct.pack("<Q", 0 if owned else wrapper))
            emu.mu.mem_write(wrapper + 8, struct.pack("<Q", backing))
            emu.mu.mem_write(BASE + stock_load, pe_bytes(staged, stock_load, 4))
            regs = base_regs()
            regs["rax"] = child
            assert emu.run(regs, {jne}, flags=flags) == jne
            preserved(emu, regs, ("rax", "rbx"))
            assert emu.flags() == flags and emu.reg("rax") == (child if owned else wrapper)
            assert [c[:3] for c in emu.calls] == [(status, BASE, child)]
            regs["rbx"] = emu.reg("rbx")
            assert regs["rbx"] == (child ^ 0xFFFFFFFFFFFFFFFF if owned else backing)
        emu = Emu(staged, second, {declare: 1}, exports)
        emu.mu.mem_write(backing + 0x28, struct.pack("<Q", view))
        emu.mu.mem_write(view + 8, struct.pack("<Q", body))
        stock_resume, native_resume = 0x06F6867D + SHIFT, 0x06F686C2 + SHIFT
        assert emu.run(regs, {stock_resume, native_resume}) == (native_resume if owned else stock_resume)
        if owned:
            preserved(emu, regs)
            assert [c[:3] for c in emu.calls] == [(declare, BASE, child)] and emu.calls[0][7] == 8
        else:
            preserved(emu, regs, ("rax", "rdx"))
            assert not emu.calls and (emu.reg("rax"), emu.reg("rdx")) == (view, body)
    print("job 62 deferred 1c: preserved JNE, native child order and stock loads")


def verify_frame_record_order(elf, stock, staged):
    site = 0x06F69FED
    check_window(elf, stock, site, "498b14c64885d27430")
    thunk = jump_target(staged, site, 7)
    name = b"skylinevice_declare_startup_frame_records"
    resume, join = site + SHIFT + 7, 0x06F6A026 + SHIFT
    assert pe_bytes(staged, resume, 2) == b"\x74\x30"
    for status, slot, child in ((0, 0, 0), (0, 2, 0xFEED), (1, 1, None), (2, 3, None)):
        emu = Emu(staged, thunk, {name: status}, (name,))
        regs = base_regs()
        regs.update(rax=slot, r14=BASE + SCRATCH if child is not None else BASE + SPAN)
        if child is not None:
            emu.mu.mem_write(regs["r14"] + 8 * slot, struct.pack("<Q", child))
        stops = {resume, join}
        if status == 2:
            invalid = thunk + pe_bytes(staged, thunk, 0x800).index(b"\x0f\x0b")
            stops.add(invalid)
        stop = emu.run(regs, stops)
        assert len(emu.calls) == 1 and emu.calls[0][:4] == (name, BASE, regs["r14"], slot)
        assert emu.calls[0][-1] == 8
        if status == 0:
            assert stop == resume and emu.reg("rdx") == child
            assert bool(emu.flags() & ZF) == (child == 0)
            preserved(emu, regs, ("rdx",))
        else:
            assert stop == (join if status == 1 else invalid)
            preserved(emu, regs)
    print("job 62 frame records: stock child load and flags, native order, invalid slot refusal")


def verify(elf, stock, staged):
    check_window(elf, stock, FRAME_BEGIN_CALL, FRAME_BEGIN_CALL_BYTES)
    assert pe_bytes(staged, FRAME_BEGIN_CALL + SHIFT, 5) == bytes.fromhex(FRAME_BEGIN_CALL_BYTES), "06F684EA stays the stock 0318C870 call"
    verify_null_skips(elf, stock, staged)
    verify_leaf_continuations(elf, stock, staged)
    verify_frame_record_order(elf, stock, staged)
    verify_deferred_order(elf, stock, staged)
    verify_selects(elf, stock, staged)
    verify_view_binds(elf, stock, staged)
    verify_indirect_pass(elf, stock, staged)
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
