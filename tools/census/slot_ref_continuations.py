"""Inventory of the null-context slot-ref continuations of the two shared constant publishers.

Contract: docs/engine/boundary-coverage/contracts/null-ctx-constants-and-release.md section 2
(t_38861195). Every direct `E8 rel32` call of

* `00090520` PublishTransientShaderConstantRecord (CN-A, class 3: old ref `ctx+0xDAC0+8*slot`,
  pending word `ctx+0x7080+2*slot`, leaf `009308D0`), and
* `00090C10` UploadAndBindTransientBufferViewDcb (CN-G, class 0: old ref `ctx+0xE780+8*slot`,
  pending word `ctx+0x6200+2*slot`, leaf `0092E0D0`)

is decoded forward from its return. Two shapes exist:

* `call`: the caller loads `rdi = ctx, rsi = slot, rdx = rax` and calls the leaf; the pending
  word is cleared after it (possibly behind an unconditional jmp, possibly with register work in
  between). The lowered window is the 5-byte leaf call.
* `inline`: the leaf is inlined: `mov rax, [C + S*8 + OLD]`, `test rax, rax`, `je L`, segment
  refcount release ending in `dec dword [rcx+rax+0x20]; je <retire>`, `L: mov [C + S*8 + OLD],
  R`, `mov word [C' + S*2 + PENDING], 0`. The lowered window is the publisher return up to and
  including the old-ref load.

For both shapes the null-context arm is the stock path with "no legacy ref" (`rax == 0`): every
register-only instruction on that path is replayed, the old-ref store and the pending-word store
are not (they would store through the null context), and the arm jumps to the instruction after
the pending-word store (the rejoin). Rows whose path holds a store, a call, a conditional branch
other than the old-ref test, or a memory read through the context register fail the generator.

Output: `docs/engine/boundary-coverage/slot-ref-continuations.tsv`, read by
`tools/title-startup/installers/prim/attach_ps5_slot_ref_continuations.py`. Instruction tokens are
`VA:hex:fix` with `fix` = `-` (position independent), `c` (rel32 branch, target = original), or
`r<N>` (rip-relative disp32 at byte N). A `z` token is the synthesized `xor eax, eax` of the
null arm (the old ref the null context does not have).

Window safety: no direct branch of the containing IDA function (`target/rmap/modules/dump/
funcs.tsv`, linear decode) may target the interior of a lowered window.

    py -3.12 -B -I tools/census/slot_ref_continuations.py [eboot.elf] [out.tsv] [funcs.tsv]
"""

from __future__ import annotations

import re
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

import capstone
from capstone import x86_const as X

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ELF = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
DEFAULT_OUT = ROOT / "docs/engine/boundary-coverage/slot-ref-continuations.tsv"
DEFAULT_FUNCS = Path("D:/SkylineVice/target/rmap/modules/dump/funcs.tsv")
ELF_SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
TEXT_FILE = 0x4000
TEXT_SIZE = 0x8F692DC

# publisher -> (class, leaf, old-ref displacement, pending displacement)
PUBLISHERS = {
    0x00090520: ("C3", 0x009308D0, 0xDAC0, 0x7080),
    0x00090C10: ("C0", 0x0092E0D0, 0xE780, 0x6200),
}
# Row notes for continuations whose stock path past the rejoin touches the context again
# (t_e36e5291). Keyed by publisher call VA. `continues into <card> cut <VA>`: the emulation test
# ends the post-rejoin phase at that VA (another card owns the cut there).
POST_REJOIN_NOTES = {
    0x02601B76: "null-ctx stores 02601BB6 02601BBD skipped by post-rejoin cut 02601BAF->02601BC3",
    0x03186FBC: "continues into t_4d7717fa cut 03187017",
}
# Caller-saved registers the leaf call clobbers anyway; callee-saved ones survive it.
_REG64 = {
    "eax": "rax", "ecx": "rcx", "edx": "rdx", "ebx": "rbx", "esi": "rsi", "edi": "rdi", "ebp": "rbp", "esp": "rsp",
    **{f"r{n}d": f"r{n}" for n in range(8, 16)},
}


def reg64(name: str) -> str:
    return _REG64.get(name, name)


@dataclass
class Row:
    publisher_call: int
    cls: str
    kind: str
    site: int
    window: bytes
    ctx: str
    slot: str
    receipt: str
    live: list[str] = field(default_factory=list)
    null: list[str] = field(default_factory=list)
    resume: int = 0
    rejoin: int = 0
    pending_store: int = 0
    note: str = ""

    def tsv(self) -> str:
        return "\t".join((
            f"{self.publisher_call:08X}", f"{self.publisher_call + 5:08X}", self.cls, self.kind,
            f"{self.site:08X}", self.window.hex(), self.ctx, self.slot, self.receipt,
            " ".join(self.live), " ".join(self.null) or "-", f"{self.resume:08X}", f"{self.rejoin:08X}",
            f"{self.pending_store:08X}", self.note or "-",
        ))


HEADER = ("publisher_call\tpublisher_return\tclass\tkind\tsite\twindow\tctx\tslot\treceipt\tlive\tnull"
          "\tresume\trejoin\tpending_store\tnote")


class Code:
    def __init__(self, elf: Path):
        data = elf.read_bytes()
        self.code = data[TEXT_FILE:TEXT_FILE + TEXT_SIZE]
        self.md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        self.md.detail = True

    def insn(self, va: int):
        got = next(self.md.disasm(self.code[va:va + 16], va, 1), None)
        if got is None:
            raise ValueError(f"undecodable instruction at {va:08X}")
        return got

    def calls_to(self, target: int) -> list[int]:
        out = []
        for m in re.finditer(b"\xe8", self.code):
            at = m.start()
            if at + 5 <= len(self.code) and at + 5 + struct.unpack_from("<i", self.code, at + 1)[0] == target:
                out.append(at)
        return out

    def load_functions(self, funcs: Path) -> None:
        """IDA function bounds (`target/rmap/modules/dump/funcs.tsv`: start, end, ...)."""
        import bisect
        rows = []
        for line in funcs.read_text().splitlines():
            parts = line.split("\t")
            if len(parts) >= 2:
                rows.append((int(parts[0], 16), int(parts[1], 16)))
        rows.sort()
        self.funcs = rows
        self._starts = [r[0] for r in rows]
        self._bisect = bisect.bisect_right
        self._targets: dict[int, set[int]] = {}

    def function_of(self, va: int) -> tuple[int, int]:
        k = self._bisect(self._starts, va) - 1
        if k < 0 or not self.funcs[k][0] <= va < self.funcs[k][1]:
            raise ValueError(f"{va:08X} is outside every IDA function")
        return self.funcs[k]

    def branch_targets(self, func: tuple[int, int]) -> set[int]:
        """Direct branch targets of a linear decode of `func` (IDA bounds)."""
        if func[0] not in self._targets:
            targets = set()
            for i in self.md.disasm(self.code[func[0]:func[1]], func[0]):
                if (i.group(X.X86_GRP_JUMP) or i.group(X.X86_GRP_CALL)) and i.operands and i.operands[0].type == X.X86_OP_IMM:
                    targets.add(i.operands[0].imm)
            self._targets[func[0]] = targets
        return self._targets[func[0]]

    def branch_targets_into(self, lo: int, hi: int) -> list[int]:
        """Direct branch targets strictly inside (lo, hi) in the containing function."""
        func = self.function_of(lo)
        return sorted(t for t in self.branch_targets(func) if lo < t < hi)


def token(i, fix: str = "-") -> str:
    return f"{i.address:08X}:{i.bytes.hex()}:{fix}"


def rip_fix(i) -> str:
    for op in i.operands:
        if op.type == X.X86_OP_MEM and op.mem.base == X.X86_REG_RIP:
            return f"r{i.disp_offset}"
    return "-"


def mem_ops(i):
    return [op for op in i.operands if op.type == X.X86_OP_MEM]


def regname(i, r) -> str:
    return reg64(i.reg_name(r)) if r else ""


def is_pending_clear(i, pending: int) -> bool:
    if i.mnemonic != "mov" or len(i.operands) != 2:
        return False
    dst, src = i.operands
    return (dst.type == X.X86_OP_MEM and dst.size == 2 and dst.mem.disp == pending and dst.mem.scale == 2
            and src.type == X.X86_OP_IMM and src.imm == 0)


def writes_memory(i) -> bool:
    if i.mnemonic.startswith(("push", "pop", "call", "ret", "stos", "movs", "rep")):
        return True
    ops = i.operands
    if ops and ops[0].type == X.X86_OP_MEM and i.mnemonic not in ("cmp", "test", "bt"):
        return True
    return False


def replayable(i, ctx_regs: set[str]) -> str | None:
    """None if `i` may be replayed on the null arm, else why not."""
    if i.group(X.X86_GRP_JUMP) or i.group(X.X86_GRP_CALL) or i.group(X.X86_GRP_RET):
        return f"control transfer {i.mnemonic}"
    if writes_memory(i):
        return f"memory write {i.mnemonic} {i.op_str}"
    for op in mem_ops(i):
        if op.mem.base == X.X86_REG_RIP:
            continue
        base = regname(i, op.mem.base)
        index = regname(i, op.mem.index)
        if base in ctx_regs or index in ctx_regs:
            return f"read through the context register: {i.mnemonic} {i.op_str}"
    if i.mnemonic in ("lea",) and any(regname(i, op.mem.base) in ctx_regs for op in mem_ops(i)):
        return f"context-relative address {i.op_str}"
    return None


def origin(i_list, reg: str) -> str:
    """Register holding `reg`'s value at the start of `i_list` (or '?')."""
    mapping: dict[str, str] = {}
    for i in i_list:
        ops = i.operands
        if i.mnemonic == "mov" and len(ops) == 2 and ops[0].type == X.X86_OP_REG and ops[1].type == X.X86_OP_REG and ops[0].size == 8:
            src = regname(i, ops[1].reg)
            mapping[regname(i, ops[0].reg)] = mapping.get(src, src)
        else:
            for r in i.regs_access()[1]:
                mapping[reg64(i.reg_name(r))] = "?"
    return mapping.get(reg, reg)


def scan_inline(code: Code, call: int, cls: str, old: int, pending: int) -> Row:
    ret = call + 5
    prefix = []
    va = ret
    load = None
    for _ in range(8):
        i = code.insn(va)
        ops = i.operands
        if (i.mnemonic == "mov" and len(ops) == 2 and ops[0].type == X.X86_OP_REG and regname(i, ops[0].reg) == "rax"
                and ops[1].type == X.X86_OP_MEM and ops[1].mem.disp == old and ops[1].mem.scale == 8):
            load = i
            break
        prefix.append(i)
        va += i.size
    if load is None:
        raise ValueError(f"{call:08X}: no inline old-ref load")
    ctx_at_load = regname(load, load.operands[1].mem.base)
    slot_at_load = regname(load, load.operands[1].mem.index)
    ctx = origin(prefix, ctx_at_load)
    slot = origin(prefix, slot_at_load)
    if "?" in (ctx, slot) or "rax" in (ctx, slot) or "r11" in (ctx, slot) or "rsp" in (ctx, slot):
        raise ValueError(f"{call:08X}: context/slot registers not recoverable at the window ({ctx}, {slot})")
    # Null path: prefix (register-only), xor eax,eax for the load, then fall through to `test rax,
    # rax; je L` and continue at L.
    null = []
    ctx_regs = {ctx}
    for i in prefix:
        why = replayable(i, ctx_regs)
        if why:
            raise ValueError(f"{call:08X}: prefix {why}")
        null.append(token(i, rip_fix(i)))
    null.append(f"{load.address:08X}:31c0:z")
    va = load.address + load.size
    label = None
    regs_ctx = {ctx_at_load, ctx}
    for _ in range(8):
        i = code.insn(va)
        if i.mnemonic == "test" and i.op_str == "rax, rax":
            nxt = code.insn(va + i.size)
            if nxt.mnemonic != "je":
                raise ValueError(f"{call:08X}: old-ref test not followed by je")
            label = nxt.operands[0].imm
            null.append(token(i))
            break
        why = replayable(i, regs_ctx)
        if why:
            raise ValueError(f"{call:08X}: pre-test {why}")
        null.append(token(i, rip_fix(i)))
        va += i.size
    if label is None:
        raise ValueError(f"{call:08X}: no old-ref test")
    # The release block must end with `dec dword [rcx+rax+0x20]; je <retire>` falling through to L.
    tail = code.code[label - 6:label]
    retire_je = label - 6 if tail[:2] == b"\x0f\x84" else label - 2 if tail[4] == 0x74 else None
    dec_bytes = code.code[retire_je - 4:retire_je] if retire_je is not None else b""
    if retire_je is None or dec_bytes != bytes.fromhex("ff4c0120"):
        raise ValueError(f"{call:08X}: old-ref release `dec [rcx+rax+20h]; je` does not fall through to {label:08X}")
    # From L: old-ref store, register work, pending clear.
    va = label
    store = None
    clear = None
    for _ in range(8):
        i = code.insn(va)
        ops = i.operands
        if (store is None and i.mnemonic == "mov" and len(ops) == 2 and ops[0].type == X.X86_OP_MEM and ops[0].mem.disp == old
                and ops[0].mem.scale == 8 and ops[1].type == X.X86_OP_REG):
            store = i
        elif is_pending_clear(i, pending):
            clear = i
            break
        else:
            why = replayable(i, regs_ctx)
            if why:
                raise ValueError(f"{call:08X}: post-release {why}")
            null.append(token(i, rip_fix(i)))
        va += i.size
    if store is None or clear is None:
        raise ValueError(f"{call:08X}: inline old-ref store / pending clear not found from {label:08X}")
    window = code.code[ret:load.address + load.size]
    live = [token(i, rip_fix(i)) for i in prefix] + [token(load, rip_fix(load))]
    return Row(call, cls, "inline", ret, window, ctx, slot, "rax", live, null, load.address + load.size,
               clear.address + clear.size, clear.address, f"release {label:08X} store {store.address:08X}")


def scan_call(code: Code, call: int, cls: str, leaf: int, pending: int) -> Row:
    ret = call + 5
    va = ret
    leaf_call = None
    for _ in range(10):
        i = code.insn(va)
        if i.mnemonic == "call" and i.operands[0].type == X.X86_OP_IMM and i.operands[0].imm == leaf:
            leaf_call = i
            break
        if i.group(X.X86_GRP_JUMP) or i.group(X.X86_GRP_CALL):
            raise ValueError(f"{call:08X}: control transfer before the leaf call at {va:08X}")
        va += i.size
    if leaf_call is None:
        raise ValueError(f"{call:08X}: no leaf call")
    null = []
    va = leaf_call.address + 5
    clear = None
    note = ""
    for _ in range(24):
        i = code.insn(va)
        if is_pending_clear(i, pending):
            clear = i
            break
        if i.mnemonic == "jmp" and i.operands[0].type == X.X86_OP_IMM:
            note = f"jmp {va:08X}->{i.operands[0].imm:08X}"
            va = i.operands[0].imm
            continue
        why = replayable(i, set())
        if why:
            raise ValueError(f"{call:08X}: after the leaf call {why}")
        null.append(token(i, rip_fix(i)))
        va += i.size
    if clear is None:
        raise ValueError(f"{call:08X}: no pending clear after the leaf call")
    window = code.code[leaf_call.address:leaf_call.address + 5]
    live = [token(leaf_call, "c")]
    return Row(call, cls, "call", leaf_call.address, window, "rdi", "rsi", "rdx", live, null,
               leaf_call.address + 5, clear.address + clear.size, clear.address, note)


def generate(elf: Path, funcs: Path = DEFAULT_FUNCS) -> tuple[list[Row], list[str]]:
    import hashlib
    digest = hashlib.sha256(elf.read_bytes()).hexdigest()
    if digest != ELF_SHA256:
        raise SystemExit(f"{elf}: sha256 {digest}, expected {ELF_SHA256}")
    code = Code(elf)
    code.load_functions(funcs)
    rows, errors = [], []
    for publisher, (cls, leaf, old, pending) in PUBLISHERS.items():
        for call in code.calls_to(publisher):
            try:
                after = code.insn(call + 5)
                first_two = [after, code.insn(after.address + after.size)]
                inline = any(op.type == X.X86_OP_MEM and op.mem.disp == old for i in first_two + [code.insn(first_two[1].address + first_two[1].size)] for op in i.operands)
                row = scan_inline(code, call, cls, old, pending) if inline else scan_call(code, call, cls, leaf, pending)
                hits = code.branch_targets_into(row.site, row.site + len(row.window))
                if hits:
                    raise ValueError(f"{call:08X}: branch target(s) inside the window: {', '.join(f'{h:08X}' for h in hits)}")
                if call in POST_REJOIN_NOTES:
                    row.note = "; ".join(n for n in (row.note, POST_REJOIN_NOTES[call]) if n)
                rows.append(row)
            except ValueError as error:
                errors.append(str(error))
    rows.sort(key=lambda r: r.publisher_call)
    return rows, errors


def main(argv: list[str]) -> int:
    elf = Path(argv[1]) if len(argv) > 1 else DEFAULT_ELF
    out = Path(argv[2]) if len(argv) > 2 else DEFAULT_OUT
    funcs = Path(argv[3]) if len(argv) > 3 else DEFAULT_FUNCS
    rows, errors = generate(elf, funcs)
    for e in errors:
        print("ERROR", e)
    counts = {}
    for r in rows:
        counts[(r.cls, r.kind)] = counts.get((r.cls, r.kind), 0) + 1
    print("rows", len(rows), dict(sorted(counts.items())))
    if errors:
        return 1
    out.write_text(HEADER + "\n" + "".join(r.tsv() + "\n" for r in rows), newline="\n")
    print("wrote", out)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
