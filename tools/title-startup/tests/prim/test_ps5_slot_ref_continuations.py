"""GPU-free checks of the null-context slot-ref continuations (t_38861195).

    py -3.12 -B tools/title-startup/tests/prim/test_ps5_slot_ref_continuations.py [--elf ELF] [--rows N]

Builds the thunks of `installers/prim/attach_ps5_slot_ref_continuations.py` against the retail ELF
image and runs every lowered window in Unicorn **through the caller's rejoin**:

1. inventory: the TSV is regenerated from the ELF and must equal the committed one (331 rows:
   253 + 15 CN-A, 59 + 4 CN-G), every window and rejoin decodes as stated;
2. per row, three runs from the window start with the same register/memory state (the context
   in the context register and wherever the pending-word store takes its base from: a register
   or the frame slot a replayed load reads; the slot in the index registers; receipt 0):
   * reference: the original ELF code with a live context (zeroed old-ref cells), through the
     stock leaf or the inlined release, up to the rejoin;
   * live thunk: same state on the patched image: every register and every non-stack memory
     write equals the reference (the live arm is the stock path);
   * null thunk: context = 0. The null page is unmapped, so any read or write through the null
     context faults the run. The export is called once with (image, publisher return, class,
     slot, legacy ref) on a 16-byte aligned stack, the run reaches the rejoin, and callee-saved
     registers plus every register the replayed path writes equal the reference (a register may
     differ only where the reference holds the context and the null run holds 0);
3. leaf entry cuts: live context replays the stock leaf (old ref stored); null context calls the
   leaf export with (image, class, slot, legacy ref, return address); status 1 returns rax = 0
   to the caller, status 2 is a UD2.

Named contract windows are reported individually: decal 03182B5E (C0), mixed 002EC63A (C3), the
inline C0 02600392 and C3 0249A356, the backward camera rejoin 0196DB02, the flag-carrying
062AFA63. Unicorn has no AVX: the hook models VMOVDQU (register save) and VZEROUPPER and skips
other VEX instructions identically in every run (their bytes and relocations are checked
statically).
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup"))
sys.path.insert(0, str(ROOT / "tools/census"))

import capstone
from capstone import x86_const as CX
from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE, UC_HOOK_MEM_UNMAPPED, UC_HOOK_MEM_WRITE
import unicorn.x86_const as x

from installers.prim import attach_ps5_slot_ref_continuations as srf
import slot_ref_continuations as gen

PE = 0x10000
IMAGE = 0x1_0000_0000
SCENE_RVA = 0x0A00_0000
IAT_RVA = 0x0B00_0000
STUB = 0x4_0000_0000
STACK = 0x5_0000_0000
STACK_SIZE = 0x10000
CTX = 0x6_0000_0000
CTX_SIZE = 0x20000
FILL = 0x3_0000_1000  # value every on-demand data qword holds (a mapped address itself)
SLOT = 5
GPRS = ("rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15")
CALLEE = ("rbx", "rbp", "r12", "r13", "r14", "r15")
NAMED = {0x03182B5E: "decal C0 03182B50", 0x002EC63A: "mixed C3 002EC62C", 0x02600392: "inline C0 0260038D",
         0x0249A356: "inline C3 0249A351", 0x0196DB02: "backward camera rejoin 0196DAF4", 0x062AFA63: "flags 062AFA51"}


def reg(name):
    return getattr(x, "UC_X86_REG_" + name.upper())


class Elf:
    def __init__(self, path: Path):
        self.blob = path.read_bytes()
        phoff, = struct.unpack_from("<Q", self.blob, 32)
        entsize, count = struct.unpack_from("<HH", self.blob, 54)
        self.loads = [struct.unpack_from("<IIQQQQQ", self.blob, phoff + entsize * n) for n in range(count)]

    def page(self, va: int) -> bytes:
        """4 KiB of the image at ELF VA `va` (page aligned): file bytes or zeros."""
        out = bytearray(0x1000)
        for kind, _, offset, start, _, filesz, memsz in self.loads:
            if kind != 1:
                continue
            lo, hi = max(va, start), min(va + 0x1000, start + filesz)
            if lo < hi:
                out[lo - va:hi - va] = self.blob[offset + lo - start:offset + hi - start]
        return bytes(out)

    def read(self, va: int, size: int) -> bytes:
        out = bytearray()
        base = va & ~0xFFF
        while len(out) < (va - base) + size:
            out += self.page(base + len(out))
        return bytes(out[va - base:va - base + size])


class Image:
    """The PE view: ELF pages plus patches and the scene code."""

    def __init__(self, elf: Elf):
        self.elf = elf
        self.patches: dict[int, int] = {}  # PE RVA -> byte
        self.scene = bytearray()

    def read_instructions(self, rva, size):
        return bytes(self.patches.get(rva + k, b) for k, b in enumerate(self.elf.read(rva - PE, size)))

    def app_retarget(self, site, original, target, opcode):
        expected = bytes.fromhex(original)
        assert self.read_instructions(site, len(expected)) == expected, hex(site)
        patch = (opcode + struct.pack("<i", target - site - 5)).ljust(len(expected), b"\x90")
        for k, b in enumerate(patch):
            self.patches[site + k] = b

    def page(self, rva: int, patched: bool) -> bytes:
        if SCENE_RVA <= rva < SCENE_RVA + max(len(self.scene), 1) + 0x1000:
            raw = bytes(self.scene[rva - SCENE_RVA:rva - SCENE_RVA + 0x1000])
            return raw.ljust(0x1000, b"\0")
        if IAT_RVA <= rva < IAT_RVA + 0x1000:
            page = bytearray(0x1000)
            struct.pack_into("<QQ", page, 0, STUB, STUB + 0x100)
            return bytes(page)
        raw = bytearray(self.elf.page(rva - PE)) if rva >= PE else bytearray(0x1000)
        if patched:
            for k in range(0x1000):
                b = self.patches.get(rva + k)
                if b is not None:
                    raw[k] = b
        return bytes(raw)


def iat(name):
    return IAT_RVA + 8 * srf.EXPORTS.index(name)


class Run:
    """One emulation from `start` (absolute) until `stop` (absolute) or a fault."""

    def __init__(self, image: Image, *, patched: bool, ctx_live: bool, status: int = 1, stack: dict[int, int] | None = None):
        self.image, self.patched, self.status = image, patched, status
        self.u = Uc(UC_ARCH_X86, UC_MODE_64)
        self.md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        self.md.detail = True
        self.calls = []
        self.writes = []
        self.mapped = set()
        self.fault = None
        self.ended = None
        u = self.u
        u.mem_map(STACK, STACK_SIZE)
        u.mem_write(STACK, struct.pack("<Q", FILL) * (STACK_SIZE // 8))
        for at, value in (stack or {}).items():
            u.mem_write(at, struct.pack("<Q", value))
        u.mem_map(STUB, 0x1000)
        u.mem_write(STUB, b"\xc3" * 0x200)
        if ctx_live:
            u.mem_map(CTX, CTX_SIZE)  # zeroed: no old refs, pending words to be cleared
        u.hook_add(UC_HOOK_MEM_UNMAPPED, self._unmapped)
        u.hook_add(UC_HOOK_MEM_WRITE, self._write)
        u.hook_add(UC_HOOK_CODE, self._code)

    def _map(self, page):
        if page in self.mapped:
            return
        self.mapped.add(page)
        self.u.mem_map(page, 0x1000)
        if IMAGE <= page < IMAGE + 0x1_0000_0000:
            self.u.mem_write(page, self.image.page(page - IMAGE, self.patched))
        else:
            self.u.mem_write(page, struct.pack("<Q", FILL) * 0x200)

    def _unmapped(self, uc, access, address, size, value, _):
        if address < 0x10_0000:
            self.fault = address
            return False
        for page in range(address & ~0xFFF, address + size, 0x1000):
            self._map(page)
        return True

    def _write(self, uc, access, address, size, value, _):
        if not STACK <= address < STACK + STACK_SIZE:
            self.writes.append((address, size, value & ((1 << (8 * size)) - 1)))

    def _code(self, uc, address, size, _):
        if address == self.stop:
            self.ended = address
            uc.emu_stop()
            return
        if address in (STUB, STUB + 0x100):
            args = {n: uc.reg_read(reg(n)) for n in ("rdi", "rsi", "rdx", "rcx", "r8", "rsp")}
            args["export"] = srf.EXPORTS[0 if address == STUB else 1]
            self.calls.append(args)
            uc.reg_write(reg("rax"), self.status)
            for n in ("rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11"):
                uc.reg_write(reg(n), 0xFEED0000 + len(self.calls))
            return
        if IMAGE <= address < IMAGE + 0x1_0000_0000:
            self._map((address + 16) & ~0xFFF)  # an instruction read crossing into the next page
        raw = bytes(uc.mem_read(address, 16))
        if raw[0] not in (0xC4, 0xC5):
            return
        ins = next(self.md.disasm(raw, address, 1))
        if ins.mnemonic == "vmovdqu" and any(o.type == CX.X86_OP_REG and self.md.reg_name(o.reg).startswith("ymm") for o in ins.operands):
            dst, src = ins.operands
            mem, vec, store = (dst, src, True) if dst.type == CX.X86_OP_MEM else (src, dst, False)
            at = uc.reg_read(reg(self.md.reg_name(mem.mem.base))) + mem.mem.disp
            if store:
                uc.mem_write(at, bytes(32))
            # loads: registers are not modelled (no AVX); nothing to restore
        uc.reg_write(x.UC_X86_REG_RIP, address + ins.size)

    def go(self, start: int, stop: int, regs: dict[str, int], *, return_to: int | None = None):
        self.stop = stop
        u = self.u
        for n, v in regs.items():
            u.reg_write(reg(n), v)
        sp = RSP
        if return_to is not None:
            sp -= 8
            u.mem_write(sp, struct.pack("<Q", return_to))
        u.reg_write(reg("rsp"), sp)
        try:
            u.emu_start(start, 0, count=20000)
        except UcError as error:
            self.error = error
        else:
            self.error = None
        self.final = {n: u.reg_read(reg(n)) for n in GPRS + ("rsp",)}
        self.final["eflags"] = u.reg_read(x.UC_X86_REG_EFLAGS)
        return self


def written_registers(md, tokens):
    out = set()
    for va, raw, fix in tokens:
        ins = next(md.disasm(raw, va, 1))
        for r in ins.regs_access()[1]:
            name = gen.reg64(ins.reg_name(r))
            if name in GPRS:
                out.add(name)
    return out


def flags_written(md, tokens):
    for va, raw, fix in tokens:
        ins = next(md.disasm(raw, va, 1))
        if any(ins.reg_name(r) in ("rflags", "eflags") for r in ins.regs_access()[1]):
            return True
    return False


RBP = STACK + 0xC000
RSP = STACK + 0x8000


def initial(row, ctx_value, elf, md):
    """Window-start state: the context in the context register and wherever the pending-word
    store takes its base from (a register, or the frame slot a replayed load reads), the slot
    index in the index registers, a zero receipt. Returns (registers, frame slots)."""
    regs = {n: 0x2_0000_0000 + k * 0x100_0000 for k, n in enumerate(GPRS)}
    store = next(md.disasm(elf.read(row["pending_store"], 16), row["pending_store"], 1))
    mem = store.operands[0].mem
    base, index = gen.reg64(store.reg_name(mem.base)), gen.reg64(store.reg_name(mem.index))
    frame = {}
    for va, raw, fix in row["null"]:
        ins = next(md.disasm(raw, va, 1))
        ops = ins.operands
        if (ins.mnemonic == "mov" and len(ops) == 2 and ops[0].type == CX.X86_OP_REG and gen.reg64(ins.reg_name(ops[0].reg)) == base
                and ops[1].type == CX.X86_OP_MEM and ins.reg_name(ops[1].mem.base) in ("rbp", "rsp")):
            frame[(RBP if ins.reg_name(ops[1].mem.base) == "rbp" else RSP) + ops[1].mem.disp] = ctx_value
    regs.update({base: ctx_value, index: SLOT})
    if row["kind"] == "call":
        regs.update(rdi=ctx_value, rsi=SLOT, rdx=0)
    else:
        regs.update({row["ctx"]: ctx_value, row["slot"]: SLOT, "rax": 0})
    regs["rbp"] = RBP
    return regs, frame


def check_row(image: Image, row, md) -> list[str]:
    site, rejoin = IMAGE + PE + row["site"], IMAGE + PE + row["rejoin"]
    problems = []
    elf = image.elf
    regs, frame = initial(row, CTX, elf, md)
    ref = Run(image, patched=False, ctx_live=True, stack=frame).go(site, rejoin, regs)
    if ref.ended is None:
        return [f"reference did not reach the rejoin ({ref.error}, fault {ref.fault})"]
    live = Run(image, patched=True, ctx_live=True, stack=frame).go(site, rejoin, regs)
    if live.ended is None:
        problems.append(f"live arm did not reach the rejoin ({live.error})")
    elif live.calls:
        problems.append(f"live arm called the owner: {live.calls}")
    else:
        for n in GPRS + ("rsp",):
            if live.final[n] != ref.final[n]:
                problems.append(f"live {n} {live.final[n]:#x} != stock {ref.final[n]:#x}")
        if live.writes != ref.writes:
            problems.append(f"live memory writes differ: {live.writes[:4]} vs {ref.writes[:4]}")
    regs, frame = initial(row, 0, elf, md)
    null = Run(image, patched=True, ctx_live=False, stack=frame).go(site, rejoin, regs)
    if null.fault is not None:
        problems.append(f"null arm touched the null context at {null.fault:#x}")
    if null.ended is None:
        problems.append(f"null arm did not reach the rejoin ({null.error})")
        return problems
    if len(null.calls) != 1 or null.calls[0]["export"] != srf.CONTINUATION:
        problems.append(f"null arm calls {null.calls}")
    else:
        c = null.calls[0]
        want = (IMAGE, row["publisher_return"], srf.CLASS[row["class"]], SLOT, 0)
        got = (c["rdi"], c["rsi"] & 0xFFFFFFFF, c["rdx"] & 0xFFFFFFFF, c["rcx"], c["r8"])
        if got != want:
            problems.append(f"export args {tuple(map(hex, got))} != {tuple(map(hex, want))}")
        if c["rsp"] % 16 != 8:
            problems.append(f"export entered with rsp {c['rsp']:#x} (not 16-byte aligned at the call)")
    if any(CTX <= a < CTX + CTX_SIZE for a, _, _ in null.writes):
        problems.append("null arm wrote the context")
    # rax: the stock leaf / the inlined "no old ref" path leaves 0, so does the null arm.
    compare = set(CALLEE) | {"rsp", "rax"} | written_registers(md, row["null"])
    for n in sorted(compare):
        a, b = null.final[n], ref.final[n]
        if a != b and not (b == CTX and a == 0):
            problems.append(f"null {n} {a:#x} != stock {b:#x}")
    if flags_written(md, [t for t in row["null"] if t[2] != "z"]):
        mask = 0x8D5  # CF PF AF ZF SF OF
        if (null.final["eflags"] ^ ref.final["eflags"]) & mask:
            problems.append(f"flags {null.final['eflags']:#x} != stock {ref.final['eflags']:#x}")
    return problems


def check_relocations(image: Image, row, thunk_base: int, thunk_end: int, md) -> list[str]:
    """Every copied rip-relative / rel32 instruction in the thunk still targets the original."""
    code = bytes(image.scene[thunk_base - SCENE_RVA:thunk_end - SCENE_RVA])
    problems = []
    originals = {raw: (va, fix) for va, raw, fix in row["null"] + row["live"] if fix not in ("-", "z")}
    for ins in md.disasm(code, thunk_base):
        for raw, (va, fix) in originals.items():
            if len(ins.bytes) == len(raw) and ins.bytes[:2] == raw[:2] and ins.mnemonic == next(md.disasm(raw, PE + va, 1)).mnemonic:
                o = next(md.disasm(raw, PE + va, 1))
                def target(i):
                    if fix == "c":
                        return i.operands[0].imm
                    for op in i.operands:
                        if op.type == CX.X86_OP_MEM and op.mem.base == CX.X86_REG_RIP:
                            return i.address + i.size + op.mem.disp
                if target(ins) != target(o):
                    problems.append(f"relocated {o.mnemonic} {o.op_str} at {va:08X} -> {target(ins):#x} != {target(o):#x}")
    return problems


def check_leaves(image: Image, leaf_bases) -> int:
    cases = 0
    for (name, cls), base in zip(srf.LEAVES, leaf_bases):
        leaf = srf.sym(name)
        entry = IMAGE + PE + leaf
        old = 0xDAC0 if cls == "C3" else 0xE780
        caller = IMAGE + PE + 0x0318_2B63  # any return address inside the image
        # Live context: the stock leaf stores the new ref (old ref 0) and returns.
        live = Run(image, patched=True, ctx_live=True).go(entry, caller, {"rdi": CTX, "rsi": SLOT, "rdx": 0x1234}, return_to=caller)
        assert live.ended == caller and not live.calls, (name, live.error)
        assert struct.unpack("<Q", bytes(live.u.mem_read(CTX + 8 * SLOT + old, 8)))[0] == 0x1234, name
        # Null context, status 1: returns rax = 0 to the caller, stack balanced.
        null = Run(image, patched=True, ctx_live=False, status=1).go(entry, caller, {"rdi": 0, "rsi": SLOT, "rdx": 0}, return_to=caller)
        assert null.ended == caller and null.fault is None, (name, null.error, null.fault)
        c, = null.calls
        assert c["export"] == srf.LEAF_NULL and (c["rdi"], c["rsi"] & 0xFF, c["rdx"], c["rcx"], c["r8"]) == (IMAGE, srf.CLASS[cls], SLOT, 0, caller), c
        assert c["rsp"] % 16 == 8 and null.final["rax"] == 0 and null.final["rsp"] == RSP, name
        # Null context, status 2: focused UD2 inside the thunk.
        stop = Run(image, patched=True, ctx_live=False, status=2).go(entry, caller, {"rdi": 0, "rsi": SLOT, "rdx": 0}, return_to=caller)
        assert stop.ended is None and stop.fault is None and len(stop.calls) == 1, (name, stop.error)
        assert base <= stop.u.reg_read(x.UC_X86_REG_RIP) - IMAGE < base + 0x200, name
        cases += 3
    return cases


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--elf", default="D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
    p.add_argument("--funcs", default=str(gen.DEFAULT_FUNCS))
    p.add_argument("--rows", type=int, default=0, help="only the first N rows (+ the named ones)")
    a = p.parse_args()
    elf_path = Path(a.elf)
    # 1. inventory
    rows_gen, errors = gen.generate(elf_path, Path(a.funcs))
    assert not errors, errors
    committed = srf.TABLE.read_text(encoding="utf-8")
    assert committed == gen.HEADER + "\n" + "".join(r.tsv() + "\n" for r in rows_gen), "slot-ref-continuations.tsv is stale"
    rows = srf.load_rows()
    kinds = {}
    for r in rows:
        kinds[(r["class"], r["kind"])] = kinds.get((r["class"], r["kind"]), 0) + 1
    assert kinds == {("C3", "call"): 253, ("C3", "inline"): 15, ("C0", "call"): 59, ("C0", "inline"): 4}, kinds
    assert set(NAMED) <= {r["site"] for r in rows}, set(NAMED) - {r["site"] for r in rows}
    # install against the ELF view
    elf = Elf(elf_path)
    image = Image(elf)
    bases = {}
    lowered, excluded = srf.install_slot_ref_continuations(image.scene, SCENE_RVA, iat, image.app_retarget, image.read_instructions)
    assert len(lowered) == 331 and not excluded, (len(lowered), excluded)
    # thunk bases: windows are retargeted with E9 rel32 to their thunk
    for r in rows:
        site = PE + r["site"]
        rel, = struct.unpack("<i", bytes(image.patches[site + 1 + k] for k in range(4)))
        bases[r["site"]] = site + 5 + rel
    leaf_bases = []
    for name, _ in srf.LEAVES:
        site = PE + srf.sym(name)
        rel, = struct.unpack("<i", bytes(image.patches[site + 1 + k] for k in range(4)))
        leaf_bases.append(site + 5 + rel)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    ordered = sorted(bases.values()) + [SCENE_RVA + len(image.scene)]
    ends = {b: ordered[k + 1] for k, b in enumerate(ordered[:-1])}
    selected = rows if not a.rows else rows[:a.rows] + [r for r in rows[a.rows:] if r["site"] in NAMED]
    failures = {}
    for r in selected:
        problems = check_relocations(image, r, bases[r["site"]], ends[bases[r["site"]]], md) + check_row(image, r, md)
        if problems:
            failures[r["site"]] = problems
        if r["site"] in NAMED:
            print(f"{'FAIL' if problems else 'ok  '} {NAMED[r['site']]}: window {r['site']:08X} -> rejoin {r['rejoin']:08X}")
    for site, problems in sorted(failures.items()):
        print(f"FAIL {site:08X}: " + "; ".join(problems[:4]))
    leaf_cases = check_leaves(image, leaf_bases)
    if failures:
        print(f"{len(failures)} of {len(selected)} windows failed")
        return 1
    print(f"PASS: inventory 331 rows (TSV current), {len(selected)} windows x (stock reference, live arm, null arm through the rejoin), "
          f"{leaf_cases} leaf entry cases")
    return 0


if __name__ == "__main__":
    sys.exit(main())
