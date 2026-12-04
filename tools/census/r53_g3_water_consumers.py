"""r53-g3 GPU-free byte check for the water consumers and the water-grid reader.

Reads title bytes only; never executes them. Run with `py -3.12 -B` (needs pefile).

Checks, against the ELF, the stock PE and an installed PE (default: the integrated stage):
  * every consumer anchor is the expected instruction bytes in the ELF and stock PE;
  * which anchors the installed PE patches (a patched anchor has an owner installed);
  * the interface slot +0x90 / +0x168 targets of the two context interface vtables (RELA);
  * the 062DC700 id guard in front of the 0023F890 bookkeeping call (native backing id 0 skips it).
"""

import argparse
import struct
import sys
from pathlib import Path

import pefile

SHIFT = 0x10000

# (ELF VA, expected bytes, role)
ANCHORS = [
    (0x0195CDA8, 'ff9090000000', 'o2 0195CD7C: orthographic user-data setter, interface slot +0x90'),
    (0x061577E8, '488b0d', 'o2 061577E8: Shallow v27 config bind (qword_0B177690)'),
    (0x02498FBE, '488b0d', 'o2 02498FBE: Shallow v39 config bind (qword_0B177698)'),
    (0x02496745, 'e8', 'o2 02496745: Shallow v44 BindRenderConfigurationToContext call'),
    (0x0134B3E7, '488b0d', 'o2 0134B3E7: surface-detail render configuration load (g_WaterSurfaceDetailRenderConfig)'),
    (0x0284686D, '0fb684c855010000', 'o2 0284686D: ShallowWaterSim v14 +C70 row byte 5'),
    (0x0284668A, 'ff90b0010000', 'o2 0284686D prerequisite: prepare output alias (interface +0x1B0)'),
    (0x02846894, 'ff9068010000', 'o2 0284686D: dispatch interface slot +0x168'),
    (0x0615616E, 'e8cd4084fc', 'm1 0615616E: call 0299A240'),
    (0x062DC844, '410fb7442412', 'g3 062DC87D guard: movzx eax,[r12+0x12]'),
    (0x062DC87D, 'e8', 'g3 062DC87D: call 0023F890 (RecordResourceAccessBookkeeping)'),
]
# ELF VA of the 062DC87D call opcode only (rel32 checked separately).
VTABLES = {0x0A3DC2C8: 'graphics', 0x0A3DC5E8: 'compute'}
SLOTS = (0x68, 0x90, 0x168)


class Elf:
    def __init__(self, path):
        self.data = Path(path).read_bytes()
        phoff, = struct.unpack_from('<Q', self.data, 0x20)
        phentsize, phnum = struct.unpack_from('<HH', self.data, 0x36)
        self.segs = []
        self.dyn = None
        for i in range(phnum):
            typ, _, fo, va, _, fs, ms, _ = struct.unpack_from('<IIQQQQQQ', self.data, phoff + i * phentsize)
            self.segs.append((typ, fo, va, fs))
            if typ == 2:
                self.dyn = (fo, fs)
        tags = {}
        fo, fs = self.dyn
        for i in range(0, fs, 16):
            t, v = struct.unpack_from('<qQ', self.data, fo + i)
            tags.setdefault(t, v)
        rela = self.read(tags[7], tags[8])
        self.rel = {va: dest for va, _, dest in struct.iter_unpack('<QQq', rela)}

    def read(self, va, n):
        for typ, fo, sva, fs in self.segs:
            if typ == 1 and sva <= va < sva + fs:
                return self.data[fo + va - sva:fo + va - sva + n]
        raise ValueError(hex(va))


class Pe:
    def __init__(self, path):
        self.path = path
        self.pe = pefile.PE(str(path), fast_load=True)
        self.raw = Path(path).read_bytes()

    def read(self, elf_va, n):
        rva = elf_va + SHIFT
        off = self.pe.get_offset_from_rva(rva)
        return self.raw[off:off + n]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--elf', default='D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
    ap.add_argument('--stock', default='D:/SkylineVice/target/ps5-boot-current/retail.exe')
    ap.add_argument('--staged', default='D:/SkylineVice/target/wk-integ-r21/retail.exe')
    a = ap.parse_args()
    elf, stock, staged = Elf(a.elf), Pe(a.stock), Pe(a.staged)
    bad = 0
    for va, exp, role in ANCHORS:
        want = bytes.fromhex(exp)
        e, s, t = elf.read(va, len(want)), stock.read(va, len(want)), staged.read(va, len(want))
        ok = e == want and s == want
        # a wider window decides "patched": installers rewrite whole prologue/call windows
        e16, t16 = elf.read(va, 16), staged.read(va, 16)
        status = 'stock' if t16 == e16 else 'PATCHED'
        print(f'{va:08X} {"ok " if ok else "BAD"} staged={status:7} {role}')
        bad += not ok
    # 062DC87D rel32 -> 0023F890
    call = elf.read(0x062DC87D, 5)
    tgt = (0x062DC87D + 5 + struct.unpack('<i', call[1:])[0]) & 0xFFFFFFFF
    print(f'062DC87D call target {tgt:08X} (want 0023F890)')
    bad += tgt != 0x0023F890
    # 0615616E rel32 -> 0299A240
    call = elf.read(0x0615616E, 5)
    tgt = (0x0615616E + 5 + struct.unpack('<i', call[1:])[0]) & 0xFFFFFFFF
    print(f'0615616E call target {tgt:08X} (want 0299A240)')
    bad += tgt != 0x0299A240
    # guard window: movzx eax,[r12+12h]; dec eax; cmp ax,[0E7BBC50]; jae skip
    w = elf.read(0x062DC844, 0x62DC855 - 0x62DC844)
    guard = w == bytes.fromhex('410fb7442412ffc8663b05fdf34d087365')[:len(w)] and w[:6] == bytes.fromhex('410fb7442412')
    print('062DC844 guard prefix movzx eax,word [r12+0x12]:', guard, w.hex())
    print('062DC84A dec eax:', elf.read(0x062DC84A, 2).hex(), '| 062DC853 jae:', elf.read(0x062DC853, 2).hex())
    bad += not guard
    for vt, name in VTABLES.items():
        row = {f'+{o:#x}': (f'{elf.rel[vt + o]:08X}' if vt + o in elf.rel else None) for o in SLOTS}
        print(f'vtable {vt:08X} ({name}):', row)
    print('FAIL' if bad else 'PASS', f'({bad} bad)')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
