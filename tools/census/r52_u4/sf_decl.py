"""r52-u4: static derivation of the Scaleform menu vertex declarations (GPU-free).

Re-derives, from the original ELF only, what `ctx+121D0` holds on the Scaleform
draw path (01A1FFA0) and the exact engine declaration words for each shader
type the menu draws. Prints a table and exits 1 on any byte mismatch.

Chain (ELF VAs, PE RVA = VA + 0x10000):
  01A2010A  r10 = [batch+30h]          Scaleform VertexFormat of the batch
  01A20438  01A238B0(hal+1248h, type, r10)
  01A23947  1A27FA0(type) -> index; 09EAAFD0[index] = (vs#, fs#)
  01A23989  [hal+2568h] = 09EDAFC0[vs#]  (VS desc), [hal+2570h] = 09ED9C60[fs#]
  01A2396D  [hal+2578h] = VertexFormat
  01A23A2F  VertexFormat+10h (pSysFormat) == 0 -> 01A24083: new 30h object,
  01A240A4  0252B410(obj, VS desc): packs every VS attribute into one word,
  0252B519  0252B590(words, n, 0, 0) -> interned declaration record, stored
            at obj+10h (0252B51E)
  01A20E4C..01A20E72  ctx+121D0 = [[[hal+2578h]+10h]+10h] = that record
  00129BB0 / 0012A198  state flush reads the record's +120h fetch cache
Word packing (0252B479..0252B4E7), per VS attribute at desc+28h+i*20h:
  usage = byte +0Ch & 7, index = +10h & 0Fh, fmt = +14h & 3Fh, off = +18h & 7Fh
  word = usage | index<<3 | fmt<<7 | off<<13 | (index<4 or usage==7 ?
         (usage*4+index)<<26 : 0x70000000)
Stride: 01A211D8..01A21205 store [[batch+30h]] (VertexFormat.Size) in
ctx+123C8 low dword; MapVertexFormat (005157A0) lays out the same attributes
in VS-desc order (factor = 4 bytes: 2211h@+0, batch index@+2, 1211h@+3).
"""
import struct
import sys

sys.path.insert(0, __file__.rsplit('r52_u4', 1)[0])
from r52_u4.elf import d, dis, fmt, q, read, cstr  # noqa: E402

TYPE_INDEX = 0x01A27FA0
PAIRS = 0x09EAAFD0
VS_DESCS = 0x09EDAFC0
FS_DESCS = 0x09ED9C60
# shader type -> index returned by 1A27FA0 (jump tables 09D5A138/09D5AE08/
# 09D5CC80, resolved by `index_of`)
MENU_TYPES = {
    0x0001: 'SF_TexTG (ordinary textured, VS desc type 1)',
    0x0002: 'SF_TexTG family (VS9 position only)',
    0x1005: 'SF_VertexEAlpha (selector 0x1005)',
    0x100E: 'SF_BatchVertexCxformEAlpha (selector 0x100e)',
    0x40006: 'SF_TexTGCxformEAlphaDither (selector 0x40006)',
    0x800000: 'SF_Solid (text effect, provider selector 0x800000)',
}
EXPECTED = {  # (semantic, engine fmt, offset) per declaration word, in order
    0x1005: [(24, 0x1C, 0), (25, 0x1C, 4), (0, 0x10, 8)],
    0x100E: [(24, 0x1C, 0), (25, 0x1C, 4), (0, 0x10, 8)],
    0x40006: [(24, 0x1C, 0), (0, 0x10, 4)],
    0x0002: [(0, 0x10, 0)],
    0x800000: [(0, 0x10, 0)],
}
EXPECTED_STRIDE = {0x1005: 16, 0x100E: 16, 0x40006: 12, 0x0002: 8, 0x800000: 8}


def index_of(typ):
    """Follow 1A27FA0's compare/jump-table tree for one constant type."""
    regs = {'a': typ, 'c': 0, 'd': 0, 'di': typ}
    last = (0, 0)

    def reg(name):
        return {'eax': 'a', 'rax': 'a', 'ecx': 'c', 'rcx': 'c', 'edx': 'd', 'rdx': 'd',
                'edi': 'di', 'rdi': 'di'}[name]

    def value(text):
        return regs[reg(text)] if not text[0].isdigit() and text[0] != '-' else int(text, 0) & 0xFFFFFFFF

    pc = TYPE_INDEX
    for _ in range(64):
        ins = dis(pc, 16)[0]
        mn, ops = ins.mnemonic, [o.strip() for o in ins.op_str.split(',')]
        nxt = pc + ins.size
        if mn == 'mov' and 'ptr' not in ins.op_str:
            regs[reg(ops[0])] = value(ops[1])
        elif mn == 'xor' and ops[0] == ops[1]:
            regs[reg(ops[0])] = 0
        elif mn == 'cmp':
            last = (value(ops[0]), value(ops[1]))
        elif mn == 'add' and ops[1][0].isdigit():
            regs[reg(ops[0])] = (value(ops[0]) + int(ops[1], 0)) & 0xFFFFFFFF
            last = (regs[reg(ops[0])], 0)
        elif mn == 'lea' and 'rip' in ins.op_str:
            regs[reg(ops[0])] = ins.address + ins.size + ins.operands[1].mem.disp
        elif mn == 'lea':
            base = ins.reg_name(ins.operands[1].mem.base)
            regs[reg(ops[0])] = (regs[reg(base)] + ins.operands[1].mem.disp) & 0xFFFFFFFF
        elif mn == 'movsxd':
            mem = ins.operands[1].mem
            table = regs[reg(ins.reg_name(mem.base))]
            idx = regs[reg(ins.reg_name(mem.index))]
            regs[reg(ops[0])] = struct.unpack('<i', read(table + 4 * idx, 4))[0]
        elif mn == 'add':
            regs[reg(ops[0])] = (regs[reg(ops[0])] + regs[reg(ops[1])]) & 0xFFFFFFFFFFFFFFFF
        elif mn == 'jmp' and ops[0] in ('rcx', 'rax'):
            nxt = regs[reg(ops[0])]
        elif mn == 'jmp':
            nxt = int(ops[0], 16)
        elif mn == 'ret':
            return regs['a']
        elif mn.startswith('j'):
            a, b = last
            sa = a - (1 << 32) if a & 0x80000000 else a
            sb = b - (1 << 32) if b & 0x80000000 else b
            taken = {'jle': sa <= sb, 'jg': sa > sb, 'ja': a > b, 'jae': a >= b, 'jb': a < b,
                     'jbe': a <= b, 'je': a == b, 'jne': a != b, 'jl': sa < sb, 'jge': sa >= sb}[mn]
            if taken:
                nxt = int(ops[0], 16)
        else:
            raise ValueError('unmodelled %s at %08X' % (fmt(ins), pc))
        pc = nxt
    raise ValueError('no return')


def vs_attributes(desc):
    count = read(desc + 0x20, 1)[0]
    out = []
    for i in range(count):
        a = desc + 0x28 + i * 0x20
        out.append(dict(name=cstr(q(a)), attr=d(a + 8), usage=read(a + 12, 1)[0] & 7,
                        index=d(a + 16) & 15, fmt=d(a + 20) & 63, off=d(a + 24) & 127))
    return out


def pack(a):
    sem = ((a['usage'] << 28) + (a['index'] << 26)) if (a['index'] < 4 or a['usage'] == 7) else 0x70000000
    return (a['usage'] | a['index'] << 3 | a['fmt'] << 7 | a['off'] << 13 | sem) & 0xFFFFFFFF


SIZE = {0x10: 8, 0x1C: 4, 0x06: 12, 0x02: 16}


def main():
    bad = 0
    # byte anchors of the chain (original ELF)
    anchors = {
        0x01A20E4C: '488b8178250000', 0x01A20E72: '498986d0210100',
        0x01A2396D: '4d89b730130000', 0x01A23A2F: '49837c241000',
        0x01A240A4: 'e86773b000', 0x0252B519: 'e872000000', 0x0252B51E: '498907',
    }
    for va, hexs in anchors.items():
        got = read(va, len(hexs) // 2).hex()
        ok = got == hexs
        bad += not ok
        print('anchor %08X %s %s' % (va, 'ok' if ok else 'MISMATCH got ' + got, fmt(dis(va, 16)[0])))
    for typ, label in MENU_TYPES.items():
        idx = index_of(typ)
        vs, fs = struct.unpack('<II', read(PAIRS + idx * 8, 8))
        desc = q(VS_DESCS + vs * 8)
        attrs = vs_attributes(desc)
        words = [pack(a) for a in attrs]
        triples = [((w >> 26), (w >> 7) & 63, (w >> 13) & 127) for w in words]
        stride = sum(SIZE[a['fmt']] for a in attrs)
        print('type %06X idx %03X VS#%d desc %08X FS#%d %s' % (typ, idx, vs, desc, fs, label))
        for a, w in zip(attrs, words):
            print('    %-8s attr %05X usage %d index %d fmt %02X off %2d -> word %08X' % (
                a['name'], a['attr'], a['usage'], a['index'], a['fmt'], a['off'], w))
        print('    declaration (semantic, fmt, offset) %s, packed stride %d' % (triples, stride))
        if typ in EXPECTED:
            ok = triples == EXPECTED[typ] and stride == EXPECTED_STRIDE[typ]
            bad += not ok
            print('    expected %s stride %d: %s' % (EXPECTED[typ], EXPECTED_STRIDE[typ], 'ok' if ok else 'MISMATCH'))
    print('FAIL' if bad else 'OK', bad)
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
