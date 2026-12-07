"""r48-o1: static walk of the water-shading initializer around 041D9F8E (no execution).

Usage: py -3.12 -I r48_o1_water_walk.py <workspace> <staged_pe> [--va 0x041D9F8E] [--json out]

Lists the function bounds, every direct/indirect call with its stock target, whether the call
site or the callee entry is patched in the staged PE (hooked / owned), and the register/stack
argument immediates written in the 40 bytes before each call (for gate classification).
"""
import argparse
import json
import mmap
import struct
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_OP_IMM, CS_OP_MEM, CS_OP_REG
from capstone.x86 import X86_REG_RIP

cli = argparse.ArgumentParser(description=__doc__)
cli.add_argument('workspace', type=Path)
cli.add_argument('staged_pe', type=Path)
cli.add_argument('--va', type=lambda s: int(s, 0), default=0x041D9F8E)
cli.add_argument('--json', type=Path)
a = cli.parse_args()

elf_file = (a.workspace / '_decomp/ps5-retail/eboot.elf').open('rb')
elf = mmap.mmap(elf_file.fileno(), 0, access=mmap.ACCESS_READ)
o, e, n = struct.unpack_from('<Q14xHH', elf, 32)
segments = [struct.unpack_from('<II6Q', elf, o + i * e) for i in range(n)]


def stock(va, size):
    for kind, _, off, base, _, length, *_ in segments:
        if kind == 1 and base <= va and va + size <= base + length:
            return elf[off + va - base:off + va - base + size]
    raise ValueError(f'not file-backed: {va:08X}')


pe_file = a.staged_pe.open('rb')
pe = mmap.mmap(pe_file.fileno(), 0, access=mmap.ACCESS_READ)
nt, = struct.unpack_from('<I', pe, 0x3c)
assert pe[nt:nt + 4] == b'PE\x00\x00'
sections, = struct.unpack_from('<H', pe, nt + 6)
header_size, = struct.unpack_from('<H', pe, nt + 20)
sec = nt + 24 + header_size


def staged(va, length):
    rva = va + 0x10000
    for i in range(sections):
        _, base, size, offset = struct.unpack_from('<4I', pe, sec + i * 40 + 8)
        if base <= rva and rva + length <= base + size:
            return pe[offset + rva - base:offset + rva - base + length]
    raise ValueError(f'not file-backed: {rva:08X}')


def func_start(va):
    # Walk back to a `push rbp; mov rbp, rsp` preceded by int3/ret padding.
    p = va
    while p > va - 0x20000:
        if stock(p, 4) == b'\x55\x48\x89\xe5' and stock(p - 1, 1) in (b'\xcc', b'\xc3', b'\x90'):
            return p
        p -= 1
    raise ValueError('no prologue')


md = Cs(CS_ARCH_X86, CS_MODE_64)
md.detail = True
start = func_start(a.va)
# Linear sweep until the next padded prologue.
code = stock(start, 0x6000)
end = None
rows = []
recent = []
for i in md.disasm(code, start):
    if i.address > start and stock(i.address, 4) == b'\x55\x48\x89\xe5' and stock(i.address - 1, 1) == b'\xcc':
        end = i.address
        break
    recent.append(i)
    recent = recent[-10:]
    if i.mnemonic == 'call' or (i.mnemonic == 'jmp' and i.operands[0].type == CS_OP_IMM
                                 and not (start <= i.operands[0].imm < start + 0x6000)):
        op = i.operands[0]
        target = op.imm if op.type == CS_OP_IMM else None
        ind = None
        if op.type == CS_OP_MEM:
            ind = f'[{i.op_str}]'
        elif op.type == CS_OP_REG:
            ind = i.op_str
        site_patched = staged(i.address, i.size) != i.bytes
        entry_patched = None
        if target is not None:
            try:
                entry_patched = staged(target, 16) != stock(target, 16)
            except ValueError:
                entry_patched = None
        args = []
        for r in recent[:-1]:
            if r.mnemonic in ('mov', 'lea', 'xor', 'push', 'movabs') and r.op_str.split(',')[0].strip() in (
                    'edi', 'rdi', 'esi', 'rsi', 'edx', 'rdx', 'ecx', 'rcx', 'r8d', 'r8', 'r9d', 'r9') or r.mnemonic == 'push':
                args.append(f'{r.mnemonic} {r.op_str}')
        rows.append({'site': f'{i.address:08X}', 'ret': f'{i.address + i.size:08X}', 'kind': i.mnemonic,
                     'target': f'{target:08X}' if target is not None else ind,
                     'site_patched': site_patched, 'entry_patched': entry_patched, 'args': args[-6:]})
print(f'function {start:08X}..{end:08X}' if end else f'function {start:08X}..?')
for r in rows:
    print(f"{r['site']} {r['kind']:4} {r['target']:>14} site_patched={int(r['site_patched'])} "
          f"entry_patched={r['entry_patched']} | {'; '.join(r['args'])}")
if a.json:
    a.json.write_text(json.dumps({'start': f'{start:08X}', 'end': f'{end:08X}' if end else None, 'calls': rows}, indent=1))
