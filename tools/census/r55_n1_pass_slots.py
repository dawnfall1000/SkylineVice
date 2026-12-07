"""r55-n1 GPU-free census: native pass slot tables from the mounted FXDB.

Reads bytes only; never executes title code. Run with `py -3.12 -B` (needs capstone).

Two halves:

1. ELF byte checks of the stock linker contract the Rust owner
   (`prim/startup_native_pass_slots.rs`) reproduces:
     * 0851FB6F..0851FC6E: graphics pass tables = effect `+CE8[row[18+s]]` (0xFF = none),
       passed to `InternShaderStageCombination` (08514DC0) as the 4-qword stack array;
     * 0851F840..0851F87D: every `+CE8` record whose byte `+0E` is 0 is cooked once by
       08514 6B0 (`CookRetailFxdbSideRecordSlots`), which sets `+0E = 1` (08514AF4);
     * 085146B0: classes 0/0/1/1/3 for A/B/C/D/F (0299ADE0 esi), slot = bextr(id, 2, 11),
       dword = u16 at raw +6 & 0x3FF, kind byte +4 > 0x0E traps (int 0x41);
     * 08515283..0851536A and 08515EE3: the user-dword layout bytes +0x50..+0x5B;
     * 0851FA08..0851FB64 / 0851FCAD: the same layout for compute at stage +0xF0..+0xFB;
     * 0008E42A: the emitter pops `u16 [table+8]` qwords per table block.
2. Mounted FXDB census (default $SKYLINEVICE_DUMP/shaders.rpf at 0x40000, full member): for every
   effect pass, decode its side records exactly as the owner does (raw +0E must be 0, entries
   in A,B,C,D,F order, kind <= 0x0E, every field inside the block), compute the user-dword
   layout from the linked stages' metadata[8..16] and check it fits the 16-dword mirror.

Exit status 1 on any failure. Writes target/census/r55-n1-pass-slots.tsv with --out.
"""

import argparse
import struct
import sys
from collections import Counter
from pathlib import Path

import sys as _dump_sys
_dump_sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from dump_path import shader_argument

import capstone

ELF = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
MEMBER = (0x40000, 0x0E90_0DBF)
SHARED = 0x8000_0000
NONE = 0xFF

FAILS = []


def fail(msg):
    FAILS.append(msg)
    print('FAIL', msg)


# ----------------------------------------------------------------------------- ELF checks

class Elf:
    def __init__(self, path):
        self.data = path.read_bytes()
        phoff, = struct.unpack_from('<Q', self.data, 0x20)
        phentsize, phnum = struct.unpack_from('<HH', self.data, 0x36)
        self.segs = []
        for i in range(phnum):
            typ, _, fo, va, _, fs, _, _ = struct.unpack_from('<IIQQQQQQ', self.data, phoff + i * phentsize)
            if typ == 1:
                self.segs.append((va, fo, fs))

    def read(self, va, n):
        for sva, fo, fs in self.segs:
            if sva <= va and va + n <= sva + fs:
                return self.data[fo + va - sva: fo + va - sva + n]
        raise ValueError(f'{va:#x} unmapped')


def text(elf, va, count):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    return [(i.address, i.mnemonic, i.op_str) for i in md.disasm(elf.read(va, count * 15), va)][:count]


def expect(elf, va, mnemonic, op):
    got = text(elf, va, 1)
    if not got or got[0][0] != va or got[0][1] != mnemonic or got[0][2] != op:
        fail(f'{va:08X}: expected `{mnemonic} {op}`, got {got[:1]}')


def elf_checks(elf):
    # Graphics pass tables come from +CE8 by row bytes 18..21 (r14 = row + 21).
    for va, op in [(0x0851F985, 'edx, byte ptr [rax + r14 - 3]'), (0x0851FB9A, 'edx, byte ptr [rax + r14 - 2]'),
                   (0x0851FBB8, 'edx, byte ptr [rax + r14 - 1]'), (0x0851FBD6, 'edx, byte ptr [rax + r14]')]:
        expect(elf, va, 'movzx', op)
    expect(elf, 0x0851F998, 'mov', 'rcx, qword ptr [rsi + 0xce8]')
    expect(elf, 0x0851FBEC, 'lea', 'r10, [rbx + 0xa0]')
    expect(elf, 0x0851FC6E, 'push', 'r10')
    expect(elf, 0x0851FC70, 'call', '0x8514dc0')
    # Cooking: only uncooked records, then the flag.
    expect(elf, 0x0851F850, 'cmp', 'byte ptr [rdi + 0xe], 0')
    expect(elf, 0x0851F856, 'call', '0x85146b0')
    expect(elf, 0x08514AF4, 'mov', 'byte ptr [rbx + 0xe], 1')
    # Classes per table (esi of the 0299ADE0 call) and the field extraction.
    for va, cls in [(0x085146D8, 'xor'), (0x085147AF, 'xor')]:
        expect(elf, va, 'xor', 'esi, esi')
    expect(elf, 0x08514882, 'mov', 'esi, 1')
    expect(elf, 0x08514958, 'mov', 'esi, 1')
    expect(elf, 0x08514A2F, 'mov', 'esi, 3')
    for va in (0x085146DA, 0x085147B1, 0x08514887, 0x0851495D, 0x08514A34):
        expect(elf, va, 'call', '0x299ade0')
    expect(elf, 0x085146EA, 'mov', 'ecx, 0xb02')  # bextr start 2 len 11
    expect(elf, 0x0851470F, 'cmp', 'rdx, 0xe')
    expect(elf, 0x08514748, 'int', '0x41')
    expect(elf, 0x08514768, 'and', 'r12d, 0x3ff')
    for va, field in [(0x0851479F, 0xb), (0x08514872, 0xc), (0x08514948, 0xd), (0x08514A1E, 0xf)]:
        expect(elf, va, 'cmp', f'byte ptr [rbx + {field:#x}], 0')
    expect(elf, 0x085146BE, 'cmp', 'byte ptr [rdi + 0xa], 0')
    # Graphics user-dword layout.
    expect(elf, 0x08515298, 'mov', 'byte ptr [rbx + 0x54], dl')
    expect(elf, 0x0851529B, 'mov', 'byte ptr [rbx + 0x55], 0xff')
    for va, off in [(0x085152B8, 0x30), (0x085152D7, 0x38), (0x085152F8, 0x40), (0x08515317, 0x48)]:
        expect(elf, va, 'mov', f'qword ptr [rbx + {off:#x}], ' + {0x30: 'rdx', 0x38: 'rcx', 0x40: 'rcx', 0x48: 'rax'}[off])
    for va, off, reg in [(0x085152CA, 0x50, 'cl'), (0x085152EA, 0x51, 'cl'), (0x08515307, 0x52, 'cl'),
                         (0x08515327, 0x53, 'al'), (0x08515341, 0x58, 'dl'), (0x08515346, 0x59, 'sil'),
                         (0x08515350, 0x5a, 'dl'), (0x08515360, 0x5b, 'cl'), (0x08515367, 0x56, 'cl'),
                         (0x0851536A, 0x57, 'dl')]:
        expect(elf, va, 'mov', f'byte ptr [rbx + {off:#x}], {reg}')
    expect(elf, 0x08515EE3, 'add', 'sil, byte ptr [rsp + 0x10]')
    # Stage flag word (stage +0x38 = metadata[8..16], 08505D3C copies metadata to stage+0x30).
    for va, shift in [(0x08514E5B, 0x3e), (0x08514E63, 0x3a), (0x08514E67, 0x35), (0x08514E6B, 0x2f)]:
        expect(elf, va, 'shr', ('rsi' if shift == 0x3e else {0x3a: 'rdi', 0x35: 'r10', 0x2f: 'r11'}[shift]) + f', {shift:#x}')
    expect(elf, 0x08514E4B, 'mov', 'rsi, qword ptr [r14 + 0x38]')
    expect(elf, 0x08505D01, 'mov', 'rdi, r14')
    expect(elf, 0x08505CCB, 'lea', 'r14, [rbx + 0x30]')
    expect(elf, 0x08505D08, 'mov', 'edx, 0x90')
    # Compute: side indices at stage +0x88..+0x8B, layout at +0xF0..+0xFB.
    for va, off in [(0x0851F96F, 0x88), (0x0851F9AB, 0x89), (0x0851F9C4, 0x8a), (0x0851F9E6, 0x8b)]:
        expect(elf, va, 'movzx', f'edx, byte ptr [rax + {off:#x}]')
    expect(elf, 0x0851FAB3, 'mov', 'byte ptr [rax + 0xf4], r10b')
    expect(elf, 0x0851FB5E, 'mov', 'byte ptr [rax + 0xf6], dl')
    # Emitter block size.
    expect(elf, 0x0008E42A, 'movzx', 'ecx, word ptr [r14 + 8]')
    expect(elf, 0x0008E4DC, 'and', 'esi, 0x7ff')


# ----------------------------------------------------------------------------- FXDB

class Cur:
    def __init__(self, data, at):
        self.data, self.at = data, at

    def take(self, n):
        s = self.at
        self.at += n
        if self.at > len(self.data):
            raise ValueError('truncated')
        return s

    def u32(self):
        return struct.unpack_from('<I', self.data, self.take(4))[0]

    def sized(self):
        n = self.u32()
        s = self.take(n)
        return (s, s + n)

    def name(self):
        n = self.data[self.take(1)]
        s = self.take(n)
        return self.data[s:s + n - 1].decode('ascii')


def parse(data):
    r = Cur(data, 0)
    assert data[r.take(4):4] == b'SGD5'
    r.take(8)
    shared = {}
    for _ in range(r.u32()):
        s, e = r.sized()
        shared.setdefault(struct.unpack_from('<I', data, s + 0x10)[0], (s, e))
    r.sized()
    stages = []
    for _ in range(6):
        fam = []
        for _ in range(r.u32()):
            r.name()
            r.take(1)
            r.sized()
            r.take(8)
            meta = r.take(0x90)
            r.sized()
            fam.append(meta)
        stages.append(fam)
    effects = []
    for _ in range(r.u32()):
        name = r.name()
        r.u32()
        fam_idx = [[r.u32() for _ in range(r.u32())] for _ in range(6)]
        r.take(0x50)
        for stride in (0x10, 0x18, 0x44, 0x24):
            r.take(r.u32() * stride)
        nt = r.u32()
        r.take(nt * 4)
        np_ = r.u32()
        passes = r.take(np_ * 24)
        r.take(r.u32() * 4)
        sl = r.u32()
        if sl != SHARED:
            r.take(sl)
        r.sized()
        r.sized()
        side = []
        for _ in range(r.u32() & 0xFFFFFF):
            n = r.u32()
            if n == SHARED:
                side.append(shared[r.u32()])
            else:
                s = r.take(n)
                side.append((s, s + n))
        r.sized()
        effects.append((name, fam_idx, passes, np_, side))
    return stages, effects


SIZES = {'A': 2, 'B': 4, 'C': 2, 'D': 4, 'F': 1}  # qwords per field (V# 16 B, T# 32 B, address 8 B)


def cook(data, rec):
    s, e = rec
    if e - s < 0x18:
        raise ValueError('record shorter than its header')
    if data[s + 0xE] != 0:
        raise ValueError(f'raw +0E = {data[s + 0xE]} (already cooked)')
    block = struct.unpack_from('<H', data, s + 8)[0]
    counts = {'A': data[s + 0xA], 'B': data[s + 0xB], 'C': data[s + 0xC], 'D': data[s + 0xD], 'F': data[s + 0xF]}
    total = sum(counts.values())
    if 0x18 + 8 * total > e - s:
        raise ValueError(f'{total} entries overrun a {e - s}-byte record')
    at = s + 0x18
    out = []
    for t in 'ABCDF':
        for _ in range(counts[t]):
            h, kind, flags, dword = struct.unpack_from('<IBBH', data, at)
            at += 8
            if kind > 0xE:
                raise ValueError(f'kind {kind:#x} traps (int 0x41 at 08514748)')
            d = dword & 0x3FF
            if d + SIZES[t] > block:
                raise ValueError(f'{t} field {d} (+{SIZES[t]} qwords) outside the {block}-qword block')
            out.append((t, h, kind, flags, d))
    return block, out


def layout(flags_words, present):
    """08514DC0 / 0851FA08: user-dword layout bytes +0 .. +11 (pass +0x50 .. +0x5B)."""
    bank = n58 = n53 = n47 = 0
    for w in flags_words:
        bank |= w >> 62
        n58 |= (w >> 58) & 0xF
        n53 |= (w >> 53) & 7
        n47 |= (w >> 47) & 7
    b = [NONE] * 12
    counter = 2 if bank else 0
    b[4] = 0 if bank else NONE
    b[5] = NONE
    for s in range(4):
        if present[s]:
            b[s] = counter
            counter += 2
    b[8] = counter if n53 else NONE
    b[9] = n53
    after = counter + 2 * n53
    if n47:
        b[10] = after
        after += 2 * n47
    b[11] = n47
    b[6] = after if n58 else NONE
    b[7] = n58
    return b, after + (n58 if n58 else 0)


def census(path, out):
    with path.open('rb') as f:
        f.seek(MEMBER[0])
        data = f.read(MEMBER[1])
    stages, effects = parse(data)
    rows = []
    stats = Counter()
    for name, fam_idx, passes, count, side in effects:
        for p in range(count):
            row = data[passes + 24 * p: passes + 24 * p + 24]
            if row[5]:
                meta = stages[5][fam_idx[5][row[5] - 1]]
                sel = data[meta + 0x58: meta + 0x5C]
                flag_metas = [meta]
                kind = 'compute'
            else:
                if row[0] == 0 or any(row[2:5]):
                    stats['unlinked'] += 1
                    continue
                sel = row[18:22]
                flag_metas = [stages[0][fam_idx[0][row[0] - 1]]]
                if row[1]:
                    flag_metas.append(stages[1][fam_idx[1][row[1] - 1]])
                kind = 'graphics'
            present = [x != NONE for x in sel]
            words = [struct.unpack_from('<Q', data, m + 8)[0] for m in flag_metas]
            lay, used = layout(words, present)
            note = []
            entries = 0
            for s, x in enumerate(sel):
                if x == NONE:
                    continue
                if x >= len(side):
                    fail(f'{name} pass {p}: side index {x} >= {len(side)}')
                    continue
                try:
                    block, ent = cook(data, side[x])
                    entries += len(ent)
                    stats['tables'] += 1
                except ValueError as err:
                    fail(f'{name} pass {p} table {s}: {err}')
            if used > 16:
                fail(f'{name} pass {p}: user dwords {used} exceed the 16-dword mirror')
            stats[kind] += 1
            stats['entries'] += entries
            rows.append((name, p, kind, ' '.join(f'{x:02x}' for x in sel), ' '.join(f'{x:02x}' for x in lay), used, entries))
    print(f'effects {len(effects)}; graphics passes {stats["graphics"]}, compute {stats["compute"]}, '
          f'unlinked {stats["unlinked"]}; tables {stats["tables"]}; entries {stats["entries"]}')
    if out:
        with out.open('w', newline='\n') as f:
            f.write('effect\tpass\tkind\tside_indices\tuser_layout_50_5B\tuser_dwords\tentries\n')
            for r in rows:
                f.write('\t'.join(map(str, r)) + '\n')
        print('wrote', out)
    return effects, data, stages


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--elf', type=Path, default=ELF)
    ap.add_argument('--rpf', type=Path)
    ap.add_argument('--out', type=Path)
    ap.add_argument('--effect', action='append', default=[])
    args = ap.parse_args()
    args.rpf = shader_argument(ap, args.rpf)
    elf_checks(Elf(args.elf))
    effects, data, stages = census(args.rpf, args.out)
    for want in args.effect:
        for name, fam_idx, passes, count, side in effects:
            if name.lower() != want.lower():
                continue
            print(f'== {name}: {count} passes, {len(side)} side records')
            for i, rec in enumerate(side):
                try:
                    block, ent = cook(data, rec)
                    print(f'  side {i}: block {block} qwords: ' + ', '.join(f'{t}{d}:{h:08x}/k{k:x}f{fl:02x}' for t, h, k, fl, d in ent))
                except ValueError as err:
                    print(f'  side {i}: {err}')
    print(f'{len(FAILS)} failures')
    return 1 if FAILS else 0


if __name__ == '__main__':
    sys.exit(main())
