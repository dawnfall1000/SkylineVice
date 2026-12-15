"""Identify one-hop jumps at Engine Map entries in the original retail ELF."""

import hashlib
import json
import struct
import sys
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86_const import (
    X86_INS_ENDBR64, X86_INS_JMP, X86_OP_IMM, X86_OP_MEM, X86_REG_RIP,
)

ELF = Path(__file__).resolve().parents[2] / "_decomp/ps5-retail/eboot.elf"
SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"


def load_ranges(elf):
    if len(elf) < 64 or elf[:6] != b"\x7fELF\x02\x01":
        raise ValueError("Expected a little-endian ELF64 image")
    table, = struct.unpack_from("<Q", elf, 32)
    stride, count = struct.unpack_from("<HH", elf, 54)
    if stride < 56 or table + count * stride > len(elf):
        raise ValueError("Invalid program header table")
    code, memory = [], []
    for index in range(count):
        kind, flags, offset, va, _, size, mapped, _ = struct.unpack_from("<II6Q", elf, table + index * stride)
        if kind != 1:
            continue
        if size > mapped or offset + size > len(elf):
            raise ValueError("Invalid load segment")
        memory.append((va, va + mapped))
        if flags & 1:
            code.append((va, va + size, offset))
    return code, memory


def redirects(elf, entries):
    if hashlib.sha256(elf).hexdigest() != SHA256:
        raise ValueError("Wrong PS5 retail ELF digest")
    code, memory = load_ranges(elf)
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    names = set()
    for entry in entries:
        va = entry["va"]
        if type(va) is not int or va < 0:
            raise ValueError("Expected an unsigned integer ELF VA")
        if entry["kind"] in {"function", "site"}:
            names.add(va)
    for va in sorted(names):
        matches = [(offset + va - start, end - va) for start, end, offset in code if start <= va < end]
        if len(matches) != 1:
            continue
        offset, available = matches[0]
        # Never scan forward past a prologue, a conditional, or padding.
        instructions = decoder.disasm(elf[offset:offset + min(available, 10)], va, count=2)
        insn = next(instructions, None)
        if insn and insn.id == X86_INS_ENDBR64:
            insn = next(instructions, None)
        if not insn or insn.id != X86_INS_JMP or len(insn.operands) != 1:
            continue
        op = insn.operands[0]
        if op.type == X86_OP_IMM and insn.bytes[0] in (0xEB, 0xE9):
            target = op.imm
            if va <= target < insn.address + insn.size:
                continue
            if sum(start <= target < end for start, end, _ in code) == 1:
                yield [va, "jump", target]
        elif (op.type == X86_OP_MEM and op.size == 8 and op.mem.base == X86_REG_RIP
              and not op.mem.index and not op.mem.segment and insn.bytes[:2] == b"\xff\x25"):
            # The loader can replace the slot value. Only its address is static.
            slot = insn.address + insn.size + op.mem.disp
            if sum(start <= slot and slot + 8 <= end for start, end in memory) == 1:
                yield [va, "indirect-slot", slot]


if __name__ == "__main__":
    json.dump(list(redirects(ELF.read_bytes(), json.load(sys.stdin))), sys.stdout, separators=(",", ":"))
