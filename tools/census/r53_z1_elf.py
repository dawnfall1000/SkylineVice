"""Shared GPU-free ELF helpers for r53-z1 (default slots / heap-index readers).

Function bounds come from the retail .eh_frame_hdr binary-search table (FDE pc_begin/range),
never from raw displacement hits. Requires capstone (Python312 has it).
"""
import bisect
import struct
from pathlib import Path

import capstone as cs

REPO = Path(__file__).resolve().parents[2]
ELF = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
HEAP_BASE = 0x0E7911F8


class Elf:
    def __init__(self, path=ELF):
        self.data = Path(path).read_bytes()
        h = self.data
        phoff, = struct.unpack_from('<Q', h, 32)
        pes, pn = struct.unpack_from('<HH', h, 54)
        self.segs = []
        eh = None
        for i in range(pn):
            t, fl, off, va, pa, fs, ms, al = struct.unpack_from('<IIQQQQQQ', h, phoff + i * pes)
            if t == 1:
                self.segs.append((va, off, fs, ms))
            if t == 0x6474E550:
                eh = (va, off)
        self.text = self.segs[0]
        self.funcs = self._fdes(*eh)
        self.starts = [f[0] for f in self.funcs]
        self.md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
        self.md.detail = True

    def off(self, va):
        for sva, off, fs, ms in self.segs:
            if sva <= va < sva + fs:
                return off + va - sva
        return None

    def read(self, va, n):
        o = self.off(va)
        return None if o is None else self.data[o:o + n]

    def _fdes(self, va, off):
        d = self.data
        ver, enc_ptr, enc_cnt, enc_tab = d[off:off + 4]
        assert ver == 1 and enc_tab == 0x3B, (ver, enc_tab)
        p = off + 4
        p += 4  # eh_frame_ptr (sdata4 pcrel)
        cnt, = struct.unpack_from('<i', d, p)
        p += 4
        out = []
        for i in range(cnt):
            loc, fde = struct.unpack_from('<ii', d, p + 8 * i)
            start = va + loc
            fde_va = va + fde
            fo = self.off(fde_va)
            length, = struct.unpack_from('<I', d, fo)
            # pc_begin (pcrel sdata4) at fde+8, range at fde+12 (assumes z-augmentation with pcrel sdata4)
            rng, = struct.unpack_from('<I', d, fo + 12)
            out.append((start, start + rng))
        out.sort()
        return out

    def func(self, va):
        i = bisect.bisect_right(self.starts, va) - 1
        if i < 0:
            return None
        s, e = self.funcs[i]
        return (s, e) if s <= va < e else None

    def insns(self, start, end):
        code = self.read(start, end - start)
        return list(self.md.disasm(code, start))


def rip_target(ins):
    """Absolute VA of a rip-relative memory operand, else None."""
    for op in ins.operands:
        if op.type == cs.x86.X86_OP_MEM and op.mem.base == cs.x86.X86_REG_RIP:
            return ins.address + ins.size + op.mem.disp
    return None
