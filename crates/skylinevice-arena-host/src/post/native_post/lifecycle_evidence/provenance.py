"""Conservative intra-function reaching definitions for selected post operands.
Does not resolve call side effects or aliasing. Output includes all CFG predecessors.
"""
import collections
import struct
from pathlib import Path
from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_GRP_JUMP
from capstone.x86_const import X86_OP_MEM, X86_OP_IMM, X86_REG_RSP
b = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf').read_bytes()
phoff = struct.unpack_from('<Q', b, 32)[0]
phsize, phnum = struct.unpack_from('<HH', b, 54)
start, end = 0x3837D00, 0x3859A8F
for i in range(phnum):
    typ, flags, off, va, _, fs, _, _ = struct.unpack_from('<IIQQQQQQ', b, phoff+i*phsize)
    if typ == 1 and va <= start < end <= va+fs:
        code = b[off+start-va:off+end-va]
        break
md = Cs(CS_ARCH_X86, CS_MODE_64)
md.detail = True
ins = {x.address: x for x in md.disasm(code, start)}
pred = collections.defaultdict(list)
for va, x in ins.items():
    nxt = va+x.size
    if x.mnemonic.startswith('ret'): continue
    if x.group(CS_GRP_JUMP):
        if x.operands[0].type == X86_OP_IMM:
            pred[x.operands[0].imm].append(va)
        if x.mnemonic == 'jmp': continue
    if nxt in ins: pred[nxt].append(va)
def fmt(x): return f'{x.address:08X}: {x.mnemonic} {x.op_str}'
def reaches(site, defines):
    work = list(pred[site]); seen = set(); result = set()
    while work:
        va = work.pop()
        if va in seen: continue
        seen.add(va)
        x = ins[va]
        if defines(x): result.add(va)
        else: work.extend(pred[va])
    return sorted(result)
def reg12(x):
    return any(x.reg_name(r) in ['r12','r12d','r12w','r12b'] for r in x.regs_access()[1])
def stack40(x):
    for op in x.operands:
        if op.type == X86_OP_MEM and op.mem.base == X86_REG_RSP and op.mem.index == 0:
            if op.access & 2 and op.mem.disp <= 0x40 < op.mem.disp+op.size: return True
    return False
print('instructions', len(ins), 'last', hex(max(ins)))
for site, defs in [(0x3842205, reg12), (0x3841CB9, stack40), (0x3842205, stack40)]:
    print(f'REACH {site:08X} {defs.__name__}')
    for va in reaches(site, defs): print(fmt(ins[va]))
