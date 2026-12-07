"""Offline byte/operand receipts for the r56-a3 scheduler census."""
from pathlib import Path
import sys

import capstone as cs
import numpy as np

from r25_witness_gen import Elf, Pe

ROOT = Path('D:/SkylineVice')


def disassembler():
    md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
    md.detail = True
    return md


def rip_candidates(elf, cell):
    """Find RIP-disp32 encodings ending at EIP, or with an immediate after it.

    This is a byte search, not proof of instruction boundaries. Confirm the
    containing basic block before claiming a writer.
    """
    md = disassembler()
    for va, off, size, flags in elf.segs:
        raw = memoryview(elf.b)[off:off + size]
        if len(raw) < 15 or not flags & 1:
            continue
        for base in range(0, len(raw) - 3, 1 << 20):
            end = min(base + (1 << 20), len(raw) - 3)
            pos = np.arange(base, end, dtype=np.int32)
            disps = np.ndarray((len(pos),), dtype='<i4', buffer=raw, offset=base, strides=(1,))
            after = disps + pos + va + 4
            for tail in (0, 1, 2, 4):
                for p in pos[after == cell - tail]:
                    if p < 2 or raw[p-1] & 0xC7 != 5:
                        continue
                    for back in range(2, min(int(p), 10)+1):
                        k = int(p) - back
                        ins = next(md.disasm(raw[k:k+15], va+k, count=1), None)
                        if not ins or ins.address + ins.size + ins.disp != cell or ins.disp_offset != back:
                            continue
                        if any(o.type == cs.x86.X86_OP_MEM and o.mem.base == cs.x86.X86_REG_RIP for o in ins.operands):
                            yield ins


def main():
    elf = Elf(ROOT / '_decomp/ps5-retail/eboot.elf')
    pe = Pe(ROOT / 'target/wk-integ-r21/retail.exe')
    md = disassembler()
    for arg in sys.argv[1:]:
        if arg.startswith('@'):
            for i in rip_candidates(elf, int(arg[1:], 16)):
                print(f'{i.address:08X} {i.bytes.hex():25s} {i.mnemonic} {i.op_str}')
            continue
        a, _, b = arg.partition(':')
        va = int(a, 16)
        size = int(b, 16) - va if b else 15
        for i in md.disasm(elf.read(va, size), va, count=0 if b else 1):
            staged = pe.read(i.address + 0x10000, i.size)
            suffix = '' if staged == bytes(i.bytes) else f' PE={staged.hex() if staged else "unbacked"}'
            print(f'{i.address:08X} {i.bytes.hex():25s} {i.mnemonic} {i.op_str}{suffix}')


if __name__ == '__main__':
    main()
