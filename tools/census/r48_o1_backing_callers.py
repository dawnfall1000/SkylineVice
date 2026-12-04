"""r48-o1: classify every direct caller of 01BCBCD0 (texfamily which=5) and 01BCADB0 (which=7).

Usage: py -3.14 -I r48_o1_backing_callers.py <workspace> <staged_pe> <out.tsv>

For each call site: the last write to each SysV argument register and the two pushes in the 48
bytes before the call (static window; a register loaded from memory is printed as its source), the
return word, whether the return word is in the texfamily EXISTING_ARM_RETURNS table (parsed from
the Rust source) and whether the staged PE patched the call site.
"""
import re
import struct
import sys
from pathlib import Path

import numpy as np
from capstone import Cs, CS_ARCH_X86, CS_MODE_64

ws, staged_path, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
data = (ws / '_decomp/ps5-retail/eboot.elf').read_bytes()
o, e, n = struct.unpack_from('<Q14xHH', data, 32)
seg_off = None
for i in range(n):
    kind, _, off, base, _, filesz, *_ = struct.unpack_from('<II6Q', data, o + i * e)
    if kind == 1 and base == 0:
        seg_off, seg_size = off, filesz
assert seg_off is not None
text = np.frombuffer(data, dtype=np.uint8, count=min(seg_size, 0x08F6A000), offset=seg_off)

pe = staged_path.read_bytes()
nt, = struct.unpack_from('<I', pe, 0x3c)
sections, = struct.unpack_from('<H', pe, nt + 6)
hs, = struct.unpack_from('<H', pe, nt + 20)
sec = nt + 24 + hs


def staged(va, length):
    rva = va + 0x10000
    for i in range(sections):
        _, b, s, off = struct.unpack_from('<4I', pe, sec + i * 40 + 8)
        if b <= rva and rva + length <= b + s:
            return pe[off + rva - b:off + rva - b + length]
    return None


src = (Path(__file__).resolve().parents[2] / 'crates/skylinevice-arena-host/src/prim/startup_prim_texfamily.rs').read_text()
table = src.split('const EXISTING_ARM_RETURNS')[1].split('];')[0]
existing = {int(x, 16) for x in re.findall(r'0x([0-9A-Fa-f]{8})', table)}


def callers(t):
    pos = np.nonzero(text[:-5] == 0xE8)[0]
    rel = (text[pos + 1].astype(np.int64) | (text[pos + 2].astype(np.int64) << 8)
           | (text[pos + 3].astype(np.int64) << 16) | (text[pos + 4].astype(np.int64) << 24))
    rel = np.where(rel >= 1 << 31, rel - (1 << 32), rel)
    return [int(p) for p in pos[pos + 5 + rel == t]]


md = Cs(CS_ARCH_X86, CS_MODE_64)
REG = {'edi': 'rdi', 'rdi': 'rdi', 'dil': 'rdi', 'esi': 'rsi', 'rsi': 'rsi', 'edx': 'rdx', 'rdx': 'rdx', 'dl': 'rdx',
       'ecx': 'rcx', 'rcx': 'rcx', 'cl': 'rcx', 'r8d': 'r8', 'r8': 'r8', 'r8b': 'r8', 'r9d': 'r9', 'r9': 'r9', 'r9b': 'r9'}


def window(site):
    # Try a few window starts until the decode lands exactly on the call.
    for back in range(64, 16, -1):
        ins = list(md.disasm(bytes(text[site - back:site + 5]), site - back))
        if ins and ins[-1].address == site and ins[-1].mnemonic == 'call':
            return ins[:-1]
    return []


rows = []
for target, which in ((0x01BCBCD0, 5), (0x01BCADB0, 7)):
    for site in callers(target):
        args = {}
        pushes = []
        for i in window(site):
            if i.mnemonic == 'push':
                pushes.append(i.op_str)
                continue
            dst = i.op_str.split(',')[0].strip()
            if dst in REG:
                args[REG[dst]] = f'{i.mnemonic} {i.op_str}'
        ret = site + 5
        patched = staged(site, 5) != bytes(text[site:site + 5])
        rows.append([f'{which}', f'{site:08X}', f'{ret:08X}', str(int(ret in existing)), str(int(patched)),
                     args.get('rdi', ''), args.get('rsi', ''), args.get('rdx', ''), args.get('rcx', ''),
                     args.get('r8', ''), args.get('r9', ''), ' | '.join(pushes[-2:])])
hdr = ['which', 'site', 'ret', 'existing_arm', 'site_patched', 'rdi', 'rsi', 'rdx', 'rcx', 'r8', 'r9', 'pushes']
out.write_text('\n'.join('\t'.join(r) for r in [hdr] + rows) + '\n')
for r in rows:
    print('\t'.join(r))
