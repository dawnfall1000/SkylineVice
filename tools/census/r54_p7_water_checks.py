"""r54-p7 GPU-free byte check: water draw providers and the context-interface primitive.

Reads title bytes only; never executes them. Run with `py -3.12 -B` (needs pefile, capstone).

Checks against the ELF, the stock PE and an installed PE (default: the integrated stage):
  * the four water bind/draw sequences: the RIP-relative cells the provider claims by
    (effect, selector, configuration record), the variation immediate passed in r9d, the bind
    call to 0197A7F0 and the draw call target and its immediate arguments;
  * the context-interface vtables (RELA): slots +0x68 / +0x90 / +0x98 / +0x168 / +0x1B0;
  * the console reads of the +0x90 user-data setters (stage +0xF6 byte, [stage+0x108] record)
    and the AGC call they end in, and that +0x98 (00226C20) is CPU-only;
  * whether the installed PE patches any anchor (an owner is installed there).
"""

import argparse
import struct
import sys
from pathlib import Path

import capstone
import pefile

SHIFT = 0x10000
ROOT = Path(__file__).resolve().parents[2]
ELF = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
STOCK = Path('D:/SkylineVice/target/ps5-boot-current/retail.exe')
INTEG = Path('D:/SkylineVice/target/wk-integ-r21/retail.exe')

BIND = 0x0197A7F0
RECT_DRAW = 0x00074A50
DRAW_INDEXED = 0x0008DF30

# name, effect-load VA, (effect cell, record cell, selector cell), variation, bind call VA, draw call VA, draw target
WATER = [
    ('ShallowWaterSim v27', 0x061577E1, (0x0B1775F8, 0x0B177690, 0x0A8FBB36), 27, 0x0615780E, 0x061578F1, RECT_DRAW),
    ('ShallowWaterSim v39', 0x02498F9B, (0x0B1775F8, 0x0B177698, 0x0A8FBB36), 39, 0x02498FDB, 0x024990DE, RECT_DRAW),
    ('ShallowWaterSim v44', 0x02496718, (0x0B17B5B0, 0x0B17B5C8, 0x0B17B5B8), 44, 0x02496745, 0x024967C5, DRAW_INDEXED),
]
# surface detail: effect load 0134B3DA (rdi), selector 0134B3E1 (dl), record 0134B3E7 (rcx), r9d = 0 (xor)
SURFACE = ('water_shading_surface_detail v0', 0x0134B3DA, (0x0B3D3920, 0x0A90D17C, 0x0B3D3950), 0, 0x0134B412, 0x0134B461, RECT_DRAW)

VTABLES = {0x0A3DC2C8: 'graphics', 0x0A3DC5E8: 'compute'}
EXPECT_SLOTS = {
    'graphics': {0x68: 0x002266F0, 0x90: 0x0195D440, 0x98: 0x00226C20, 0x168: 0x00226E30, 0x1B0: 0x0023F290},
    'compute': {0x68: 0x002266F0, 0x90: 0x0195D300, 0x98: 0x00226C20, 0x168: 0x002272E0, 0x1B0: 0x0025A160},
}
# +0x90 setters: (function, stage+0xF6 read, stage+0x108 read, AGC call)
SETTERS = [(0x0195D440, 0x0195D45C, 0x0195D4F9, 0x0195D511), (0x0195D300, 0x0195D31C, 0x0195D3A8, 0x0195D3C3)]
AGC_SET_SH_RANGE = 0x08F68F60


class Elf:
    def __init__(self, path):
        self.data = path.read_bytes()
        phoff, = struct.unpack_from('<Q', self.data, 0x20)
        phentsize, phnum = struct.unpack_from('<HH', self.data, 0x36)
        self.segs = []
        dyn = None
        for i in range(phnum):
            typ, _, fo, va, _, fs, _, _ = struct.unpack_from('<IIQQQQQQ', self.data, phoff + i * phentsize)
            self.segs.append((typ, fo, va, fs))
            if typ == 2:
                dyn = (fo, fs)
        tags = {}
        for i in range(0, dyn[1], 16):
            t, v = struct.unpack_from('<qQ', self.data, dyn[0] + i)
            tags.setdefault(t, v)
        self.rel = {va: dest for va, _, dest in struct.iter_unpack('<QQq', self.read(tags[7], tags[8]))}

    def read(self, va, n):
        for typ, fo, sva, fs in self.segs:
            if typ == 1 and sva <= va < sva + fs:
                return self.data[fo + va - sva:fo + va - sva + n]
        raise ValueError(hex(va))


class Pe:
    def __init__(self, path):
        self.pe = pefile.PE(str(path), fast_load=True)
        self.raw = path.read_bytes()

    def read(self, elf_va, n):
        off = self.pe.get_offset_from_rva(elf_va + SHIFT)
        return self.raw[off:off + n]


MD = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
MD.detail = True


def insns(elf, va, n):
    return list(MD.disasm(elf.read(va, n), va))


def rip_targets(elf, va, n):
    out = []
    for i in insns(elf, va, n):
        for op in i.operands:
            if op.type == capstone.x86.X86_OP_MEM and op.mem.base == capstone.x86.X86_REG_RIP:
                out.append(i.address + i.size + op.mem.disp)
    return out


def call_target(elf, va):
    i = insns(elf, va, 16)[0]
    assert i.mnemonic == 'call', f'{va:08X} is {i.mnemonic} {i.op_str}'
    return int(i.op_str, 16)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--elf', type=Path, default=ELF)
    ap.add_argument('--stock', type=Path, default=STOCK)
    ap.add_argument('--installed', type=Path, default=INTEG)
    args = ap.parse_args()
    elf = Elf(args.elf)
    stock = Pe(args.stock)
    inst = Pe(args.installed) if args.installed.exists() else None
    fails = []

    def check(ok, what):
        print(('PASS ' if ok else 'FAIL ') + what)
        if not ok:
            fails.append(what)

    for name, load, cells, variation, bind, draw, target in WATER + [SURFACE]:
        found = rip_targets(elf, load, bind - load)
        check(all(c in found for c in cells), f'{name}: cells {[hex(c) for c in cells]} loaded in {load:08X}..{bind:08X}')
        window = insns(elf, load, bind - load)
        if variation:
            check(any(i.mnemonic == 'mov' and i.op_str == f'r9d, {hex(variation)}' for i in window), f'{name}: r9d = {variation}')
        else:
            check(any(i.mnemonic == 'xor' and i.op_str == 'r9d, r9d' for i in window), f'{name}: r9d = 0')
        check(call_target(elf, bind) == BIND, f'{name}: {bind:08X} calls BindRenderConfigurationToContext')
        check(call_target(elf, draw) == target, f'{name}: {draw:08X} calls {target:08X}')
        for va in (bind, draw):
            same = stock.read(va, 5) == elf.read(va, 5)
            check(same, f'{name}: stock PE {va:08X} == ELF')
            if inst is not None:
                print(f'INFO {name}: installed {va:08X} ' + ('stock' if inst.read(va, 5) == elf.read(va, 5) else 'PATCHED'))

    for vt, kind in VTABLES.items():
        for slot, want in EXPECT_SLOTS[kind].items():
            got = elf.rel.get(vt + slot)
            check(got == want, f'{kind} interface {vt:08X} +{slot:#x} -> {got and hex(got)} (want {want:08X})')

    for fn, f6, s108, agc in SETTERS:
        a, b, c = insns(elf, f6, 8)[0], insns(elf, s108, 8)[0], insns(elf, agc, 8)[0]
        check('0xf6]' in a.op_str and a.mnemonic == 'movzx', f'{fn:08X}: stage +0xF6 byte read at {f6:08X}')
        check('0x108]' in b.op_str, f'{fn:08X}: stage +0x108 record read at {s108:08X}')
        check(c.mnemonic == 'call' and int(c.op_str, 16) == AGC_SET_SH_RANGE, f'{fn:08X}: AGC SH range call at {agc:08X}')
        if inst is not None:
            print(f'INFO {fn:08X}: installed prologue ' + ('stock' if inst.read(fn, 8) == elf.read(fn, 8) else 'PATCHED'))
    body = insns(elf, 0x00226C20, 0x34)
    check(not any(i.mnemonic == 'call' for i in body), '00226C20 (+0x98 view bind) has no call: CPU-only slot store')

    print(f'{len(fails)} failure(s)')
    return 1 if fails else 0


if __name__ == '__main__':
    sys.exit(main())
