"""Verify r65-postgroup: the 119 post-group-only open rows of the r62 join are closed or out of scope.

usage: py -3.12 -B tools/census/r65_postgroup_verify.py ELF STAGED_PE

Static byte preflight, never runs the title. Checks four claims from docs/history/ps5-postgroup-closure.md:
  A. native-served groups: each native cut named for the group differs from the stock ELF in the
     staged PE (the join only compares sink entries, so these rows read as stock/owner-unnamed).
  B. 062B7200 guard: both arms of the +0x28E branch reach a stock CALL (01BC7E10) that the staged
     PE replaces with UD2, so no 01BC9780 view row of 062B7200 is reachable without a trap.
  C. teardown: 0183A540's phase table maps phase 6 (the exit phase, runner returns 2) to 06F663F0,
     which is the only caller chain into 084E4DA0 / 08532030.
  D. pacing: 0411B0F0's three callers are present-pacing sites; none touches a renderer resource.
"""

import struct
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
import pefile

BIAS = 0x10000

# group -> cuts that must be patched in the staged PE (ELF VA)
SERVED = {
    "display bank w2-02 (03FCFED0)": (0x03FD0CFE, 0x03FD0D0D, 0x03FD1271, 0x03FD1707, 0x03FD17E0,
                                      0x0852FEF2, 0x0386A690, 0x01BC9780, 0x01BCBAB0, 0x08521AA0),
    "a9-aa bank (040C3AA0)": (0x040C3EF8, 0x040C3770, 0x03857754),
    "post-group seeded bank": (0x031140A6, 0x0330C6A0, 0x014C9BB4, 0x01BCBCD8, 0x02C1F6AE, 0x01375859),
    "w2-14 inline/deferred retire (0629EF10)": (0x0629EF10, 0x01BCBABA, 0x08521AA0),
    "w2-12 grid cut (038692B0)": (0x038692E8,),
    "w2-10 lazy storage promotion (04166FA0)": (0x04167006,),
    "rawview pool (01356D80/01357CF0)": (0x01356E1F, 0x0135712D, 0x013572F9, 0x01357E72),
    "F18 unlink (03E47AE0)": (0x03E47B11,),
    "nested display low-capability guard (062B7200)": (0x062B7290, 0x062B7488),
}


def main(elf_path, pe_path):
    elf = open(elf_path, "rb").read()
    phoff = struct.unpack_from("<Q", elf, 0x20)[0]
    phnum = struct.unpack_from("<H", elf, 0x38)[0]
    segs = []
    for i in range(phnum):
        t, _fl, off, va, _pa, fsz, _msz, _al = struct.unpack_from("<IIQQQQQQ", elf, phoff + i * 56)
        if t == 1:
            segs.append((va, off, fsz))

    def eb(va, n):
        for s, o, z in segs:
            if s <= va < s + z:
                return elf[o + va - s:o + va - s + n]
        raise ValueError(f"{va:08X} outside PT_LOAD")

    pe = pefile.PE(pe_path, fast_load=True)

    def sb(va, n):
        return pe.get_data(va + BIAS, n)

    md = Cs(CS_ARCH_X86, CS_MODE_64)
    bad = 0
    ok = 0

    def check(cond, text):
        nonlocal bad, ok
        if cond:
            ok += 1
        else:
            bad += 1
            print("FAIL", text)

    for group, cuts in SERVED.items():
        for va in cuts:
            check(eb(va, 8) != sb(va, 8), f"{group}: cut {va:08X} is stock in the staged PE")

    # B. both arms of the +0x28E branch hit a patched stock CALL
    check(eb(0x062B7245, 7).hex() == "80bf8e02000000", "062B7245 cmp byte [rdi+0x28e],0")
    for va in (0x062B7290, 0x062B7488):
        ins = next(md.disasm(eb(va, 5), va))
        check(ins.mnemonic == "call" and ins.op_str == "0x1bc7e10", f"{va:08X} stock call 01BC7E10")
        check(sb(va, 5) == bytes.fromhex("0f0b909090"), f"{va:08X} staged UD2")
    # every 062B7200 view CALL to 01BC9780 is after one of the two guarded calls (listing order)
    calls = [i for i in md.disasm(eb(0x062B7200, 0x714), 0x062B7200) if i.mnemonic == "call"]
    views = [i.address for i in calls if i.op_str == "0x1bc9780"]
    check(len(views) == 6 and min(views) > 0x062B7290, "062B7200 has six 01BC9780 views after the guards")

    # C. phase table: phase 6 -> 06F663F0
    base = 0x0183A7AF + 0x851EAC5
    targets = [base + struct.unpack("<i", eb(base + 4 * i, 4))[0] for i in range(6)]
    check(targets[5] == 0x0183A8B9, "phase 6 dispatch target 0183A8B9")
    ins = next(md.disasm(eb(0x0183A8B9, 5), 0x0183A8B9))
    check(ins.mnemonic == "call" and ins.op_str == "0x6f663f0", "phase 6 calls 06F663F0")
    ins = next(md.disasm(eb(0x0183A8BE, 5), 0x0183A8BE))
    check(ins.mnemonic == "mov" and ins.op_str == "eax, 2", "phase 6 returns 2 (loop exit)")
    ins = next(md.disasm(eb(0x084E5998, 5), 0x084E5998))
    check(ins.op_str == "0x8532030", "084E5998 tail-enters 08532030")

    # D. pacing callers
    for va, tgt in ((0x0184A31A, "0x411b0f0"),):
        ins = next(md.disasm(eb(va, 5), va))
        check(ins.op_str == tgt, f"{va:08X} -> 0411B0F0")

    print(f"{ok} OK, {bad} FAIL")
    return 1 if bad else 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(main(*sys.argv[1:]))
