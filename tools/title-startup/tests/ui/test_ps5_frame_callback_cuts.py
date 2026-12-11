"""GPU-free staged-PE fixture for bc-callbacks. Run with --staged <armed PE>."""

import argparse
import struct
import sys
from pathlib import Path

from unicorn import (
    Uc, UcError, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE, UC_HOOK_MEM_INVALID, UC_ERR_INSN_INVALID,
)
from unicorn import x86_const as x86

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes

DELTA = 0x10000
BASE = 0x100000000
STACK = 0x200000000
RETURN = 0x300000000
HELPER = RETURN + 0x10
TLS = STACK + 0x3000
OWNER = TLS + 0x80
GPRS = ("rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15")
STATUS = 0x8D5  # OF SF ZF AF PF CF
CUTS = {
    0x0113EBA8: "80b82c22010001", 0x0113EBEF: "80bf2c22010000",
    0x0113EC41: "b00188832c220100808bb223010040888324210100",
    0x0113ECD4: "b00188832c220100808bb223010040888324210100",
    0x05309B74: "38831c220100",
}
TRAPS = {
    0x0113D74E: "e88dad1c04", 0x0113D8B8: "e823ac1c04", 0x0113D911: "e8caab1c04",
    0x0113D953: "e888ab1c04", 0x0113DB06: "e8d5a91c04", 0x08D55610: "e81b000000",
}
PUSH, POP = 0x0648E6C0, 0x011DA9C0
COLOR, DEPTH, DRAW = 0x011EBD40, 0x011EB9D0, 0x08C10070


def addr(va):
    return BASE + DELTA + va


def rel_target(va, call):
    return va + 5 + struct.unpack_from("<i", call, 1)[0]


class Guest:
    def __init__(self, stage, dirty=False):
        self.uc = Uc(UC_ARCH_X86, UC_MODE_64)
        self.pages = set()
        self.stage, self.dirty = stage, dirty
        self.events, self.hooks, self.saved = [], {}, []
        self.result = None
        self.write(RETURN, b"\x90" * 32)
        self.write(STACK, bytes(0x4000))
        self.sp = STACK + 0x2000
        self.reg("rsp", self.sp)
        self.reg("eflags", 0x202)
        self.hooks[RETURN] = self.uc.emu_stop
        for i, name in enumerate(GPRS):
            self.reg(name, 0x1234567887654300 + i)
        for i in range(16):
            self.reg(f"ymm{i}", (i + 1) * int("0123456789abcdef" * 4, 16))
        for site, original in CUTS.items():
            head = self.code(site, len(bytes.fromhex(original)))
            thunk = rel_target(site, head)
            self.code(thunk, 0x400)
        slot = import_slot(stage, b"skylinevice_thread_render_state")
        self.put(BASE + slot, HELPER)
        self.hooks[HELPER] = self.native
        self.uc.hook_add(UC_HOOK_CODE, self.hook)
        self.uc.hook_add(UC_HOOK_MEM_INVALID, self.invalid_memory)

    def invalid_memory(self, uc, access, address, size, _value, _user_data):
        self.memory_fault = (access, address, size, self.reg("rip"))
        return False

    def write(self, at, data):
        for page in range(at & ~0xFFF, at + len(data), 0x1000):
            if page not in self.pages:
                self.uc.mem_map(page, 0x1000)
                self.pages.add(page)
        self.uc.mem_write(at, data)

    def put(self, at, value, size=8):
        self.write(at, value.to_bytes(size, "little"))

    def get(self, at, size=8):
        return int.from_bytes(self.uc.mem_read(at, size), "little")

    def code(self, start, size):
        data = pe_bytes(self.stage, start + DELTA, size)
        assert len(data) == size
        self.write(addr(start), data)
        return data

    def reg(self, name, value=None):
        reg = getattr(x86, "UC_X86_REG_" + name.upper())
        if value is not None:
            self.uc.reg_write(reg, value)
        return self.uc.reg_read(reg)

    def ret(self):
        sp = self.reg("rsp")
        self.reg("rip", self.get(sp))
        self.reg("rsp", sp + 8)

    def mock(self, va, f):
        self.write(addr(va), b"\x90")
        self.hooks[addr(va)] = lambda: (f(), self.ret())

    def hook(self, uc, pc, _size, _user_data):
        if pc in self.hooks:
            self.hooks[pc]()
            return
        # Unicorn does not implement these full-width VEX operations. Model
        # their actual stack addressing and full YMM values, not just XMMs.
        prefix = bytes(uc.mem_read(pc, 3))
        if prefix == b"\xc5\xf8\x77":
            for i in range(16):
                self.reg(f"ymm{i}", self.reg(f"ymm{i}") & (2**128 - 1))
            self.reg("rip", pc + 3)
        elif prefix[:2] in (b"\xc5\xfe", b"\xc5\x7e") and prefix[2] in (0x6F, 0x7F):
            _, _, op, modrm, sib, disp = struct.unpack("<5BI", uc.mem_read(pc, 9))
            assert modrm & 0xC7 == 0x84 and sib == 0x24
            reg = f"ymm{((modrm >> 3) & 7) + (8 if prefix[1] == 0x7E else 0)}"
            slot = self.reg("rsp") + disp
            if op == 0x7F:
                self.put(slot, self.reg(reg), 32)
            else:
                self.reg(reg, self.get(slot, 32))
            self.reg("rip", pc + 9)

    def native(self):
        assert self.reg("rdi") == BASE and self.reg("rsp") % 16 == 8
        op = self.reg("rsi")
        label = {12: "peek", 13: "mark", 14: "startup-stop"}[op]
        if op == 14:
            self.startup_log = tuple(self.reg(n) for n in ("rdx", "rcx", "r8", "r9"))
        self.events.append(label)
        old = int(self.dirty)
        for name in ("rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11"):
            self.reg(name, 0xDEADBEEF)
        for i in range(16):
            self.reg(f"ymm{i}", 0xDEADBEEF)
        self.reg("eflags", 0xA03)
        if op == 13:
            self.dirty = True
        self.reg("rax", self.result if self.result is not None else (old if op == 12 else 0))
        self.ret()

    def run(self, start, stop=None):
        if stop is not None:
            self.write(addr(stop), b"\x90")
            self.hooks[addr(stop)] = self.uc.emu_stop
        self.memory_fault = None
        try:
            self.uc.emu_start(addr(start), 0, count=2000)
        except UcError as e:
            if self.memory_fault:
                access, address, size, pc = self.memory_fault
                e.add_note(f"access {access} at {address:#x} size {size}, PC {pc:#x}, events {self.events}")
            raise
        assert self.reg("rip") == (RETURN if stop is None else addr(stop))

    def registers(self):
        return tuple(self.reg(n) for n in GPRS + tuple(f"ymm{i}" for i in range(16)))


def verify_windows(elf, stock, stage):
    for va, text in (CUTS | TRAPS).items():
        raw = bytes.fromhex(text)
        assert elf_bytes(elf, va, len(raw)) == pe_bytes(stock, va + DELTA, len(raw)) == raw
        actual = pe_bytes(stage, va + DELTA, len(raw))
        if va in CUTS:
            assert actual[0] == 0xE9 and actual[5:] == b"\x90" * (len(raw) - 5)
        else:
            assert actual == bytes.fromhex("0f0b909090")
            callee = 0x08D55630 if va == 0x08D55610 else 0x053084E0
            assert rel_target(va, raw) == callee
    for va, size in (
        (0x0A3E9CC0, 8), (0x0113EB20, 0x88), (0x0113EBDF, 9), (0x0113EC0A, 9),
        (0x0113EC6A, 9), (0x0113EC9D, 9), (0x052523A0, 0x3E), (0x05308BB0, 0x80),
        (0x053084E0, 18), (0x08D55630, 16), (0x05309A50, 0x124),
        (0x05309B7A, 0x40),
        (0x05309EE5, 8), (0x0530A25B, 8),
    ):
        assert pe_bytes(stock, va + DELTA, size) == pe_bytes(stage, va + DELTA, size), f"preserve {va:08X}"
    for va, target in {
        0x0113EBCA: PUSH, 0x0113EBFC: PUSH, 0x0113EC2B: COLOR, 0x0113EC3C: DEPTH,
        0x0113EC56: 0x052523A0, 0x0113EC7A: POP, 0x0113ECBE: COLOR,
        0x0113ECCF: DEPTH, 0x0113ECE9: 0x052523A0, 0x052523B1: DRAW,
    }.items():
        ins = elf_bytes(elf, va, 5)
        assert ins[0] in (0xE8, 0xE9) and rel_target(va, ins) == target
        assert pe_bytes(stage, va + DELTA, 5) == ins
    for entry in (PUSH, POP, COLOR, DEPTH, DRAW):
        assert pe_bytes(stage, entry + DELTA, 1) == b"\xe9"


def verify_abi(stage):
    for va, imm in ((0x0113EBA8, 1), (0x0113EBEF, 0)):
        for dirty in (0, 1):
            g = Guest(stage, dirty)
            before = g.registers()
            g.run(va, va + 7)
            assert g.reg("rsp") == g.sp and g.registers() == before
            expected = 0x44 if dirty == imm else (0 if dirty else 0x95)
            assert g.reg("eflags") & STATUS == expected
            assert g.events == ["peek"] and g.dirty == dirty and not g.saved
    for va in (0x0113EC41, 0x0113ECD4):
        g = Guest(stage)
        before = g.registers()
        g.run(va, va + 21)
        assert g.reg("rsp") == g.sp and g.registers() == ((before[0] & ~255) | 1, *before[1:])
        assert g.reg("eflags") == 0x202 and g.events == ["mark"] and g.dirty


def expect_startup_stop(g, start, mode):
    before = g.registers()
    sp, flags = g.reg("rsp"), g.reg("eflags")
    try:
        g.run(start)
    except UcError as e:
        assert e.errno == UC_ERR_INSN_INVALID and g.memory_fault is None
        assert bytes(g.uc.mem_read(g.reg("rip"), 2)) == b"\x0f\x0b"
    else:
        raise AssertionError("absent-context startup must stop after logging")
    assert g.startup_log == (0x05309B74, mode, 0, 0)
    if start == 0x05309B74:
        assert g.registers() == before and g.reg("rsp") == sp and g.reg("eflags") == flags


def verify_startup(stage):
    # No helper result may resume the absent-context CMP, even success/zero.
    for mode in (0, 1, 0x80, 0xFF):
        for result in (0, 1, 2):
            g = Guest(stage)
            g.reg("rax", (g.reg("rax") & ~255) | mode)
            g.reg("rbx", 0)
            g.result = result
            expect_startup_stop(g, 0x05309B74, mode)
            assert g.events == ["startup-stop"]
        # A real diagnostic context replays the original CMP with all flags.
        for previous in (mode, mode ^ 0xFF):
            g = Guest(stage)
            g.reg("rax", (g.reg("rax") & ~255) | mode)
            g.reg("rbx", OWNER)
            g.put(OWNER + 0x1221C, previous, 1)
            before = g.registers()
            g.run(0x05309B74, 0x05309B7A)
            reference = Guest(stage)
            reference.reg("rax", mode)
            reference.reg("rbx", OWNER)
            reference.put(OWNER + 0x1221C, previous, 1)
            reference.write(addr(0x05309B74), bytes.fromhex("38831c220100"))
            reference.run(0x05309B74, 0x05309B7A)
            assert g.registers() == before and g.reg("rsp") == g.sp and not g.events
            assert g.reg("eflags") & STATUS == reference.reg("eflags") & STATUS

    # Execute the unchanged CPU prefix from the real entry. Only external CPU
    # callees and converter TLS access are modeled; both original setup gates
    # retain their bypass, and pacing must precede the admitted frontier.
    from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_OP_MEM
    for gate1, gate2 in ((1, 1), (0, 0), (0, 1)):
        g = Guest(stage)
        code = g.code(0x05309A50, 0x124)
        dis = Cs(CS_ARCH_X86, CS_MODE_64)
        dis.detail = True
        rip_reads = []
        for ins in dis.disasm(code, 0x05309A50):
            for op in ins.operands:
                if op.type == CS_OP_MEM and ins.reg_name(op.mem.base) == "rip":
                    target = ins.address + ins.size + op.mem.disp
                    g.put(addr(target), 0)
                    rip_reads.append((ins.address, target))
        canary_cell = next(t for site, t in rip_reads if site == 0x05309A64)
        g.put(addr(canary_cell), OWNER)
        g.put(OWNER, 0x1234)
        mode_cell = next(t for site, t in rip_reads if site == 0x05309B6E)
        g.put(addr(mode_cell), 0x85, 1)
        # The selected pacing table's first pointer is a plain CPU input.
        table = next(t for site, t in rip_reads if site == 0x05309B29)
        g.put(addr(table + 8), OWNER)
        for off, size in ((-0x28, 8), (-0x20, 8), (-0x3F8, 1), (-0x144, 1)):
            g.put(TLS + off, 0, size)
        for va in (0x05309AB4, 0x05309ADD, 0x05309AFC, 0x05309B1C, 0x05309B5E):
            g.hooks[addr(va)] = lambda va=va: (g.reg("rax", TLS), g.reg("rip", addr(va + 9)))
        g.mock(0x0847C760, lambda: g.events.append("setup"))
        g.mock(0x0113E0E0, lambda: g.reg("rax", gate1))
        g.mock(0x0318C870, lambda: g.reg("rax", gate2))
        g.mock(0x011F5120, lambda: g.events.append("range"))
        g.mock(0x00136AE0, lambda: g.events.append("pacing"))
        if not gate1 and gate2:
            expect_startup_stop(g, 0x05309A50, 0x85)
            assert g.events == ["setup", "range", "pacing", "startup-stop"]
        else:
            g.run(0x05309A50, 0x05309CE1)
            assert g.events == ["setup"]


def verify_direct_fade(stage):
    for dirty in (0, 1):
        g = Guest(stage, dirty)
        for lo, hi in ((0x0113EB20, 0x0113ECF3), (0x052523A0, 0x052523DE), (0x05308BB0, 0x05308C40)):
            g.code(lo, hi - lo)
        # Only the already verified converter TLS shims and external callees
        # are modeled. The producer's XCHG, wrapper and canary run as staged.
        for va in (0x0113EC0A, 0x0113EC6A, 0x0113EC9D):
            g.hooks[addr(va)] = lambda va=va: (g.reg("rax", TLS), g.reg("rip", addr(va + 9)))
        g.reg("rdi", 0)
        g.reg("rbp", g.sp + 0x20)
        g.reg("r14", TLS + 0x40)
        g.put(TLS + 0x40, 0x1234)
        g.put(g.sp + 8, 0x1234)  # [rbp-0x18]
        g.put(g.sp + 0x20, 0xAAAA)  # saved rbp
        g.put(g.sp + 0x28, RETURN)
        g.put(addr(0x0A3E9CC0), 0)
        for va, val, size in (
            (0x0BF1A5B8, 1, 1), (0x0E384158, 0, 1), (0x0E7BBAAC, 0, 1),
            (0x0AFAEDF0, 4, 4), (0x0AFAEDF8, OWNER, 8), (0x0E555D6C, 41, 4),
            (0x0AFA9500, 0, 1), (0x0AF08870, 0, 1),
        ):
            g.put(addr(va), val, size)
        g.put(OWNER + 8, 0x55AA)
        g.mock(PUSH, lambda: (g.events.append("push"), g.saved.append(g.dirty), setattr(g, "dirty", False)))
        g.mock(POP, lambda: (g.events.append("pop"), setattr(g, "dirty", g.saved.pop())))

        def color():
            assert g.reg("rdi") == 0 and g.reg("rsi") == 1 and g.get(g.reg("rdx")) == 0x55AA
            assert g.get(OWNER + 0x20, 4) == 44
            g.events.append("color")

        def draw():
            assert g.get(addr(0x0AF08870), 1) == 1 and g.dirty
            g.events.append("draw")

        g.mock(COLOR, color)
        g.mock(DEPTH, lambda: g.events.append("depth"))
        g.mock(0x08F66530, lambda: (g.events.append("acquire"), g.reg("rax", 1)))
        g.mock(0x03E53970, lambda: g.events.append("init"))
        g.mock(0x08F66540, lambda: g.events.append("release"))
        g.mock(DRAW, draw)
        g.run(0x0113EBEF)
        assert g.events == (["peek"] + (["push"] if dirty else []) +
                            ["color", "depth", "mark", "acquire", "init", "release", "draw"] +
                            (["pop"] if dirty else []))
        assert not g.saved and g.dirty


def verify_menu(stage):
    for enabled, pending in ((0, 900), (1, 700), (1, 900)):
        g = Guest(stage)
        g.code(0x08D555D0, 0x60)
        g.reg("rsp", g.sp - 8)
        g.put(g.sp - 8, RETURN)
        g.put(addr(0x0E7BB5A0), enabled, 1)
        g.put(addr(0x0E7BB598), pending)
        g.put(addr(0x0E7BB5E0), 700)
        g.mock(0x1050, lambda: g.events.append("lock"))
        g.mock(0x1000, lambda: g.events.append("unlock"))
        if enabled and pending != 700:
            try:
                g.run(0x08D555D0)
            except UcError as e:
                assert e.errno == UC_ERR_INSN_INVALID and g.reg("rip") == addr(0x08D55610)
            else:
                raise AssertionError("armed W7 should trap")
            assert g.events == ["lock"]
        else:
            g.run(0x08D555D0)
            assert g.events == ["lock", "unlock"]
        assert g.get(addr(0x0E7BB5E0)) == 700


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--staged", type=Path, required=True)
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--stock", type=Path, default=Path("D:/SkylineVice/target/ps5-boot-current/retail.exe"))
    args = ap.parse_args()
    stage = args.staged.read_bytes()
    verify_windows(args.elf.read_bytes(), args.stock.read_bytes(), stage)
    verify_abi(stage)
    verify_startup(stage)
    verify_direct_fade(stage)
    verify_menu(stage)
    print("PASS: 5 checked jumps, 6 exact stamps, 6 fade ABI cases, 12 startup stops, 8 live CMP cases, 3 CPU prefix paths, 2 fade paths, 3 menu reach cases")


if __name__ == "__main__":
    main()
