"""Offline retail command-span census; outputs TSV with ELF addresses and PE state.

Usage: py -3.12 -B tools/census/r57_a4_command_span.py ELF STOCK_PE STAGED_PE
Scope: indexed mov pushes with nearby +450/+458 FIFO fields, direct E8/E9
edges to the shared push helper, and +1E690 publications in 00240EF0.
"""

import functools
import re
import struct
import sys

from capstone import x86
import pefile

from r53_z1_elf import Elf, rip_target


PUSH = re.compile(rb'[\x48-\x4f]\x89[\x44\x4c\x54\x5c\x64\x6c\x74\x7c][\xc0-\xff]\x50')
PUSH_HELPER = 0x08BBCEA0
CONTEXT = 0x0E6B70A0
TABLE = 0x09ED2950
TABLE_COUNT = 6
CALLBACK_LOADS = {0x06454A5F: 0x06454990, 0x06454BEF: 0x06454B20}
TYPED_ENTRY = 0x00240EF0
# Tag construction -> count store. A tagged arm can share its publication
# with an untagged range arm; the count store does not classify the record.
TYPED_WRITERS = {
    0x00241BC9: 0x00241C11, 0x00241C4C: 0x00241C7F,
    0x00243476: 0x002434BE, 0x00243502: 0x00243538,
    0x00244D17: 0x00244D54, 0x0024558B: 0x002455D8,
    0x00245CE0: 0x00245D14, 0x00245F7E: 0x00243538,
    0x00245FBB: 0x00243538, 0x002460B5: 0x002460FB,
    0x00246864: 0x002468A7,
}
ANCHORS = {
    0x06F6539C: 'publish job scheduler context',
    0x08BBCED1: 'shared push writes callback',
    0x08BD1B77: 'dequeue scheduler FIFO job',
    0x08BD1BD6: 'select event-slot versus active worker path',
    0x08BD1D04: 'publish job to slot',
    0x08BD1DFE: 'publish slot to worker FIFO',
    0x08BBD0CF: 'dequeue slot from worker FIFO',
    0x08BBEF53: 'invoke job callback',
    0x08BBEF9F: 'separate slot close after callback',
    0x08BC1C6A: 'publish closed node to slot',
    0x08BD1EB2: 'stock event-slot submit',
    0x08BD1EBA: 'submit-return CPU credit',
    0x08BD23BA: 'active worker invokes the same job+8 ABI without the event slot',
    0x08BD2412: 'active worker teardown before submit',
    0x08BD24D2: 'separate active-context submit',
    0x08BD2523: 'active worker returns the CPU job to the free list',
    0x024A01CE: 'scheduled compute push retire chain',
    0x024A01FE: 'scheduled compute wrapper calls batch builder',
    0x024A2409: 'batch builder scheduled dispatch A',
    0x024A287C: 'batch builder scheduled dispatch B',
    0x0634E710: 'ACB dispatch encoder entry',
    0x0023B199: 'ACB tag construction',
    0x0023B1C8: 'ACB list publication',
    0x0023B0B1: 'ACB overflow calls DCB consumer',
    0x0023B0D5: 'ACB overflow calls DCB consumer',
    0x0131701E: 'payload child close joins aggregate',
    0x0131702C: 'zero payload stock storage close',
    0x013170B9: 'install stock successor on either close branch',
}


def main(elf_path, stock_path, stage_path):
    elf = Elf(elf_path)
    stock, stage = (pefile.PE(path, fast_load=True) for path in (stock_path, stage_path))
    base, off, size, _ = elf.text
    assert base == 0
    code = elf.data[off:off + size]

    @functools.lru_cache(maxsize=256)
    def body(bounds):
        return elf.insns(*bounds)

    def state(va, size):
        raw = elf.read(va, size)
        assert stock.get_data(va + 0x10000, size) == raw, f'stock PE mismatch at {va:08X}'
        return 'stock' if stage.get_data(va + 0x10000, size) == raw else 'patched'

    def emit(kind, ins, target, note):
        print(f'{kind}\t{ins.address:08X}\t{target}\t{ins.bytes.hex()}\t'
              f'{state(ins.address, ins.size)}\t{note}')

    def matching(va, insns):
        return next((i for i in insns if i.address == va), None)

    print('kind\tsite_elf\tcallback_or_publication\telf_bytes\tstage\tevidence')
    for m in PUSH.finditer(code):
        va = m.start()
        nearby = code[max(va - 384, 0):va + 64]
        if not all(struct.pack('<I', d) in nearby for d in (0x450, 0x458)):
            continue
        bounds = elf.func(va)
        if not bounds or not (push := matching(va, body(bounds))):
            continue
        before = [i for i in body(bounds) if va - 384 <= i.address < va]
        if va != 0x08BBCF17 and not any(rip_target(i) == CONTEXT for i in before):
            continue
        dst, src = push.operands
        assert dst.mem.disp == 0x50 and dst.mem.scale == 8
        writer = next(i for i in reversed(before) if i.mnemonic == 'mov'
                      and i.operands[0].type == x86.X86_OP_MEM
                      and i.operands[0].mem.base == src.reg and i.operands[0].mem.disp == 8)
        reg = writer.operands[1].reg
        if va == 0x08BBCF17:
            target = 'rdx (shared helper input)'
        elif va in CALLBACK_LOADS:
            load = matching(CALLBACK_LOADS[va], body(bounds))
            assert load and load.operands[0].reg == reg
            target = f'table 09ED2950 ({load.address:08X})'
        else:
            lea = next(i for i in reversed(before) if i.address < writer.address
                       and i.mnemonic == 'lea' and i.operands[0].reg == reg
                       and rip_target(i) is not None)
            target = f'{rip_target(lea):08X} ({lea.address:08X})'
        emit('job_push', push, target,
             f'function {bounds[0]:08X}; +8 writer {writer.address:08X} {writer.bytes.hex()}'
             f' {state(writer.address, writer.size)}')

    for m in re.finditer(rb'[\xe8\xe9]', code):
        va = m.start()
        if va + 5 > size or va + 5 + struct.unpack_from('<i', code, va + 1)[0] != PUSH_HELPER:
            continue
        bounds = elf.func(va)
        ins = matching(va, body(bounds)) if bounds else None
        if not ins or ins.mnemonic not in ('jmp', 'call'):
            continue
        lea = next(i for i in reversed(body(bounds)) if i.address < va and i.mnemonic == 'lea'
                   and i.operands[0].reg == x86.X86_REG_RDX and rip_target(i) is not None)
        emit('shared_push_caller', ins, f'{rip_target(lea):08X} ({lea.address:08X})',
             f'function {bounds[0]:08X}; callback in RDX')

    # Original RELA table segment; R_X86_64_RELATIVE addends, not zero raw slots.
    rela_bytes = elf.read(0x0E7D14C8, 0xE3A4C8)
    assert rela_bytes is not None
    reloc = {addr: addend for addr, info, addend in struct.iter_unpack('<QQq', rela_bytes)
             if info == 8 and TABLE <= addr < TABLE + 32 * TABLE_COUNT}
    for row in range(TABLE_COUNT):
        addr = TABLE + row * 32
        stage_state = state(addr, 16)
        for col, push in ((0x10, 0x06454A5F), (0x18, 0x06454BEF)):
            ea = addr + col
            target = reloc[ea]
            bounds = elf.func(target)
            assert bounds is not None and bounds[0] == target

            def relocated_target(pe):
                return (struct.unpack('<Q', pe.get_data(ea + 0x10000, 8))[0]
                        - pe.OPTIONAL_HEADER.ImageBase - 0x10000)

            assert relocated_target(stock) == target
            same = 'stock' if relocated_target(stage) == target else 'patched'
            print(f'callback_rela\t{ea:08X}\t{target:08X}\t-\t{same}\t'
                  f'push {push:08X}; row {row}; row gate metadata {stage_state}')

    bounds = elf.func(TYPED_ENTRY)
    assert bounds is not None and bounds[0] == TYPED_ENTRY
    typed = body(bounds)
    pubs = set()
    tags = set()
    for ins in typed:
        if ins.mnemonic == 'mov' and ins.operands[0].type == x86.X86_OP_MEM \
                and ins.operands[0].mem.disp == 0x1E690:
            src = ins.operands[1]
            kind = 'dcb_list_reset' if src.type == x86.X86_OP_IMM and src.imm == 0 \
                else 'dcb_list_publish'
            if kind == 'dcb_list_publish':
                pubs.add(ins.address)
            emit(kind, ins, 'ctx+1E690', ins.op_str)
        bit29 = (ins.mnemonic == 'lea' and '+ 0x20000000]' in ins.op_str
                 or ins.mnemonic == 'or' and ins.op_str.endswith(', 0x20000000'))
        if bit29:
            pub = TYPED_WRITERS.get(ins.address)
            if pub is None:
                emit('bit29_candidate', ins, '-', ins.op_str)
            else:
                tags.add(ins.address)
                emit('typed_writer', ins, f'{pub:08X}', ins.op_str)
    assert tags == TYPED_WRITERS.keys() and set(TYPED_WRITERS.values()) <= pubs
    for va, note in ANCHORS.items():
        ins = next(elf.md.disasm(elf.read(va, 16), va, count=1))
        emit('anchor', ins, '-', f'{ins.mnemonic} {ins.op_str}; {note}')


if __name__ == '__main__':
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
