"""r54-p11 GPU-free byte check for the open rows of census/r53-open-unowned.tsv that no r54 package owns.

Reads title bytes only; never executes them. Run: PYTHONPATH=tools/title-startup py -3.12 -B tools/census/r54_p11_gates.py
(needs pefile). Checks:
  * every anchor is the expected instruction bytes in the ELF and the stock PE;
  * which anchors the integrated stage patches (a patched anchor has an owner or guard installed);
  * the 0148C511 accel-pointer-slot installer against the stock PE: all byte checks, one retarget of the
    5-byte call, a thunk whose last jump resumes at 0148C516 and whose stock arm replays the call to 0011FFF0.
"""

import argparse
import struct
import sys
from pathlib import Path

import pefile

SHIFT = 0x10000

# (ELF VA, expected bytes, role)
ANCHORS = [
    (0x014A2C7A, 'e8612eedff', 'r0 call 01375AE0 sizes'),
    (0x014A2C83, 'e8f8fe7701', 'r0 call 02C22B80 alloc'),
    (0x014A2C8E, 'e83d98feff', 'r0 call 0148C4D0 aux ctor'),
    (0x0148C511, 'e8da3ac9fe', 'r0 call 0011FFF0 pool pop'),
    (0x0851CA5D, 'c60519572a0601', 'r0 [E7C217D]=1 InitializeAgcDeviceState'),
    (0x02E3A78C, '803d86c9320900', 'r1 cmp [C167119],0'),
    (0x02E3A799, 'f6057ac9320901', 'r1 test [C16711A],1'),
    (0x02E3A7B5, '4c8b0dcc525b08', 'r1 g_DeferredTiledRoot load (guarded)'),
    (0x041BC68D, '880d86aafa07', 'r1 mov [C167119],cl'),
    (0x041BC693, '880d81aafa07', 'r1 mov [C16711A],cl'),
    (0x041BC69D, '880576aafa07', 'r1 mov [C167119],al'),
    (0x041BC6A3, '880571aafa07', 'r1 mov [C16711A],al'),
    (0x0315E59A, '488b1de7142908', 'r2 binding'),
    (0x0315F0B7, '488b1dca092908', 'r2 binding'),
    (0x0315F0DF, '488b1da2092908', 'r2 binding'),
    (0x0315FC28, '488b0559fe2808', 'r3 binding'),
    (0x0315FEFD, '488b0584fb2808', 'r3 binding'),
    (0x036A1745, '488b053ce3d407', 'r4 binding'),
    (0x063355AA, '4c8b15d7a40b05', 'r5 binding'),
    (0x0315CBCA, '803d8263290801', 'r2/3 gate cmp [B3F2F53],1'),
    (0x06335063, '803d6aed0b0501', 'r5 gate cmp SrMasterEnable,1'),
    (0x06335070, '803d19ee0b0501', 'r5 gate cmp [B3F3E90],1'),
    (0x063254DF, '66c705ece80c050101', 'r5 SrMasterEnable store 0101'),
    (0x0149BEC4, '88058970f509', 'gate source mov [B3F2F53],al'),
    (0x0149DD2C, '88055e61f509', 'gate source mov [B3F3E90],al'),
    (0x0149BC9F, 'c605ea81f50900', 'gate clear [B3F3E90]=0'),
    (0x064D68C9, '8905e956a305', '[BF0BFB8]=0 (mode-two init)'),
    (0x01317D4B, '488b4d888a', 'r7 gate'),
    (0x01317D5B, '0f84050a0000', 'r7 JE'),
    (0x01317D61, 'e82a1cf0fe', 'r7 raster cut'),
    (0x0386B3CB, 'e8c0f2ffff', 'r8 G4 arming'),
    (0x02F31FDF, '488b90700c', 'r6 admit guard'),
    (0x011DD459, 'e842dbffff', 'r9 call 011DAFA0 (sched 11DB0C0)'),
    (0x011DD471, 'e8eac24201', 'r9 call 02609760 edi=2'),
    (0x036B95EC, 'e8af19b2fd', 'r9 call 011DAFA0 (369E590)'),
    (0x036B95FD, 'e85e01f5fe', 'r9 call 02609760 edi=3'),
    (0x0260A56B, 'e8203bbdfe', 'r11 bind'),
    (0x0260AA8C, 'e8ff35bdfe', 'r13 bind'),
    (0x0260A893, 'e83810befe', 'r12 attach select'),
    (0x02530FA8, '0fb60df2e1', 'r10 warm'),
    (0x0120E17A, '498b4e080f', 'r14'),
    (0x011DAFA0, '554889e541574156', 'gate fn'),
    (0x032579AD, 'e88ecc1c03', 'r16 call DrawBoxes'),
    (0x032579EF, 'e84ccc1c03', 'r16 call DrawBoxes'),
    (0x06424A26, '488b3d4309a205', 'r16'),
    (0x06424C25, 'e866b5edf9', 'r16 EmitRetailInstancedIndexedDraw'),
]


class Elf:
    def __init__(self, path):
        self.data = Path(path).read_bytes()
        phoff, = struct.unpack_from('<Q', self.data, 0x20)
        phentsize, phnum = struct.unpack_from('<HH', self.data, 0x36)
        self.segs = []
        for i in range(phnum):
            typ, _, fo, va, _, fs, ms, _ = struct.unpack_from('<IIQQQQQQ', self.data, phoff + i * phentsize)
            self.segs.append((typ, fo, va, fs))

    def read(self, va, n):
        for typ, fo, sva, fs in self.segs:
            if typ == 1 and sva <= va < sva + fs:
                return self.data[fo + va - sva:fo + va - sva + n]
        raise ValueError(hex(va))


class Pe:
    def __init__(self, path):
        self.pe = pefile.PE(str(path), fast_load=True)
        self.raw = Path(path).read_bytes()

    def read(self, elf_va, n):
        off = self.pe.get_offset_from_rva(elf_va + SHIFT)
        return self.raw[off:off + n]


def check_installer(stock):
    from installers.prim import attach_ps5_accel_pointer_slot as m
    scene, retargets = bytearray(b'\x90' * 16), []

    def app_retarget(site, original, base, opcode):
        retargets.append((site, original, base, opcode))

    cuts = m.install_accel_pointer_slot(
        scene, 0x7000_0000, lambda name: 0x6000_0000 + len(name), app_retarget,
        lambda pe_rva, n: stock.read(pe_rva - SHIFT, n))
    assert cuts == 1 and len(retargets) == 1, (cuts, retargets)
    site, original, base, opcode = retargets[0]
    assert site == 0x0148C511 + SHIFT and original == m.CALL and opcode == b'\xe9', retargets
    thunk = bytes(scene[16:])
    assert base == 0x7000_0000 + 16, hex(base)
    assert thunk.startswith(bytes.fromhex('488d6424809c50')), 'thunk must start with the register save'
    for needle, what in (('4c89f6', 'rsi=r14'), ('4889da', 'rdx=rbx'), ('4885c0', 'test rax,rax')):
        assert bytes.fromhex(needle) in thunk, what
    # stock arm: rel32 call to 0011FFF0 re-based into the thunk, then a jmp back to 0148C516.
    call = thunk.rfind(b'\xe8', 0, len(thunk))
    found = False
    for i, byte in enumerate(thunk[:-9]):
        if byte == 0xE8 and thunk[i + 5] == 0xE9:
            tgt = base + i + 5 + struct.unpack_from('<i', thunk, i + 1)[0]
            back = base + i + 10 + struct.unpack_from('<i', thunk, i + 6)[0]
            if tgt == 0x0011FFF0 + SHIFT and back == 0x0148C516 + SHIFT:
                found = True
    assert found, 'stock arm (call 0011FFF0 ; jmp 0148C516) not found'
    # native arm: a jmp that resumes at 0148C516 as well.
    resumes = [base + i + 5 + struct.unpack_from('<i', thunk, i + 1)[0]
               for i, byte in enumerate(thunk[:-4]) if byte == 0xE9]
    assert resumes.count(0x0148C516 + SHIFT) >= 2, [hex(r) for r in resumes]
    print('installer: 1 cut, thunk %d bytes, native and stock arms both resume at 0148C516' % len(thunk))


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
        e, s = elf.read(va, len(want)), stock.read(va, len(want))
        ok = e == want and s == want
        status = 'stock' if staged.read(va, 16) == elf.read(va, 16) else 'PATCHED'
        print(f'{va:08X} {"ok " if ok else "BAD"} staged={status:7} {role}')
        bad += not ok
    check_installer(stock)
    print('FAIL' if bad else 'PASS', f'({bad} bad, {len(ANCHORS)} anchors)')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
