"""Emit Engine Map anchors for statically verified scheduler registrations.

Run with py -3.12 -B community-site/scripts/scheduler-anchors.py from the repo.
The rmap dump supplies candidate functions. The original ELF supplies the
registration arguments. Only the hash and the lookup procedure are public.
"""

import hashlib
import json
import sys
from collections import Counter
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86_const import X86_OP_IMM, X86_REG_RIP


ROOT = Path(__file__).resolve().parents[2]
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
DUMP = ROOT / "target/rmap/modules/dump"
APPEND = 0x03796C10
TEXT_OFFSET = 0x4000


def rows(name):
    with (DUMP / name).open(encoding="utf-8") as source:
        for line in source:
            if line.strip():
                yield line.rstrip("\r\n").split("\t")


def row_hash(block):
    for ins in reversed(block):
        if ins.mnemonic == "mov" and ins.op_str.startswith("edi, ") and ins.operands[1].type == X86_OP_IMM:
            return ins.operands[1].imm & 0xFFFFFFFF
        if any(ins.reg_name(reg) in {"rdi", "edi", "di", "dil"} for reg in ins.regs_access()[1]):
            break
    return None


def callback(block):
    # The second LEA into RCX is a different field. Require the complete
    # record copy and the preceding save of the first RCX, with no gaps.
    tail = [
        ("lea", "rcx, [rip "),
        ("mov", "edi, "),
        ("xor", "esi, esi"),
        ("mov", "rax, qword ptr [r14]"),
        ("mov", "qword ptr [rbp - 0x20], rax"),
        ("mov", "qword ptr [rbp - 0x40], rdx"),
        ("mov", "qword ptr [rbp - 0x38], rcx"),
        ("lea", "rdx, [rip "),
        ("lea", "rcx, [rip "),
        ("mov", "qword ptr [rbp - 0x30], rdx"),
        ("mov", "qword ptr [rbp - 0x28], rcx"),
        ("vmovups", "ymm0, ymmword ptr [rbp - 0x40]"),
        ("vmovups", "ymmword ptr [rsp], ymm0"),
    ]
    if len(block) < len(tail):
        return None
    instructions = block[-len(tail):]
    for ins, (mnemonic, operands) in zip(instructions, tail):
        if ins.mnemonic != mnemonic or not ins.op_str.startswith(operands):
            return None
    lea = instructions[0]
    mem = lea.operands[1].mem
    if mem.base == X86_REG_RIP and not mem.index:
        return lea.address + lea.size + mem.disp
    return None


def registrations(elf, functions):
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    for caller, target, kind, count in rows("calls.tsv"):
        if kind != "c" or int(target, 16) != APPEND:
            continue
        start = int(caller, 16)
        code = elf[TEXT_OFFSET + start:TEXT_OFFSET + functions[start]]
        block = []
        found = 0
        for ins in decoder.disasm(code, start):
            if ins.mnemonic == "call":
                dest = ins.operands[0]
                if dest.type == X86_OP_IMM and dest.imm == APPEND:
                    found += 1
                    yield start, row_hash(block), callback(block)
            if ins.mnemonic.startswith(("call", "j", "ret", "loop")):
                block.clear()
            else:
                block.append(ins)
        if found != int(count):
            raise ValueError(f"Unverified scheduler call count in {start:08X}: {found} of {count}")


def anchors(regs, functions):
    # Count hash collisions even when another layout prevents recovering
    # the corresponding callback. Never guess which registration to follow.
    hashes = Counter(key for _, key, _ in regs)
    targets = Counter(va for caller, _, cb in regs for va in (caller, cb))
    for caller, key, cb in regs:
        if not key or hashes[key] != 1 or cb not in functions:
            continue
        steps = [
            f"Search for the scheduler row hash 0x{key:08X} loaded into EDI.",
            "Find the row append call that takes this hash and a 32-byte record copied to the stack. "
            "The record's second pointer is a RIP-relative function address saved before RCX is reused.",
        ]
        for va, action in (
            (caller, "Open the function containing this registration."),
            (cb, "Follow the second pointer in the record to the row callback."),
        ):
            if targets[va] == 1:
                yield {"va": va, "type": "constant", "steps": [*steps, action]}


def main():
    elf = ELF.read_bytes()
    if hashlib.sha256(elf).hexdigest() != SHA256:
        raise ValueError("Unexpected PS5 retail ELF")
    functions = {int(start, 16): int(end, 16) for start, end, *_ in rows("funcs.tsv")}
    regs = list(registrations(elf, functions))
    result = sorted(anchors(regs, functions), key=lambda entry: entry["va"])
    if not any(entry["va"] == 0x069A1160 for entry in result):
        raise ValueError("Missing reference registration for scheduler row 181")
    json.dump(result, sys.stdout)


if __name__ == "__main__":
    main()
