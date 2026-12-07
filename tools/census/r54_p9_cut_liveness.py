"""r54-p9: prove a Weathering skip window safe by byte analysis (read-only on the retail ELF).

A window skips the console half of a stock stage -- from the effect-cell reader `start`
through the `call 00920B80` at `dispatch` -- and resumes at `join` (the byte after the call).
For the cut to be a pure skip the post-dispatch code must not read any register or stack slot
that the skipped bytes would have produced.  This tool decodes the skipped bytes and every
path from the join to the function's `ret` and reports:

  written_regs   canonical GPRs written by [start, dispatch) that are NOT call-clobbered
  written_stack  [rsp+disp] slots stored by [start, dispatch)
  live_regs      callee-saved GPRs read after `join` before being written (every path)
  live_stack     [rsp+disp] slots read after `join` before being stored
  conflict_*     the intersections: what the thunk must reproduce or the window is unsafe

    py -3.12 tools/census/r54_p9_cut_liveness.py <eboot.elf> [out.tsv]
"""
import struct
import sys
from pathlib import Path

from capstone import CS_ARCH_X86, CS_MODE_64, Cs
from capstone import x86 as X

CALLEE = {'rbx', 'rbp', 'r12', 'r13', 'r14', 'r15'}
CLOBBERED = {'rax', 'rcx', 'rdx', 'rsi', 'rdi', 'r8', 'r9', 'r10', 'r11'}
CANON = {}
for base, names in {
    'rax': ('rax', 'eax', 'ax', 'al', 'ah'), 'rcx': ('rcx', 'ecx', 'cx', 'cl', 'ch'),
    'rdx': ('rdx', 'edx', 'dx', 'dl', 'dh'), 'rbx': ('rbx', 'ebx', 'bx', 'bl', 'bh'),
    'rsi': ('rsi', 'esi', 'si', 'sil'), 'rdi': ('rdi', 'edi', 'di', 'dil'),
    'rbp': ('rbp', 'ebp', 'bp', 'bpl'), 'rsp': ('rsp', 'esp', 'sp', 'spl'),
}.items():
    for n in names:
        CANON[n] = base
for i in range(8, 16):
    for suffix in ('', 'd', 'w', 'b'):
        CANON[f'r{i}{suffix}'] = f'r{i}'

# (name, start, dispatch call, function end bound, function start)
WINDOWS = (
    ('reset', 0x0315DCFC, 0x0315DED9, 0x0315F000, 0x0315CB80),
    ('accumulate', 0x0633AF55, 0x0633B0F3, 0x0633B210, 0x0633AA60),
    ('classifier', 0x0633BFE2, 0x0633C15A, 0x0633B760 + 0x2000, 0x0633B760),
    ('generator', 0x0633C8E8, 0x0633CA6A, 0x0633B760 + 0x2000, 0x0633B760),
)


def loader(data):
    p = struct.unpack_from('<Q', data, 32)[0]
    size, count = struct.unpack_from('<HH', data, 54)
    loads = []
    for i in range(count):
        kind, _, off, va, _, length = struct.unpack_from('<IIQQQQ', data, p + i * size)
        if kind == 1:
            loads.append((va, va + length, off))

    def read(va, n):
        for s, e, o in loads:
            if s <= va and va + n <= e:
                return data[o + va - s:o + va - s + n]
        raise ValueError(f'not file-backed {va:#x}')
    return read


def main():
    elf = Path(sys.argv[1])
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    read = loader(elf.read_bytes())
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True

    def decode(va):
        for ins in md.disasm(read(va, 16), va, 1):
            return ins
        raise ValueError(f'undecodable {va:#x}')

    def canon(reg, ins):
        return CANON.get(ins.reg_name(reg))

    def stack_slot(ins):
        for op in ins.operands:
            if op.type == X.X86_OP_MEM and op.mem.base == X.X86_REG_RSP and op.mem.index == 0:
                return op.mem.disp
        return None

    rows = []
    for name, start, dispatch, bound, fn_start in WINDOWS:
        written, wstack = set(), set()
        va = start
        while va < dispatch:
            ins = decode(va)
            _, w = ins.regs_access()
            for r in w:
                c = canon(r, ins)
                if c:
                    written.add(c)
            slot = stack_slot(ins)
            if slot is not None and ins.mnemonic.startswith(('mov', 'vmov')) \
                    and ins.operands[0].type == X.X86_OP_MEM:
                wstack.add(slot)
            va += ins.size
        assert va == dispatch, f'{name}: window does not decode to the dispatch call'
        call = decode(dispatch)
        assert call.mnemonic == 'call' and call.op_str == '0x920b80', (name, call.op_str)
        join = dispatch + call.size
        # every path from the join (worklist; stop at ret / unconditional leave of the bound)
        live_regs, live_stack = set(), set()
        seen, work = set(), [(join, frozenset(), frozenset())]
        while work:
            va, killed, kstack = work.pop()
            while va < bound and (va, killed, kstack) not in seen:
                seen.add((va, killed, kstack))
                ins = decode(va)
                if ins.mnemonic in ('ret', 'int3', 'ud2'):
                    break
                r, w = ins.regs_access()
                for reg in r:
                    c = canon(reg, ins)
                    if c in CALLEE and c not in killed:
                        live_regs.add(c)
                slot = stack_slot(ins)
                if slot is not None and ins.mnemonic != 'lea':
                    if ins.mnemonic.startswith(('mov', 'vmov')) and ins.operands[0].type == X.X86_OP_MEM:
                        kstack = kstack | {slot}
                    elif slot not in kstack:
                        live_stack.add(slot)
                for reg in w:
                    c = canon(reg, ins)
                    if c:
                        killed = killed | {c}
                if ins.mnemonic == 'call':
                    killed = killed | CLOBBERED
                if ins.mnemonic == 'jmp' and ins.operands[0].type == X.X86_OP_IMM:
                    va = ins.operands[0].imm
                    continue
                if ins.mnemonic.startswith('j') and ins.operands[0].type == X.X86_OP_IMM:
                    work.append((ins.operands[0].imm, killed, kstack))
                va += ins.size
        # branch targets that land inside the window from anywhere else in the function
        entries = set()
        va = fn_start
        while va < bound:
            ins = decode(va)
            if ins.mnemonic == 'jmp' or ins.mnemonic.startswith('j') or ins.mnemonic == 'call':
                if ins.operands and ins.operands[0].type == X.X86_OP_IMM:
                    tgt = ins.operands[0].imm
                    if start < tgt < join and not (start <= va < join):
                        entries.add(f'{va:08X}->{tgt:08X}')
            va += ins.size
            if va > join + 0x600 and ins.mnemonic == 'ret':
                break
        wr = sorted(w for w in written if w in CALLEE)
        rows.append({
            'window': name, 'start': f'{start:08X}', 'dispatch': f'{dispatch:08X}', 'join': f'{join:08X}',
            'written_callee_saved': ','.join(wr),
            'written_stack': ','.join(f'{s:#x}' for s in sorted(wstack)),
            'live_callee_saved_after_join': ','.join(sorted(live_regs)),
            'live_stack_after_join': ','.join(f'{s:#x}' for s in sorted(live_stack)),
            'conflict_regs': ','.join(sorted(set(wr) & live_regs)),
            'conflict_stack': ','.join(f'{s:#x}' for s in sorted(wstack & live_stack)),
            'branches_into_window': ','.join(sorted(entries)),
        })
    header = list(rows[0])
    lines = ['\t'.join(header)] + ['\t'.join(str(r[h]) for h in header) for r in rows]
    text = '\n'.join(lines) + '\n'
    if out:
        out.write_text(text)
    print(text)


if __name__ == '__main__':
    main()
