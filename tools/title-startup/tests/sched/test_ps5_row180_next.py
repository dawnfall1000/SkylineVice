"""Byte-check and exercise the row 180 next-stops effect-declaration owner.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_next.py [--attach] [--cargo]

* preflight: original entry/anchors in ELF and baseline PE; the r4 PE entry
  is already detoured but caller anchors still match. Damaged anchors fail atomically.
* proof: Capstone re-proves all admitted continuations and checks the stock refusal
  partition. It walks caller-local successors; separately seeded publication readers
  identify unsafe field reads that a local-only walk would miss.
* Rust table: ``SITES`` equals the Python table.
* x64 fixture: the emitted thunk runs in-process against a mock image: stock replay
  keeps the guest return word and both argument registers; native returns the CPU
  object with ``(image, name, flags, return word)`` marshalled to the bridge.
* --attach: scratch copy of attach_ps5_arena.py with the installer added; the full
  integrated attach must succeed and the entry JMP is read back from the staged PE.
* --cargo: unit tests of the Rust module in a scratch copy of arena-host.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import ctypes as c
import functools
import os
import re
import shutil
import struct
import subprocess

import capstone
from capstone import x86_const as X

from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_next import ANCHORS, ENTRY, EXPORTS, SITES, install_row180_next
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-effects2'
SRC = ROOT / 'crates/skylinevice-arena-host/src/sched/startup_row180_next.rs'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
# r4 is a read-only comparison. Its entry is already detoured; its caller anchors must still be stock.
IMAGES = [('_decomp/ps5-retail/eboot.elf', True, False),
          ('target/ps5-boot-current/retail.exe', False, False),
          ('target/wk-integ-r4/retail.exe', False, True)]
WINDOWS = (ENTRY,)
ALL = (*WINDOWS, *ANCHORS)
ALLOWED_FIELDS = {0xC80, 0xCF8}


def _install(read, scene, patches):
    install_row180_next(scene, 0x10000000, lambda _: 0x10001000, lambda *p: patches.append(p), read)


def preflight():
    expected = {va: bytes.fromhex(h) for va, h in ALL}
    for path, is_elf, attached in IMAGES:
        full = ROOT / path
        assert full.is_file(), path
        got = dict(zip(expected, observations(full, is_elf, [(va, len(b)) for va, b in expected.items()]),
                       strict=True))
        if attached:
            entry = got.pop(ENTRY[0])
            assert entry[0] == 0xE9 and entry[5] == 0x90, entry.hex()
            assert got == {va: raw for va, raw in expected.items() if va != ENTRY[0]}, path
            stock = observations(full, False, [(a, 5) for a in CALLERS])
            assert all(p == _elf(a, 5) for a, p in zip(CALLERS, stock, strict=True))
            print(f'{path}: entry JMP and {len(ANCHORS)} original anchors; all {len(CALLERS)} stock call bytes match')
            continue
        assert got == expected, (path, [hex(v) for v in expected if got[v] != expected[v]])
        scene, patches = bytearray(), []
        _install(lambda rva, n: got[rva - 0x10000][:n], scene, patches)
        assert len(patches) == 1 and patches[0][0] == _pe(ENTRY[0])
        print(f'{path}: entry window + {len(ANCHORS)} anchors identical; {len(scene)} thunk bytes')
    for bad, original in expected.items():
        for byte in {0, len(original) - 1}:
            damaged = bytearray(original)
            damaged[byte] ^= 1
            data = {**expected, bad: bytes(damaged)}
            scene, patches = bytearray(), []
            try:
                _install(lambda rva, n: data[rva - 0x10000][:n], scene, patches)
            except ValueError:
                assert not scene and not patches
            else:
                raise AssertionError(f'accepted damaged byte at {bad:#x}+{byte}')
    print(f'{2 * len(expected)} damaged edge bytes all rejected atomically')


def _elf(va, n):
    return observations(ELF, True, [(va, n)])[0]


def proof():
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    assert len(CALLERS) == 31
    for call, name, lea, lea_bytes in SITES:
        raw = _elf(call, 5)
        assert raw[0] == 0xE8 and call + 5 + struct.unpack_from('<i', raw, 1)[0] == ENTRY[0], hex(call)
        ins = _elf(lea, 7)
        assert ins == bytes.fromhex(lea_bytes) and ins[:3] == b'\x48\x8d\x3d'
        string_va = lea + 7 + struct.unpack_from('<i', ins, 3)[0]
        assert _elf(string_va, len(name) + 1) == name.encode() + b'\0', (hex(call), name)
        between = list(md.disasm(_elf(lea + 7, call - lea - 7), lea + 7))
        assert between and between[-1].address + between[-1].size == call
        assert [i.bytes.hex() for i in between if X.X86_REG_ESI in i.regs_access()[1]] == ['31f6']
        assert all(not i.mnemonic.startswith('j') and i.mnemonic != 'call' and
                   X.X86_REG_RDI not in i.regs_access()[1] for i in between)
        fields, bad, pubs = taint(md, call, (CALLERS[call],))
        assert not bad, (hex(call), bad)
        if call in PUBLICATION_ONLY:
            assert not fields and pubs == [PUBLICATION_ONLY[call]], (hex(call), fields, pubs)
        else:
            assert {f for f, _, _ in fields} == ALLOWED_FIELDS, (hex(call), fields)
    print(f'retail proof: {len(SITES)} exact-name/zero-flag sites, including four scans and two publication-only sites')

    def seed_read(cell, load, chunk):
        i = next(md.disasm(_elf(load, 15), load, 1))
        src = i.operands[1]
        assert i.mnemonic == 'mov' and src.type == X.X86_OP_MEM and src.mem.base == X.X86_REG_RIP
        assert load + i.size + src.mem.disp == cell
        return taint(md, load, (chunk,), seed=(i.reg_name(i.operands[0].reg),), start=load+i.size)

    for call, (cell, load, chunk, read, offset) in READER_WITNESSES.items():
        _, bad, pubs = taint(md, call, (CALLERS[call],))
        direct_cell = cell
        if cell in READER_ALIASES:
            direct_cell, alias_load, alias_store = READER_ALIASES[cell]
            _, _, alias_pubs = seed_read(direct_cell, alias_load, (0x0252BD20, 0x0252C79B))
            assert (alias_store, cell) in alias_pubs
        assert not bad and any(p == direct_cell for _, p in pubs), (hex(call), bad, pubs)
        uses, _, _ = seed_read(cell, load, chunk)
        assert (offset, read, 8) in uses, (hex(call), uses)
    rejected = set(CALLERS) - {call for call, *_ in SITES}
    assert len(rejected) == 25 and set(READER_WITNESSES) <= rejected
    for call in sorted(rejected - set(READER_WITNESSES)):
        _, bad, _ = taint(md, call, (CALLERS[call],))
        assert bad, (hex(call), 'unexplained stock exclusion')
    bad_fields, bad, _ = taint(md, 0x06325562, (CALLERS[0x06325562],))
    assert (0xC68, 0x06325B47, 8) in bad_fields and (0xC78, 0x06325B4E, 8) in bad_fields
    assert any(a == 0x06325B62 and 'rsi' in desc for a, desc in bad)
    print(f'retail refusal proof: {len(rejected)} caller-local or downstream rejections, including sr_denoising')


# ELF caller bounds from the pinned IDB, independently decoded from ELF bytes.
# 31 byte-stock calls in the row-180 direct graph (four originally admitted).
CALLERS = {
    0x0252F389: (0x0252F350, 0x0252FC29),
    0x02992DCD: (0x02992DC0, 0x02992E83),
    0x02996468: (0x02996430, 0x02996ADE),
    0x02996EE2: (0x02996E60, 0x0299700A),
    0x029981FD: (0x029981F0, 0x02998315),
    0x0299DE94: (0x0299DE70, 0x0299E213),
    0x029A0FF1: (0x029A0F70, 0x029A146E),
    0x029A1372: (0x029A0F70, 0x029A146E),
    0x02F2FBEE: (0x02F2F9A0, 0x02F30769),
    0x02F2FE64: (0x02F2F9A0, 0x02F30769),
    0x02F319F3: (0x02F31430, 0x02F31B37),
    0x02F31F8F: (0x02F31F10, 0x02F32043),
    0x02F36799: (0x02F365B0, 0x02F369A4),
    0x0394797D: (0x03947970, 0x03947A4F),
    0x03947B09: (0x03947AC0, 0x03947C35),
    0x03948597: (0x03947E20, 0x03948E27),
    0x039489D2: (0x03947E20, 0x03948E27),
    0x03948E3F: (0x03948E30, 0x03948FB2),
    0x0394982A: (0x039497E0, 0x03949A16),
    0x03949B0E: (0x03949A20, 0x03949BE1),
    0x03949B23: (0x03949A20, 0x03949BE1),
    0x03949B38: (0x03949A20, 0x03949BE1),
    0x03949B4D: (0x03949A20, 0x03949BE1),
    0x03949B62: (0x03949A20, 0x03949BE1),
    0x03949B77: (0x03949A20, 0x03949BE1),
    0x03949B9E: (0x03949A20, 0x03949BE1),
    0x03949BB3: (0x03949A20, 0x03949BE1),
    0x03949D52: (0x03949D20, 0x03949E22),
    0x06325562: (0x06325480, 0x063263EF),
    0x06480229: (0x064801E0, 0x064808E8),
    0x064D3006: (0x064D2A90, 0x064D9620),
}

PUBLICATION_ONLY = {0x03949B0E: (0x03949B1C, 0x0B3EF9D8),
                    0x03949BB3: (0x03949BB8, 0x0B3EFA10)}

# Static xrefs in other engine routines disqualify callers whose local walk
# passes. Each tuple seeds an independently decoded load of the published cell.
READER_WITNESSES = {
    0x02F2FBEE: (0x0BE85B78, 0x0644C67D, (0x0644C660, 0x0644C9BF), 0x0644C7D7, 0xC68),
    0x02F36799: (0x0BEFBCD0, 0x06476B75, (0x06476730, 0x06476E7E), 0x06476B94, 0xC68),
    0x064D3006: (0x0E676360, 0x030F5AAE, (0x030F2970, 0x030F6211), 0x030F5AC1, 0xC68),
    0x03949B23: (0x0B9AAA10, 0x0091C98B, (0x0091B310, 0x0091CC9F), 0x0091C99E, 0xC68),
    0x03949B38: (0x0B3EF9E8, 0x0252BD50, (0x0252BD20, 0x0252C79B), 0x0252C553, 0xC68),
    0x03949B4D: (0x0B3EF9F0, 0x0252BD57, (0x0252BD20, 0x0252C79B), 0x0252C5CE, 0xC68),
    0x03949B62: (0x0B3EF9F8, 0x0252BD5E, (0x0252BD20, 0x0252C79B), 0x0252C64C, 0xC68),
    0x03949B77: (0x0B3EFA00, 0x0252BD65, (0x0252BD20, 0x0252C79B), 0x0252C6CA, 0xC68),
    0x03949B9E: (0x0B9AAA38, 0x0091C0F6, (0x0091B310, 0x0091CC9F), 0x0091C109, 0xC68),
}
READER_ALIASES = {0x0B9AAA10: (0x0B3EF9E0, 0x0252BD49, 0x0252BD73),
                  0x0B9AAA38: (0x0B3EFA08, 0x0252BD6C, 0x0252BD96)}

SYSV_ARGS = frozenset(('rdi', 'rsi', 'rdx', 'rcx', 'r8', 'r9'))
SYSV_SAVED = frozenset(('rbx', 'rbp', 'r12', 'r13', 'r14', 'r15', 'rsp'))
GPRS = {alias: names[0] for names in (
    ('rax', 'eax', 'ax', 'al', 'ah'), ('rbx', 'ebx', 'bx', 'bl', 'bh'),
    ('rcx', 'ecx', 'cx', 'cl', 'ch'), ('rdx', 'edx', 'dx', 'dl', 'dh'),
    ('rdi', 'edi', 'di', 'dil'), ('rsi', 'esi', 'si', 'sil'),
    ('rbp', 'ebp', 'bp', 'bpl'), ('rsp', 'esp', 'sp', 'spl'),
    *((f'r{i}', f'r{i}d', f'r{i}w', f'r{i}b') for i in range(8, 16)),
) for alias in names}


def taint(md, site, chunks, *, seed=('rax',), start=None):
    """Track one returned object through every local successor, including cold blocks.

    Abstract state is path-local: exact aliases and qword cells holding the
    pointer. Reject unsupported transformations, memory escapes and call/tail
    arguments rather than treating an unfamiliar operation as a kill. The only
    modeled nonlocal data flow is publication to a fixed RIP slot; consumers
    outside this function require independent evidence.
    """
    regions = [(lo, hi, _elf(lo, hi - lo)) for lo, hi in chunks]

    @functools.lru_cache(maxsize=None)
    def decode(a):
        return next((next(md.disasm(data[a-lo:a-lo+15], a, 1), None)
                     for lo, hi, data in regions if lo <= a < hi), None)

    def reg(i, n):
        return GPRS.get(i.reg_name(n), i.reg_name(n))

    def key(i, mem, rsp):
        if mem.index or mem.segment:
            return None
        base = reg(i, mem.base)
        if base == 'rip':
            return ('abs', i.address + i.size + mem.disp)
        if base == 'rsp':
            return ('rsp', rsp + mem.disp)
        return (base, mem.disp) if base else None

    fields, bad, publications = set(), set(), set()
    work, seen = [(site + 5 if start is None else start, frozenset((r, 255) for r in seed), frozenset(), 0)], set()
    while work:
        state = work.pop()
        if state in seen:
            continue
        seen.add(state)
        if len(seen) > 160000:
            bad.add((site, 'CFG state budget exceeded'))
            break
        a, masked, cells, rsp = state
        masks = dict(masked)
        aliases = set(masks)
        i = decode(a)
        if i is None:
            bad.add((a, 'undecoded local edge'))
            continue
        end = a + i.size
        m, ops = i.mnemonic, i.operands
        next_aliases, next_cells = dict(masks), set(cells)
        read, written = i.regs_access()

        def mask(n, writing=False):
            name = i.reg_name(n)
            if name in ('ah', 'bh', 'ch', 'dh'):
                return 2
            if name == reg(i, n):
                return 255
            if name.startswith('e') or name.startswith('r') and name.endswith('d'):
                return 255 if writing else 15
            return 3 if name.endswith('w') or len(name) == 2 and name[1] in 'xip' else 1

        raw_reads = [o.reg for o in ops if o.type == X.X86_OP_REG and o.access & capstone.CS_AC_READ]
        addr_reads = set()
        for o in ops:
            if o.type != X.X86_OP_MEM:
                continue
            mem = o.mem
            addr_reads.update((reg(i, mem.base), reg(i, mem.index)))
            if reg(i, mem.index) in aliases:
                bad.add((a, f'object used as index: {i.op_str}'))
            if reg(i, mem.base) not in aliases:
                continue
            if masks[reg(i, mem.base)] != 255:
                bad.add((a, f'partial object used as address: {i.op_str}'))
            if m == 'lea':
                bad.add((a, f'object address derived: {i.op_str}'))
                continue
            fields.add((mem.disp, a, o.size))
            if (mem.disp, o.size) not in {(0xC80, 8), (0xCF8, 2)} or mem.index or mem.segment or not o.access & capstone.CS_AC_READ or o.access & capstone.CS_AC_WRITE:
                bad.add((a, f'unsupported field access +{mem.disp:#x}/{o.size}: {i.op_str}'))
        implicit_reads = {reg(i, n) for n in read if reg(i, n) not in addr_reads and masks.get(reg(i, n), 0) & mask(n)}
        implicit_reads.update(reg(i, n) for n in raw_reads if masks.get(reg(i, n), 0) & mask(n))

        def forward(kind):
            args = sorted(aliases & SYSV_ARGS)
            if args:
                bad.add((a, f'object in {kind} arguments {",".join(args)} -> {i.op_str}'))
            for k, v in cells:
                if k == 'rsp' and v >= rsp:
                    bad.add((a, f'object in possible outgoing stack slot rsp+{v-rsp:#x} -> {i.op_str}'))
                if k in SYSV_ARGS:
                    bad.add((a, f'owner slot [{k}+{v:#x}] may escape -> {i.op_str}'))

        if m == 'call':
            forward('call')
            if implicit_reads & aliases:
                bad.add((a, f'object used as indirect callee: {i.op_str}'))
            next_aliases = {r: v for r, v in next_aliases.items() if r in SYSV_SAVED}
        elif m in ('jmp', 'ret', 'ud2'):
            if m == 'ret' and 'rax' in aliases:
                bad.add((a, 'object escapes in RAX at return'))
        elif m.startswith('j'):
            pass
        else:
            for n in written:
                r = reg(i, n)
                if r in next_aliases:
                    remaining = next_aliases[r] & ~mask(n, writing=True)
                    next_aliases.pop(r)
                    if remaining:
                        next_aliases[r] = remaining
            move = m in ('mov', 'movabs') and len(ops) == 2
            src_alias = move and ops[1].type == X.X86_OP_REG and bool(masks.get(reg(i, ops[1].reg), 0) & mask(ops[1].reg))
            src_cell = move and ops[1].type == X.X86_OP_MEM and key(i, ops[1].mem, rsp) in cells
            if src_alias or src_cell:
                dst = ops[0]
                if ops[1].size != 8 or dst.size != 8:
                    bad.add((a, f'truncated object copy: {i.op_str}'))
                elif dst.type == X.X86_OP_REG:
                    next_aliases[reg(i, dst.reg)] = 255 if src_cell else masks[reg(i, ops[1].reg)]
                elif dst.type == X.X86_OP_MEM:
                    k = key(i, dst.mem, rsp)
                    if k is None or k[0] not in ('abs', 'rsp', 'rbp'):
                        bad.add((a, f'object published through an unproven owner: {i.op_str}'))
                    if k is not None:
                        next_cells.add(k)
                        if k[0] == 'abs':
                            publications.add((a, k[1]))
            elif implicit_reads & aliases:
                zero = (m in ('xor', 'sub') and len(ops) == 2 and ops[0].type == ops[1].type == X.X86_OP_REG
                        and ops[0].reg == ops[1].reg and ops[0].size >= 4)
                null_test = m in ('test', 'cmp') and all(o.type != X.X86_OP_MEM for o in ops)
                if not zero and not null_test and m != 'push':
                    bad.add((a, f'unmodeled object use: {m} {i.op_str}'))

            for o in ops:
                if o.type != X.X86_OP_MEM:
                    continue
                k = key(i, o.mem, rsp)
                if o.access & capstone.CS_AC_WRITE and k:
                    if not ((src_alias or src_cell) and ops[0].type == X.X86_OP_MEM):
                        next_cells = {c for c in next_cells
                                      if c[0] != k[0] or not (c[1] < k[1] + o.size and k[1] < c[1] + 8)}
                if o.access & capstone.CS_AC_READ and k in cells and not src_cell:
                    bad.add((a, f'unmodeled use of saved object: {i.op_str}'))
            if m == 'push':
                rsp -= 8
                if ops[0].type == X.X86_OP_REG and reg(i, ops[0].reg) in aliases:
                    next_cells.add(('rsp', rsp))
            elif m == 'pop':
                if ('rsp', rsp) in cells:
                    if ops[0].type == X.X86_OP_REG:
                        next_aliases[reg(i, ops[0].reg)] = 255
                    else:
                        bad.add((a, 'unmodeled object pop'))
                next_cells.discard(('rsp', rsp))
                rsp += 8
            elif m in ('add', 'sub') and len(ops) == 2 and ops[0].type == X.X86_OP_REG and i.reg_name(ops[0].reg) == 'rsp' and ops[1].type == X.X86_OP_IMM:
                rsp += ops[1].imm * (1 if m == 'add' else -1)
            elif 'rsp' in {reg(i,n) for n in written} and any(c[0] == 'rsp' for c in cells):
                bad.add((a, f'unsupported stack change with saved object: {i.op_str}'))

        branch = m.startswith('j')
        if branch:
            if ops[0].type != X.X86_OP_IMM:
                bad.add((a, f'unresolved indirect edge: {i.op_str}'))
            else:
                target = ops[0].imm
                if any(lo <= target < hi for lo, hi, _ in regions):
                    work.append((target, frozenset(next_aliases.items()), frozenset(next_cells), rsp))
                else:
                    forward('tail')
                    if m != 'jmp':
                        bad.add((a, f'conditional branch leaves caller: {i.op_str}'))
        if m not in ('jmp', 'ret', 'ud2'):
            work.append((end, frozenset(next_aliases.items()), frozenset(next_cells), rsp))
    return sorted(fields), sorted(bad), sorted(publications)


def rust_table():
    text = SRC.read_text(encoding='utf-8')
    block = text[text.index('pub(crate) const SITES'):text.index('/// The stock effect-declaration entry')]
    rust = [(int(call.replace('_', ''), 16), effect)
            for call, effect in re.findall(r'call:\s*0x([0-9a-fA-F_]+),\s*effect:\s*"([^"]+)"', block)]
    assert rust == [(call, name) for call, name, _, _ in SITES], rust
    assert 'skylinevice_row180_effect_declare' in text and EXPORTS == (b'skylinevice_row180_effect_declare',)
    print(f'Rust SITES == installer SITES ({len(SITES)} call sites)')


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    image = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 0x04)
    assert image

    def emit(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image + rva, len(data), 0x1000, prot)
        c.memmove(image + rva, bytes(data), len(data))

    scene_rva, iat_rva, mock_rva, cell_rva, cell2_rva, entry_rva = (
        0x0EE00000, 0x0EE10000, 0x0EE20000, 0x0EE30000, 0x0EE31000, 0x0EE40000)
    iat = {EXPORTS[0]: iat_rva}
    scene, patches = bytearray(), []
    installed = {va: bytes.fromhex(h) for va, h in ALL}
    install_row180_next(scene, scene_rva, lambda name: iat[name], lambda *p: patches.append(p),
                        lambda rva, n: installed[rva - 0x10000][:n])
    assert len(patches) == 1
    emit(scene_rva, scene)
    emit(iat_rva, struct.pack('<Q', image + mock_rva), 0x04)
    emit(cell_rva, b'\0' * 64, 0x04)
    emit(cell2_rva, b'\0' * 64, 0x04)
    # Mock native bridge: record (rdi, rsi, rdx, rcx) at cell, return [cell + 32].
    mock = (b'\x48\xb8' + struct.pack('<Q', image + cell_rva)
            + bytes.fromhex('48893848897008488950104889481848 8b4020c3'.replace(' ', '')))
    emit(mock_rva, mock)
    site, original, address, opcode = patches[0]
    assert site == _pe(ENTRY[0]) and opcode == b'\xe9'
    emit(site, opcode + struct.pack('<i', address - site - 5) + b'\x90' * (len(bytes.fromhex(original)) - 5))
    # Stock continuation 03948FC6: record RDI/RSI, return the guest return word, unwind the two pushes.
    stock = (bytes.fromhex('488b4508') + b'\x49\xbb' + struct.pack('<Q', image + cell2_rva)
             + bytes.fromhex('49893b49897308') + bytes.fromhex('415f5dc3'))
    emit(_pe(0x03948FC6), stock)
    # Synthetic callers at each admitted call site: `call 03948FC0; ret`.
    for call, *_ in SITES:
        emit(_pe(call), b'\xe8' + struct.pack('<i', _pe(ENTRY[0]) - _pe(call) - 5) + b'\xc3')
    other = 0x0123_4567
    emit(_pe(other), b'\xe8' + struct.pack('<i', _pe(ENTRY[0]) - _pe(other) - 5) + b'\xc3')

    used = [0]
    NAME, FLAGS = 0xAAAA_BBBB_CCCC_0001, 0x1111_2222_3333_0000

    def call(site_elf, name=NAME, flags=FLAGS):
        at = entry_rva + used[0]
        # The guest shim is SysV; keep Win64's nonvolatile RDI/RSI around it.
        prefix = (bytes.fromhex('5756') + b'\x48\xbf' + struct.pack('<Q', name)
                  + b'\x48\xbe' + struct.pack('<Q', flags))
        code = (prefix + b'\xe8' + struct.pack('<i', _pe(site_elf) - at - len(prefix) - 5)
                + bytes.fromhex('5e5fc3'))
        emit(at, code)
        used[0] += len(code) + 16
        return c.WINFUNCTYPE(c.c_uint64)(image + at)()

    def cell(rva, index):
        return c.c_uint64.from_address(image + rva + 8 * index).value

    try:
        effect = 0x0000_7FF6_1234_5000
        for call_site, *_ in SITES:
            # Native: the bridge result is the object; arguments marshalled in SysV order.
            c.c_uint64.from_address(image + cell_rva + 32).value = effect
            assert call(call_site) == effect
            assert (cell(cell_rva, 0), cell(cell_rva, 1), cell(cell_rva, 2), cell(cell_rva, 3)) == (
                image, NAME, FLAGS, image + _pe(call_site) + 5), hex(call_site)
            # Bridge status 0: the original prologue runs, the guest return word is intact and
            # RDI/RSI reach the stock body untouched.
            c.c_uint64.from_address(image + cell_rva + 32).value = 0
            assert call(call_site) == image + _pe(call_site) + 5
            assert (cell(cell2_rva, 0), cell(cell2_rva, 1)) == (NAME, FLAGS)
        # A caller outside the table reaches the bridge as well (admission is Rust's job) and replays on 0.
        c.c_uint64.from_address(image + cell_rva + 32).value = 0
        assert call(other) == image + _pe(other) + 5
        assert cell(cell_rva, 3) == image + _pe(other) + 5
    finally:
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: native result is returned to the guest caller with (image, name, flags, return word); '
          'status 0 replays the original prologue with the return word and RDI/RSI intact')


def scratch_attach():
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')

    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)

    if 'from installers.sched.attach_ps5_row180_next import ' not in source:
        at = 'from installers.sched.attach_ps5_row180_tailA import EXPORTS as ROW180_TAIL_A, install_row180_tail_a'
        replace_one(at, at + '\nfrom attach_ps5_row180_next import EXPORTS as ROW180_NEXT, install_row180_next')
        replace_one('+ ROW180_TAIL_A + ROW180_C26 + ROW180_C09', '+ ROW180_TAIL_A + ROW180_C26 + ROW180_C09 + ROW180_NEXT')
        at = '    install_row180_tail_a(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
        replace_one(at, at + '\n    install_row180_next(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    assert source.count('    install_row180_next(') == 1
    script = OUT / 'attach_ps5_arena_next.py'
    script.write_text(source, encoding='utf-8')
    staged = OUT / 'retail.exe'
    staged.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', str(script), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(staged)],
                   cwd=ROOT, check=True, env={**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')})
    assert staged.is_file()
    (data,) = observations(staged, False, [(ENTRY[0], 6)])
    assert data[0] == 0xE9 and data[5] == 0x90, data.hex()
    print('full integrated scratch attach: exit 0, entry JMP read back from the staged PE; EXPORTS =',
          [e.decode() for e in EXPORTS])


def cargo_tests():
    work = OUT / 'arena-host'
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(ROOT / 'crates/skylinevice-arena-host', work, ignore=shutil.ignore_patterns('target'))
    out = work / 'src/startup_output.rs'
    text = out.read_text(encoding='utf-8')
    anchor = '#[path = "sched/startup_row180_hair_graph.rs"]\npub(crate) mod startup_row180_hair_graph;'
    module = '#[path = "sched/startup_row180_next.rs"]\npub(crate) mod startup_row180_next;'
    text = text.replace('\r\n', '\n')
    if module not in text:
        assert anchor in text
        out.write_text(text.replace(anchor, anchor + '\n' + module, 1), encoding='utf-8')
    manifest = (work / 'Cargo.toml').read_text(encoding='utf-8')
    manifest = re.sub(r'path\s*=\s*"(\.\./[^"]*)"',
                      lambda m: 'path = "' + (ROOT / 'crates/skylinevice-arena-host' / m.group(1)).resolve().as_posix() + '"',
                      manifest)
    (work / 'Cargo.toml').write_text(manifest, encoding='utf-8')
    if (ROOT / 'Cargo.lock').exists():
        shutil.copy(ROOT / 'Cargo.lock', work / 'Cargo.lock')
    target = str(OUT)
    subprocess.run(['cargo', 'test', '--locked', '--release', '--manifest-path', str(work / 'Cargo.toml'),
                    '--target-dir', target, '--lib', 'startup_row180_next'], check=True,
                   env={**os.environ, 'CARGO_BUILD_JOBS': '2', 'CMAKE_BUILD_PARALLEL_LEVEL': '1'})


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    p.add_argument('--cargo', action='store_true')
    args = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    proof()
    rust_table()
    fixture()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
