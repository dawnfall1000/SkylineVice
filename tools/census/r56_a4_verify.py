"""Verify r56-a4 child-lane and aggregate-reader anchors offline. Never runs the title.

usage: py -3.12 -B tools/census/r56_a4_verify.py ELF STOCK_PE STAGED_PE
ELF anchors must decode exactly; the stock PE must match the ELF bytes at
RVA = VA + 0x10000. The staged PE is reported per anchor (stock/patched).
"""

import struct
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
import pefile

BIAS = 0x10000
# (ELF VA, expected "mnemonic op_str" with rip operands resolved, role)
ANCHORS = (
    (0x08504FB7, "mov byte ptr [0xe3cf378], 0x1f",
     "Child aggregate lane bitmap initialized to five free lanes (bits 0..4)."),
    (0x03B2A276, "lea r14, [rbx + 0x121b0]",
     "Child ctor 03B2A240: lane record at child+121B0."),
    (0x03B2A28F, "mov cl, byte ptr [0xe3cf378]",
     "Claim lowest free lane bit."),
    (0x03B2A2A2, "lock cmpxchg byte ptr [0xe3cf378], sil",
     "Atomic clear of the claimed bit."),
    (0x03B2A2B7, "lzcnt eax, eax", "Lane = (lzcnt32(bit) - 24) ^ 15 = 8 + k."),
    (0x03B2A2BB, "add eax, -0x18", None),
    (0x03B2A2BE, "xor al, 0xf", "Empty bitmap yields lane 7, never 13..15."),
    (0x03B2A2C3, "call 0x3b2a180", None),
    (0x03B2A180, "mov byte ptr [rdi + 0x38], sil",
     "Lane stored at child+121B0+38 = child+121E8."),
    (0x08536AA9, "mov al, byte ptr [rdi + 0x121e8]", "Child dtor reads its lane."),
    (0x08536ABD, "lock or byte ptr [0xe3cf378], al", "Release lane bit."),
    (0x08536BAD, "lock or byte ptr [0xe3cf378], al", "Second dtor releases lane bit."),
    (0x08BD1457, "mov dword ptr [0xe6b6520], 4",
     "Worker setup creates four workers on the creation path."),
    (0x08BD149A, "mov cl, byte ptr [0xe7bbb11]", "Child-ACB enable byte."),
    (0x08BD163B, "call 0x3b2a240", "Only call of the child ctor."),
    (0x0000008F, "lea ecx, [rax - 8]", "sub_70: lanes 8..12 select the aggregate ring."),
    (0x00000092, "cmp cl, 4", None),
    (0x000000BF, "mov rcx, qword ptr [0xe3beef8]", "Aggregate ring object."),
    (0x000000D9, "mov r14, qword ptr [r12 + rax + 0x200]", "Retired cursor."),
    (0x00255CE2, "lea ecx, [rax - 8]", "sub_255CC0 aggregate branch."),
    (0x00255D0A, "mov rax, qword ptr [r12 + rdx + 0x200]",
     "Returns untagged retired cursor at 00255EBA when already retired."),
    (0x0158DA5D, "mov rdi, qword ptr [r13 + rax + 0x208]", "Aggregate issue cursor."),
    (0x0158DA76, "mov qword ptr [r13 + rax + 0x208], rcx", "Issue cursor advance."),
    (0x0158DA9A, "mov rbx, qword ptr [r13 + rax + 0x200]",
     "Issue waits while 64 tickets are unretired."),
    (0x012DADE5, "mov r12, qword ptr [0xe3beef8]",
     "Zero-payload close uses the same stock ring (null on native)."),
    (0x012DAE1F, "lock cmpxchg16b xmmword ptr [rdi]", "Old modulo-64 slot check."),
)


def elf_reader(path):
    data = open(path, "rb").read()
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    phnum = struct.unpack_from("<H", data, 0x38)[0]
    segs = []
    for i in range(phnum):
        p_type, _, off, va, _, fsz, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + 56 * i)
        if p_type == 1:
            segs.append((va, off, fsz))

    def rd(va, n):
        for s, o, f in segs:
            if s <= va < s + f:
                return data[o + va - s:o + va - s + n]
        raise KeyError(hex(va))
    return rd


def pe_reader(path):
    pe = pefile.PE(path, fast_load=True)
    return lambda rva, n: pe.get_data(rva, n)


def text(md, code, va):
    ins = next(md.disasm(code, va), None)
    if ins is None:
        return None, 0
    op = ins.op_str
    if "rip + " in op or "rip - " in op:
        import re
        m = re.search(r"\[rip ([+-]) (0x[0-9a-f]+)\]", op)
        disp = int(m.group(2), 16) * (1 if m.group(1) == "+" else -1)
        op = op.replace(m.group(0), f"[{ins.address + ins.size + disp:#x}]")
    return f"{ins.mnemonic} {op}", ins.size


def main(elf, stock, staged):
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    rd, st, sg = elf_reader(elf), pe_reader(stock), pe_reader(staged)
    failures = 0
    for va, expected, role in ANCHORS:
        code = rd(va, 16)
        got, size = text(md, code, va)
        ok = got == expected
        stock_ok = st(va + BIAS, size) == code[:size]
        state = "stock" if sg(va + BIAS, size) == code[:size] else "patched"
        if not (ok and stock_ok):
            failures += 1
        print(f"{'OK ' if ok and stock_ok else 'BAD'} {va:08X} {got!r} stage={state}"
              + ("" if ok else f" expected {expected!r}") + ("" if stock_ok else " stock-PE-mismatch"))
    print(f"{len(ANCHORS) - failures}/{len(ANCHORS)} anchors verified")
    return 1 if failures else 0


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    sys.exit(main(*sys.argv[1:]))
