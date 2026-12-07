"""r53-g1: byte-walk the 64 Weathering tiled consumer calls into 0633D990.

Read-only on the retail ELF. For every `call 0633D990` it recovers the argument
setup (rdi=rbx, esi=r14d, edx=imm, ecx=imm), derives the bin (= edx + ecx, the
0633D990 `r14d` before the `shl 4` that becomes the C09 byte offset), and
checks the order against TILED_ORDER in startup_weathering_pass.rs.

    py -3.12 tools/census/r53_g1_tiled_sites.py <eboot.elf> <worktree> [out.tsv]
"""
import re
import struct
import sys
from pathlib import Path

from capstone import CS_ARCH_X86, CS_MODE_64, Cs

TARGET = 0x0633D990
LO, HI = 0x0633CC00, 0x0633D800


def loader(data):
    p = struct.unpack_from('<Q', data, 32)[0]
    size, count = struct.unpack_from('<HH', data, 54)
    loads = []
    for i in range(count):
        kind, _, off, va, _, length = struct.unpack_from('<IIQQQQ', data, p + i * size)
        if kind == 1:
            loads.append((va, va + length, off))

    def read(va, n):
        for start, end, off in loads:
            if start <= va and va + n <= end:
                return data[off + va - start: off + va - start + n]
        raise ValueError(f'not file-backed {va:#x}')
    return read


def main():
    elf, tree = Path(sys.argv[1]), Path(sys.argv[2])
    out = Path(sys.argv[3]) if len(sys.argv) > 3 else None
    read = loader(elf.read_bytes())
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = False
    insns = list(md.disasm(read(LO, HI - LO), LO))
    rows = []
    for i, ins in enumerate(insns):
        if ins.mnemonic != 'call' or ins.op_str.lower() != hex(TARGET):
            continue
        window = insns[max(0, i - 6):i]
        regs = {}
        for w in window:
            m = re.fullmatch(r'(edx|ecx|esi|rdi), (0x[0-9a-f]+|\d+|r14d|rbx)', w.op_str)
            if w.mnemonic == 'mov' and m:
                regs[m.group(1)] = m.group(2)
            m = re.fullmatch(r'(edx|ecx), \1', w.op_str)
            if w.mnemonic == 'xor' and m:
                regs[m.group(1)] = '0'
        imm = lambda r: int(regs[r], 0)
        assert regs['rdi'] == 'rbx' and regs['esi'] == 'r14d', (hex(ins.address), regs)
        edx, ecx = imm('edx'), imm('ecx')
        rows.append((ins.address, edx, ecx, edx + ecx))
    assert len(rows) == 64, len(rows)
    bins = [r[3] for r in rows]
    assert sorted(bins) == list(range(64)), 'bins are not a permutation of 0..63'
    src = (tree / 'crates/skylinevice-arena-host/src/sched/startup_weathering_pass.rs').read_text()
    body = re.search(r'const TILED_ORDER: \[usize; BINS as usize\] = \[(.*?)\];', src, re.S).group(1)
    rust = [int(x) for x in re.findall(r'\d+', body)]
    same = rust == bins
    print(f'sites={len(rows)} first={rows[0][0]:08X} last={rows[-1][0]:08X} '
          f'permutation=ok TILED_ORDER_matches_ELF={same}')
    if not same:
        for k, (a, b) in enumerate(zip(rust, bins)):
            if a != b:
                print('  first mismatch at call', k, 'rust', a, 'elf', b)
                break
    lines = ['site_elf\tedx\tecx\tbin\tcall_index']
    lines += [f'{a:08X}\t{e}\t{c}\t{b}\t{k}' for k, (a, e, c, b) in enumerate(rows)]
    if out:
        out.write_text('\n'.join(lines) + '\n')
    return 0 if same else 1


if __name__ == '__main__':
    sys.exit(main())
