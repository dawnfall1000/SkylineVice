#!/usr/bin/env python3
"""Offline f1 audit: walk original x64 CFGs, compare staged PE and r49 FXDB receipts."""

import argparse
import csv
import hashlib
import mmap
import struct
from pathlib import Path

import capstone as cs
import pefile
from capstone import x86

SHIFT = 0x10000
ROOTS = [(0x062F6D30, 0x062FBA30), (0x062FCD80, 0x062FD312)]
SITES = {
    0x062F6D30: 'frame job', 0x036A512C: 'frame job caller',
    0x062F6DDF: 'earlier deferred-lighting-buffer guard',
    0x062F7B99: 'earlier mode-two member 2 guard',
    0x062F898E: 'earlier mode-two alias 1 guard',
    0x062F8BD6: 'laser', 0x062F8E55: 'reset tile masks',
    0x062F91B4: 'portal PSO', 0x062F9B83: 'reset shadow bounds',
    0x062FA3B4: 'point', 0x062FA3D8: 'capsule', 0x062FA3FC: 'quad', 0x062FA424: 'spot',
    0x062FA67D: 'derive clusters', 0x062FA9A4: 'shadow vtable offsets',
    0x062FB8A3: 'laser fallback', 0x062FCE7C: 'mode-two member 3 bind',
    0x062FCF77: 'proxy PSO', 0x062FD152: 'proxy draw emitter',
    0x00300190: 'shared emitter entry', 0x062EEEFA: 'constructor zero store root 36',
    0x062EEF01: 'constructor zero store root 42',
    0x02C170EF: 'index 36 factory', 0x02C17169: 'index 42 factory',
    0x062FA395: 'index 36 status', 0x062FA412: 'index 42 status',
}
GUARDS = {
    **dict.fromkeys((0x062F8BD6, 0x062F8E55, 0x062F91B4, 0x062F9B83,
                    0x062FA67D, 0x062FA9A4, 0x062FB8A3, 0x062FCF77),
                    'skylinevice_guard_deferred_tiled_consumer'),
    **dict.fromkeys((0x062F7B99, 0x062F898E, 0x062FCE7C),
                    'skylinevice_check_row180_mode2_buffer_read'),
    0x062F6DDF: 'skylinevice_guard_deferred_lighting_buffer',
}
SHADER_IDS = {
    'VS': {154, 156, 158, 160, 161}, 'PS': {344, 345},
    'CS': {277, 278, 279, 281, 282, 283, 284, 285, 286},
}


def disassembler():
    md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
    md.detail = True
    return md


class Elf:
    def __init__(self, data):
        if data[:6] != b'\x7fELF\x02\x01':
            raise ValueError('expected 64-bit little-endian ELF')
        self.data = data
        phoff = struct.unpack_from('<Q', data, 32)[0]
        entsize, count = struct.unpack_from('<HH', data, 54)
        self.headers = [struct.unpack_from('<IIQQQQQQ', data, phoff + entsize * i)
                        for i in range(count)]

    def read(self, va, length):
        for kind, _, offset, start, _, size, _, _ in self.headers:
            if kind == 1 and start <= va and va + length <= start + size:
                origin = offset + va - start
                return self.data[origin:origin + length]
        raise ValueError(f'not a file-backed ELF range: {va:08X}+{length}')

    def init_pc(self):
        _, _, offset, _, _, size, _, _ = next(h for h in self.headers if h[0] == 2)
        tags = dict(struct.iter_unpack('<QQ', self.data[offset:offset + size]))
        return tags[12]


def immediate(insn):
    if insn.operands and insn.operands[0].type == x86.X86_OP_IMM:
        return insn.operands[0].imm
    return None


def walk(md, elf, start, end):
    """Follow original branches, leaving calls and exits in a separate ledger."""
    code = elf.read(start, end - start)
    visited, edges = {}, set()
    pending = [start]
    while pending:
        pc = pending.pop()
        while pc not in visited:
            if not start <= pc < end:
                raise ValueError(f'fall-through left {start:08X} at {pc:08X}')
            insn = next(md.disasm(code[pc - start:pc - start + 15], pc, count=1), None)
            if insn is None:
                raise ValueError(f'undecodable reachable byte {pc:08X}')
            visited[pc] = insn
            if insn.group(cs.CS_GRP_RET) or insn.mnemonic in ('ud2', 'int3'):
                edges.add((pc, 'exit', insn.mnemonic))
                break
            if insn.group(cs.CS_GRP_CALL):
                dst = immediate(insn)
                kind = 'direct-call' if dst else ('ELF-zero-call' if dst == 0 else 'indirect-call')
                edges.add((pc, kind, f'{dst:08X}' if dst else insn.op_str))
            if insn.group(cs.CS_GRP_JUMP):
                dst = immediate(insn)
                edge = f'{dst:08X}' if dst is not None else insn.op_str
                if dst is not None and start <= dst < end:
                    edges.add((pc, 'branch', edge))
                    pending.append(dst)
                else:
                    edges.add((pc, 'tail-frontier', edge))
                if insn.mnemonic == 'jmp':
                    break
            pc = insn.address + insn.size
    return visited, edges


def pe_bytes(pe, elf_va, sizes):
    return pe.get_data(elf_va + SHIFT, sizes)


def named_iat(pe):
    pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY['IMAGE_DIRECTORY_ENTRY_IMPORT']])
    return {entry.address - pe.OPTIONAL_HEADER.ImageBase: entry.name.decode('ascii')
            for library in pe.DIRECTORY_ENTRY_IMPORT for entry in library.imports if entry.name}


def first_thunk_import(md, pe, rva, iat):
    # The checked bridge is the first indirect call in all f1 guard thunks.
    for i in md.disasm(pe.get_data(rva, 0x200), rva):
        if i.mnemonic != 'call' or not i.operands:
            continue
        op = i.operands[0]
        if op.type == x86.X86_OP_MEM and op.mem.base == x86.X86_REG_RIP:
            return iat.get(i.address + i.size + op.mem.disp, '')
    return ''


def xrefs(md, elf, start, length):
    for i in md.disasm(elf.read(start, length), start):
        refs = [f'{i.address + i.size + o.mem.disp:08X}' for o in i.operands
                if o.type == x86.X86_OP_MEM and o.mem.base == x86.X86_REG_RIP]
        yield i, ','.join(refs)


def check_constructor(md, elf, pes):
    assert elf.init_pc() == 0x10
    r_offset, r_info, r_addend = struct.unpack('<QQQ', elf.read(0x0F4B5240, 24))
    assert (r_offset, r_info, r_addend) == (0x0A3EBC50, 8, 0x062ED910)
    assert ('0A3ED960' in dict((i.address, r) for i, r in xrefs(md, elf, 0x10, 0x5b))[0x45])
    # The second DT_INIT loop visits the .ctors slots backwards from A3ED960,
    # stops on -1, and invokes every nonzero word. Verify the PE pointer table
    # actually contains the relocated constructor and no intervening sentinel.
    table_bytes = 0x0A3ED968 - r_offset
    for pe in pes:
        words = tuple(v for v, in struct.iter_unpack('<Q', pe_bytes(pe, r_offset, table_bytes)))
        assert words[0] == pe.OPTIONAL_HEADER.ImageBase + SHIFT + r_addend, hex(words[0])
        assert (1 << 64) - 1 not in words, 'early .ctors sentinel before the f1 constructor'

    # Do not mistake .entry's two dependency-module InitRva calls for a call
    # into the title. Prove the one-time constructor's only exact address use
    # in the original image instead: no literal branch or RIP LEA reaches it.
    needles = struct.pack('<Q', r_addend)
    pointers = []
    p = elf.data.find(needles)
    while p != -1:
        pointers.append(p)
        p = elf.data.find(needles, p + 1)
    assert len(pointers) == 1 and elf.data[pointers[0] - 16:pointers[0] + 8] == elf.read(0x0F4B5240, 24)
    for kind, flags, offset, start, _, size, _, _ in elf.headers:
        if kind != 1 or not flags & 1:
            continue
        for op, disp_start in ((b'\xe8', 1), (b'\xe9', 1), (b'\x8d', 2)):
            p = elf.data.find(op, offset, offset + size)
            while offset <= p <= offset + size - disp_start - 4:
                if (disp_start == 1 or elf.data[p + 1] & 0xC7 == 0x05):
                    rel, = struct.unpack_from('<i', elf.data, p + disp_start)
                    assert start + p - offset + disp_start + 4 + rel != r_addend, f'direct reference at {p:#x}'
                p = elf.data.find(op, p + 1, offset + size)
    return f'{r_offset:08X}', f'{r_addend:08X}', table_bytes // 8, f'{pointers[0]:08X}'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('elf', 'stock', 'staged', 'lower_report', 'output'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    md = disassembler()
    stock, staged = [pefile.PE(str(x), fast_load=True) for x in (args.stock, args.staged)]
    assert stock.FILE_HEADER.Machine == staged.FILE_HEADER.Machine == 0x8664
    with args.elf.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data, \
            (args.output / 'f1-cfg.tsv').open('w', encoding='utf-8', newline='') as cfg, \
            (args.output / 'f1-pe.tsv').open('w', encoding='utf-8', newline='') as pe_out:
        elf = Elf(data)
        print('ELF SHA256', hashlib.sha256(data).hexdigest())
        print('constructor slot, callee, table span in words, sole literal file offset:',
              check_constructor(md, elf, (stock, staged)))
        cfg_writer = csv.writer(cfg, delimiter='\t', lineterminator='\n')
        cfg_writer.writerow(['root', 'site_elf', 'bytes', 'instruction', 'rip_ref_elf', 'edges'])
        for start, end in ROOTS:
            instructions, edges = walk(md, elf, start, end)
            missing = {a for a in SITES if start <= a < end} - instructions.keys()
            assert not missing, [f'{x:08X}' for x in missing]
            by_site = {}
            for site, kind, target in sorted(edges):
                by_site.setdefault(site, []).append(f'{kind}:{target}')
            for va, i in sorted(instructions.items()):
                refs = [f'{va + i.size + o.mem.disp:08X}' for o in i.operands
                        if o.type == x86.X86_OP_MEM and o.mem.base == x86.X86_REG_RIP]
                cfg_writer.writerow([f'{start:08X}', f'{va:08X}', i.bytes.hex(),
                                     f'{i.mnemonic} {i.op_str}', ','.join(refs), ','.join(by_site.get(va, []))])
            print(f'{start:08X}: {len(instructions)} instructions, {len(edges)} edges, '
                  f'{sum(k == "ELF-zero-call" for _, k, _ in edges)} zero-call frontiers')
        pe_writer = csv.writer(pe_out, delimiter='\t', lineterminator='\n')
        pe_writer.writerow(['site_elf', 'role', 'elf', 'stock_pe', 'stage_pe', 'stage_disposition',
                            'stage_jmp_rva', 'stage_thunk_first_import'])
        iat = named_iat(staged)
        for va, role in sorted(SITES.items()):
            i = next(md.disasm(elf.read(va, 15), va, count=1))
            original = pe_bytes(stock, va, i.size)
            installed = pe_bytes(staged, va, max(i.size, 5))
            assert original == i.bytes, f'baseline mismatch {va:08X}'
            patched = installed[:i.size] != original
            stage_jump = ''
            bridge = ''
            if patched and installed[0] == 0xE9:
                rva = va + SHIFT + 5 + struct.unpack_from('<i', installed, 1)[0]
                assert staged.get_data(rva, 1), f'unbacked hook address {rva:08X}'
                stage_jump = f'{rva:08X}'
                if va in GUARDS:
                    bridge = first_thunk_import(md, staged, rva, iat)
            if va in GUARDS:
                assert bridge == GUARDS[va], f'{va:08X}: got {bridge!r}, expected {GUARDS[va]}'
            pe_writer.writerow([f'{va:08X}', role, original.hex(), original.hex(), installed.hex(),
                                'detour' if stage_jump else ('changed' if patched else 'stock'), stage_jump,
                                bridge])
        call = next(md.disasm(elf.read(0x036A512C, 5), 0x036A512C))
        assert immediate(call) == ROOTS[0][0]
    for name in ('stock', 'staged'):
        with getattr(args, name).open('rb') as f:
            print(name, 'PE SHA256', hashlib.file_digest(f, 'sha256').hexdigest())
    with args.lower_report.open(encoding='utf-8', newline='') as report, \
            (args.output / 'f1-stage-report.tsv').open('w', encoding='utf-8', newline='') as relevant:
        records = csv.DictReader(report, delimiter='\t')
        if records.fieldnames is None:
            raise ValueError('missing lower-report header')
        out = csv.DictWriter(relevant, records.fieldnames, delimiter='\t', lineterminator='\n')
        out.writeheader()
        found = set()
        for row in records:
            vs = row['stage'], int(row['ordinal'])
            if row['effect'] == 'deferred_tiled' and vs[1] in SHADER_IDS.get(vs[0], set()):
                out.writerow(row)
                found.add(vs)
        print('deferred_tiled reflection IDs:', sorted(found))
        assert found == {(s, o) for s, ordinals in SHADER_IDS.items() for o in ordinals}


if __name__ == '__main__':
    main()
