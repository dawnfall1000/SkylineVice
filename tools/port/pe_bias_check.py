"""Verify the ELF VA -> PE RVA bias of a relinked image (the resolved table assumes pe_bias=0x10000).

Samples windows across every file-backed ELF PT_LOAD and compares them with the PE at VA + bias.
The relinker rewrites some instructions (fs: accesses, import thunks), so a few windows may differ;
a correct bias matches the overwhelming majority, a wrong one matches ~none.

usage: py -3.12 -I tools/port/pe_bias_check.py <eboot.elf> <retail.exe> [--bias 0x10000] [--samples 2000]
"""
import argparse
import struct
import sys
from pathlib import Path


def pe_reader(pe):
    p, = struct.unpack_from('<I', pe, 60)
    n, = struct.unpack_from('<H', pe, p + 6)
    opt, = struct.unpack_from('<H', pe, p + 20)
    secs = [struct.unpack_from('<8sIIII', pe, p + 24 + opt + 40 * i) for i in range(n)]

    def read(rva, size):
        for _, vs, va, raw_size, off in secs:
            if va <= rva and rva + size <= va + min(raw_size, max(vs, raw_size)):
                return pe[off + rva - va:off + rva - va + size]
        return None
    return read


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('elf', type=Path)
    ap.add_argument('pe', type=Path)
    ap.add_argument('--bias', type=lambda s: int(s, 0), default=0x10000)
    ap.add_argument('--samples', type=int, default=2000)
    a = ap.parse_args()
    elf = a.elf.read_bytes()
    pe = a.pe.read_bytes()
    read = pe_reader(pe)
    phoff, = struct.unpack_from('<Q', elf, 0x20)
    phnum, = struct.unpack_from('<H', elf, 0x38)
    worst = 1.0
    for i in range(phnum):
        t, fl, off, va, _, fs, ms = struct.unpack_from('<IIQQQQQ', elf, phoff + i * 56)
        if t != 1 or not fs or not fl:
            continue
        step = max(fs // a.samples, 32)
        ok = tot = 0
        for o in range(0, fs - 32, step):
            w = elf[off + o:off + o + 32]
            if w.count(0) > 24:
                continue
            tot += 1
            ok += read(va + o + a.bias, 32) == w
        rate = ok / max(tot, 1)
        worst = min(worst, rate) if fl & 1 else worst
        print(f'PT_LOAD[{i}] flags={fl} va={va:#x} filesz={fs:#x}: {ok}/{tot} windows match at +{a.bias:#x} ({100 * rate:.1f}%)')
    print('bias', 'OK' if worst >= 0.9 else 'WRONG', f'(executable segment match {100 * worst:.1f}%)')
    return 0 if worst >= 0.9 else 1


if __name__ == '__main__':
    sys.exit(main())
