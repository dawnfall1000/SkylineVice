"""Linear MainView branch inventory. Include cold blocks without inferring execution."""
import csv
import struct
from itertools import zip_longest

import capstone
from capstone import x86_const as x86

if __package__:
    from .mainview_sites import START, END, sources
else:
    from mainview_sites import START, END, sources


HEADER = "site mnemonic arm target disposition execution".split()
UNCONDITIONAL = {x86.X86_INS_JMP, x86.X86_INS_LJMP}
# LOOP and transaction abort transfers can be tagged as relative only.
RELATIVE = {x86.X86_INS_LOOP, x86.X86_INS_LOOPE, x86.X86_INS_LOOPNE, x86.X86_INS_XBEGIN}


def decode(elf, end=END):
    elf.seek(START + 0x4000)
    code = elf.read(end - START)
    if not code or len(code) != end - START:
        raise ValueError("truncated main-view body")
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    decoder.detail = True
    starts = set()
    branches = []
    cursor = START
    for inst in decoder.disasm(code, START):
        if inst.address != cursor:
            raise ValueError(f"gap in main-view body at {cursor:08X}")
        starts.add(cursor)
        cursor += inst.size
        if inst.id not in RELATIVE and not inst.group(capstone.CS_GRP_JUMP):
            continue
        operands = inst.operands
        direct = len(operands) == 1 and operands[0].type == capstone.CS_OP_IMM
        target = operands[0].imm if direct else inst.op_str
        fallthrough = None if inst.id in UNCONDITIONAL else cursor
        branches.append((inst.address, inst.mnemonic, target, fallthrough))
    if cursor != end:
        raise ValueError(f"incomplete main-view instruction at {cursor:08X}")
    return branches, starts, end


def unlit_cases(elf, decoded):
    # ReadUnlitBoxShapeSelector in canonical retail. The unsigned ja default
    # already has its own taken edge. Keep each selector even for equal targets.
    branches, starts, end = decoded
    selector, jump = 0x036B7DEA, 0x036B7E0C
    elf.seek(selector + 0x4000)
    code = elf.read(jump + 2 - selector)
    if code != bytes.fromhex("8b43544883f8030f87ae090000488d0d167967064c8b35c31ed306486304814801c8ffe0"):
        raise ValueError("unlit shape selector changed")
    table = 0x036B7DFE + struct.unpack_from("<i", code, 16)[0]
    # Retail rodata PT_LOAD maps 08F6C000 to file offset 08F70000.
    elf.seek(table + 0x4000)
    raw = elf.read(16)
    if len(raw) != 16:
        raise ValueError("truncated shape table")
    targets = tuple(table + n for n in struct.unpack("<4i", raw))
    if not all(t in starts for t in targets):
        raise ValueError("invalid shape destination")
    index = branches.index((jump, "jmp", "rax", None))
    result = branches.copy()
    result[index] = (jump, "jmp", targets, None)
    return result, starts, end


def edges(branches, starts, end):
    for site, op, target, fallthrough in branches:
        arms = (("jump", target),) if fallthrough is None else (
            ("taken", target), ("fallthrough", fallthrough))
        if isinstance(target, tuple):
            arms = tuple((f"case_{i}", dst) for i, dst in enumerate(target))
        for arm, destination in arms:
            if isinstance(destination, str):
                label, status = destination, "unresolved"
            else:
                label = f"{destination:08X}"
                if destination in starts:
                    status = "internal"
                elif START <= destination < end:
                    status = "invalid"
                else:
                    status = "external"
            yield [f"{site:08X}", op, arm, label, status, "unknown"]


def check(decoded, rows):
    branches, starts, end = decoded
    conditional = sum(fallthrough is not None for _, _, _, fallthrough in branches)
    total = unresolved = 0
    for expected, actual in zip_longest(edges(branches, starts, end), rows):
        if expected != actual:
            raise ValueError(f"main-view branch mismatch at edge {total}: {expected} vs {actual}")
        total += 1
        unresolved += actual[4] in ("unresolved", "invalid")
    extra = sum(len(target) - 1 for _, _, target, _ in branches if isinstance(target, tuple))
    if total != len(branches) + conditional + extra:
        raise ValueError("incomplete main-view branch inventory")
    return dict(conditional=conditional, unconditional=len(branches) - conditional,
                edges=total, unresolved=unresolved, extra_cases=extra)


def audit(root, repo):
    with sources(repo)[2].open("rb") as elf:
        decoded = unlit_cases(elf, decode(elf))
    report = root / "mainview_branches.tsv"
    with report.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(HEADER)
        writer.writerows(edges(*decoded))
    with report.open(encoding="utf-8", newline="") as stream:
        reader = csv.reader(stream, delimiter="\t", strict=True)
        if next(reader, None) != HEADER:
            raise ValueError("invalid main-view branch header")
        return check(decoded, reader)
