"""Verify r62-drainA: row-189 key-miss drain cannot reach the command-span sinks. Never runs the title.

usage: py -3.12 -B tools/census/r62_drainA_verify.py ELF STOCK_PE STAGED_PE

Every row-189 path from 03C5E130's key-miss arm (03C5E18D -> 021D14A0) to the
renderer command-span sinks (011F7180 rollover and everything below it, 0196D630
-> 00090520, 040A7040, 009308D0) passes one of four calls inside 01963F50 that
are dominated by the taken edge of 01964822 (IDA flowchart, private copy). That
edge needs TLS[-0x20] == RBX == RDI, and on this path RDI is 019654B0's private
0x730-byte stack copy at RBP-0x750. ELF anchors must decode exactly; the stock
PE must match the ELF at RVA = VA + 0x10000; the staged PE is reported per
anchor and the STAGE_REQUIRED anchors must be patched (second line of defence).
"""

import re
import struct
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
import pefile

BIAS = 0x10000
ANCHORS = (
    (0x03C5E130, "cmp edi, 2", "Mode-2 only (row 189 passes mode 2 at 03C5E86A)."),
    (0x03C5E153, "cmp eax, 0x3fffff", "Key miss when the masked asset index is 0x3FFFFF."),
    (0x03C5E18D, "call 0x21d14a0", "Key-miss arm: DrainRetailStreamingCompletions(0xFFFF)."),
    (0x021D15EB, "call 0x11c4f30", "a1 == 0xFFFF reaches the completion walk unconditionally."),
    (0x019654D4, "mov rsi, qword ptr [0xdcca190]", "Camera source cell; null skips evaluation."),
    (0x019654E8, "lea rbx, [rbp - 0x750]", "Private stack copy (frame-local)."),
    (0x019654F4, "mov rdi, rbx", None),
    (0x019654F7, "call 0x8f67840", "memcpy(copy, cell+0x10, 0x730)."),
    (0x01965504, "mov rdi, rbx", "RDI = private copy."),
    (0x01965527, "call 0x1963f50", "Only call between memcpy and the gate besides tanf."),
    (0x01963F7B, "cmp byte ptr [rdi + 0x714], 1", "Inactive camera returns at 01964824."),
    (0x01963F82, "jne 0x1964824", None),
    (0x01963F9F, "mov rbx, rdi", "RBX = camera argument for the gate."),
    (0x01964135, "cmp qword ptr [0xa3e9cc8], 0", "Optional weak hook; its arm rejoins the gate."),
    (0x019650A4, "call 0", None),
    (0x019650A9, "jmp 0x19647fe", None),
    (0x01964807, "cmp qword ptr [rax - 0x20], rbx", "Gate: active camera TLS[-0x20] == camera."),
    (0x0196480E, "mov r14, qword ptr [rax - 0x28]", "Gate: renderer ctx TLS[-0x28] != 0."),
    (0x01964822, "je 0x1964845", "Taken edge dominates every call below."),
    (0x01964824, "mov rax, qword ptr [r12]", "Not taken: stack-guard epilogue, return."),
    (0x01964DF3, "call 0x196d630", "Gated: UpdateCameraConstantBinding -> 00090520 / 011F7180."),
    (0x01964ED6, "call 0x11f7180", "Gated: rollover -> 000227E0/000B44E0/0022AA90/..."),
    (0x01964F98, "call 0x11f7180", "Gated: second rollover."),
    (0x01965101, "call 0x40a7040", "Gated: 040A7040 -> 011F7180."),
    (0x08BBEF40, "mov qword ptr [rax - 0x20], 0", "Worker job dispatch clears the active camera..."),
    (0x08BBEF53, "call qword ptr [r13 + 8]", "...immediately before the job callback."),
)
# Entries the integrated stage must keep patched (span thunk / focused stop).
STAGE_REQUIRED = (0x011F7180, 0x000B44E0, 0x0196D630)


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
    m = re.search(r"\[rip ([+-]) (0x[0-9a-f]+)\]", op)
    if m:
        disp = int(m.group(2), 16) * (1 if m.group(1) == "+" else -1)
        op = op.replace(m.group(0), f"[{ins.address + ins.size + disp:#x}]")
    return f"{ins.mnemonic} {op}".strip(), ins.size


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
              + ("" if ok else f" expected {expected!r}") + ("" if stock_ok else " stock-PE-mismatch")
              + (f"  # {role}" if role else ""))
    for va in STAGE_REQUIRED:
        patched = sg(va + BIAS, 6) != rd(va, 6)
        if not patched:
            failures += 1
        print(f"{'OK ' if patched else 'BAD'} {va:08X} stage entry {'patched' if patched else 'STOCK'}"
              f" ({sg(va + BIAS, 6).hex()})")
    total = len(ANCHORS) + len(STAGE_REQUIRED)
    print(f"{total - failures}/{total} anchors verified")
    return 1 if failures else 0


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    sys.exit(main(*sys.argv[1:]))
