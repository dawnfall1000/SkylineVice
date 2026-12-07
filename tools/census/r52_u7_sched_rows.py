#!/usr/bin/env python3
"""r52-u7: enumerate regular scheduler row registrars 181..220 (offline, ELF only).

Row ordinal convention follows r52-u8: the registration function at 0x037999C0 ends with
the row-252 tail jmp (0x03799E90 -> 041E0D60); rows count backwards over the ordered
call/jmp sequence. Row 180/181 are anchored against known callbacks 064E8D00 / 06DA1160.
"""
import argparse, hashlib, sys
from pathlib import Path
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG, X86_REG_RIP

ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
DIRECT = 0x0283DB90
WRAPPED = 0x03796C10
START, END = 0x037999C0, 0x03799E95

cs = Cs(CS_ARCH_X86, CS_MODE_64); cs.detail = True

def dis(e, va, n):
    return list(cs.disasm(e[va + 0x4000:va + 0x4000 + n], va))

def tgt(i):
    return i.operands[0].imm if i.operands and i.operands[0].type == X86_OP_IMM else None

def body(e, start, n=0x400):
    out = []
    for i in dis(e, start, n):
        out.append(i)
        if i.mnemonic in ('ret', 'int3'):
            break
    return out

def calls_of(code):
    return [(i.address, i.mnemonic, tgt(i)) for i in code if i.mnemonic in ('call', 'jmp') and tgt(i) is not None]

def identify(e, reg):
    code = body(e, reg)
    # follow a lone tail jmp to the real registrar
    res = []
    for j, i in enumerate(code):
        t = tgt(i)
        if i.mnemonic != 'call' or t not in (DIRECT, WRAPPED):
            continue
        arg = 'esi' if t == DIRECT else 'edi'
        pre = code[max(0, j - 30):j]
        h = [x for x in pre if x.mnemonic == 'mov' and len(x.operands) == 2 and x.operands[0].type == X86_OP_REG
             and x.reg_name(x.operands[0].reg) == arg and x.operands[1].type == X86_OP_IMM]
        leas = [x.address + x.size + x.operands[1].mem.disp for x in pre if x.mnemonic == 'lea'
                and x.operands[1].type == X86_OP_MEM and x.operands[1].mem.base == X86_REG_RIP]
        res.append((i.address, t, (h[-1].operands[1].imm & 0xFFFFFFFF) if h else None,
                    [l for l in leas if l != 0x12D0], len(code)))
    return res, code

def main():
    ap = argparse.ArgumentParser(); ap.add_argument('elf', type=Path)
    a = ap.parse_args()
    e = a.elf.read_bytes()
    assert hashlib.sha256(e).hexdigest() == ELF_SHA
    seq = [(ad, m, t) for ad, m, t in calls_of(dis(e, START, END - START)) if ad <= 0x03799E90]
    assert seq[-1][0] == 0x03799E90 and seq[-1][2] == 0x041E0D60
    n = len(seq)
    print('row\tcaller\tregistrar\thash\tcallbacks\tappend\tnote')
    for k, (ad, m, t) in enumerate(seq):
        row = 252 - (n - 1 - k)
        if not (178 <= row <= 222):
            continue
        r, code = identify(e, t)
        if not r:
            print(f'{row}\t{ad:08X}\t{t:08X}\t\t\t\tno-direct-append len={len(code)}'); continue
        for ap_, tt, h, cbs, ln in r:
            print(f'{row}\t{ad:08X}\t{t:08X}\t{h if h is None else format(h,"08X")}\t{",".join(f"{c:08X}" for c in cbs)}\t{ap_:08X}\t{"wrapped" if tt==WRAPPED else "direct"} appends={len(r)}')
main()
