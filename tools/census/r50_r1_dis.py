"""r50-r1: tiny ELF disassembler / xref helper for the 0BF68C60 water-grid walk (no execution).

Usage:
  py -3.12 -I r50_r1_dis.py <workspace> dis <va> [count]
  py -3.12 -I r50_r1_dis.py <workspace> func <va>          (from va until ret/int3 run, max 600 insns)
  py -3.12 -I r50_r1_dis.py <workspace> calls <va>         (direct rel32 call/jmp xrefs to va)
  py -3.12 -I r50_r1_dis.py <workspace> riprefs <va>       (rip-relative references to va in .text)
"""
import mmap
import struct
import sys
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64

ws = Path(sys.argv[1])
elf_file = (ws / '_decomp/ps5-retail/eboot.elf').open('rb')
elf = mmap.mmap(elf_file.fileno(), 0, access=mmap.ACCESS_READ)
o, e, n = struct.unpack_from('<Q14xHH', elf, 32)
segments = [struct.unpack_from('<II6Q', elf, o + i * e) for i in range(n)]
LOADS = [(off, base, length, flags) for kind, flags, off, base, _, length, *_ in segments if kind == 1]
TEXT = [s for s in LOADS if s[3] & 1]


def stock(va, size):
    for off, base, length, _ in LOADS:
        if base <= va and va + size <= base + length:
            return elf[off + va - base:off + va - base + size]
    raise ValueError(f'not file-backed: {va:08X}')


md = Cs(CS_ARCH_X86, CS_MODE_64)
md.detail = False


def dis(va, count):
    for i, ins in enumerate(md.disasm(stock(va, 16 * count), va)):
        if i >= count:
            break
        t = rip_target(ins)
        extra = f'   ; ->{t:08X}' if t is not None else ''
        print(f'{ins.address:08X}  {ins.bytes.hex():<24} {ins.mnemonic} {ins.op_str}{extra}')


def func(va):
    n = 0
    for ins in md.disasm(stock(va, 0x4000), va):
        print(f'{ins.address:08X}  {ins.bytes.hex():<24} {ins.mnemonic} {ins.op_str}')
        n += 1
        if ins.mnemonic in ('int3',) or n > 600:
            break


def calls(target):
    for off, base, length, _ in TEXT:
        data = elf[off:off + length]
        for op in (b'\xe8', b'\xe9'):
            i = data.find(op)
            while i >= 0:
                if i + 5 <= length:
                    rel, = struct.unpack_from('<i', data, i + 1)
                    if base + i + 5 + rel == target:
                        print(f'{base + i:08X} {"call" if op == b"\\xe8" else "jmp"}')
                i = data.find(op, i + 1)


def riprefs(target):
    # brute force: any 4-byte disp at position p such that p+4+k+disp == target for insn end within 0..5 bytes
    for off, base, length, _ in TEXT:
        data = elf[off:off + length]
        for p in range(0, length - 4):
            disp, = struct.unpack_from('<i', data, p)
            d = target - (base + p + 4) - disp
            if 0 <= d <= 4:
                start = max(0, p - 4)
                for s in range(start, p):
                    try:
                        ins = next(md.disasm(data[s:s + 16], base + s), None)
                    except Exception:
                        ins = None
                    if ins and ins.address + ins.size > p + 3 and 'rip' in ins.op_str:
                        if f'{target:x}' in ins.op_str.lower() or True:
                            print(f'{ins.address:08X}  {ins.mnemonic} {ins.op_str}')
                            break


def fstart(va):
    """Nearest preceding 'push rbp; mov rbp,rsp' (55 48 89 e5) at or before va."""
    for d in range(0, 0x20000):
        if stock(va - d, 4) == b'\x55\x48\x89\xe5':
            return va - d
    raise ValueError('no prologue')


def rip_target(ins):
    import re
    m = re.search(r'\[rip ([+-]) (0x[0-9a-f]+)\]', ins.op_str)
    if not m:
        return None
    d = int(m.group(2), 16)
    return ins.address + ins.size + (d if m.group(1) == '+' else -d)


def fn(va, limit=3000):
    """Linear dis from the function start containing va up to the next prologue."""
    s = fstart(va)
    out = []
    for ins in md.disasm(stock(s, 0x10000), s):
        if ins.address != s and stock(ins.address, 4) == b'\x55\x48\x89\xe5':
            break
        t = rip_target(ins)
        extra = f'   ; ->{t:08X}' if t is not None else ''
        print(f'{ins.address:08X}  {ins.bytes.hex():<24} {ins.mnemonic} {ins.op_str}{extra}')
        if len(out) > limit:
            break
        out.append(ins)


cmd = sys.argv[2]
if cmd == 'fn':
    fn(int(sys.argv[3], 16))
    sys.exit(0)
va = int(sys.argv[3], 16)
if cmd == 'dis':
    dis(va, int(sys.argv[4]) if len(sys.argv) > 4 else 40)
elif cmd == 'func':
    func(va)
elif cmd == 'calls':
    calls(va)
elif cmd == 'riprefs':
    riprefs(va)
