"""r31 x3: descriptor-origin census of the r30-w4 menu-path inventory (Python port of the dataflow in
`crates/sv-shader/src/reflect.rs`).

For every reachable memory instruction that needs a resource (MUBUF/MTBUF V#, MIMG T#/S#, SMEM base, FLAT saddr)
it recovers the SGPR provenance by a forward reaching-definitions pass (user dword / constant / scalar-load dword)
and classifies the origin. This answers, from the local FXDB, the questions the Rust reflection relies on:
where does the SRT pointer live, are descriptors direct in user registers or loaded from the SRT, at which SRT byte
offsets, are samplers static constants, how deep are pointer chains.

    py -3.12 -B tools/census/r31_x3_origin.py $SKYLINEVICE_DUMP/shaders.rpf D:/SkylineVice/target/census/r31-x3-origins.tsv

Emits no shader bytes and no raw descriptor words.
"""

import importlib.util
import mmap
import re
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location('r31_x3_mem', HERE / 'r31_x3_mem.py')
mem = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(mem)

# SALU mnemonics for destination widths: the SR table from the repo plus a small gfx10 fallback.
OPTAB = Path(__file__).resolve().parents[2] / 'crates' / 'sv-rt' / 'src' / 'startup_rt_sr_lower' / 'optab.inc'
NAMES = {}
for m in re.finditer(r'\(Enc::(\w+),\s*(\d+),\s*"(\w+)"\)', OPTAB.read_text()):
    NAMES[(m.group(1), int(m.group(2)))] = m.group(3)
WIDE_DST = {('SOP1', 4), ('SOP1', 6), ('SOP1', 8), ('SOP1', 10), ('SOP1', 12), ('SOP1', 28), ('SOP1', 30),
            ('SOP1', 31), ('SOP1', 33), ('SOP1', 0x23), ('SOP1', 0x24), ('SOP1', 0x25), ('SOP1', 0x26),
            ('SOP1', 0x27), ('SOP1', 0x28), ('SOP1', 0x29), ('SOP1', 0x2a), ('SOP1', 0x2c)}


def sop_dst(enc, op, w0):
    d = (w0 >> 16) & 0x7f
    name = NAMES.get((enc, op))
    if name:
        wide = name.endswith(('_b64', '_u64', '_i64')) and not name.startswith(('s_bcnt', 's_ff', 's_flbit', 's_cmp', 's_bitcmp'))
        if name.startswith('s_bfm') or name.startswith('s_lshl') or name.startswith('s_lshr') or name.startswith('s_ashr'):
            wide = name.endswith('_b64') or name.endswith('_i64')
        if name in ('s_bcnt1_i32_b64', 's_ff1_i32_b64', 's_flbit_i32_b64', 's_flbit_i32_i64', 's_bcnt0_i32_b64', 's_ff0_i32_b64'):
            wide = False
        return d, (2 if wide else 1), name
    return d, 2, None  # unknown: clobber the pair (safe direction: loses a fact, never invents one)


class Sym:
    U = 'U'   # ('U', k)
    C = 'C'   # ('C', value)
    L = 'L'   # ('L', site, dword)
    O = 'O'



M32 = 0xffffffff
M64 = 0xffffffffffffffff

SOP2_NAMES = {0: 's_add_u32', 1: 's_sub_u32', 2: 's_add_i32', 3: 's_sub_i32', 6: 's_min_i32', 7: 's_min_u32', 8: 's_max_i32',
              9: 's_max_u32', 14: 's_and_b32', 15: 's_and_b64', 16: 's_or_b32', 17: 's_or_b64', 18: 's_xor_b32', 19: 's_xor_b64',
              20: 's_andn2_b32', 21: 's_andn2_b64', 22: 's_orn2_b32', 23: 's_orn2_b64', 24: 's_nand_b32', 25: 's_nand_b64',
              26: 's_nor_b32', 27: 's_nor_b64', 28: 's_xnor_b32', 29: 's_xnor_b64', 30: 's_lshl_b32', 31: 's_lshl_b64',
              32: 's_lshr_b32', 33: 's_lshr_b64', 34: 's_ashr_i32', 36: 's_bfm_b32', 37: 's_bfm_b64', 38: 's_mul_i32',
              39: 's_bfe_u32', 46: 's_lshl1_add_u32', 47: 's_lshl2_add_u32', 48: 's_lshl3_add_u32', 49: 's_lshl4_add_u32',
              50: 's_pack_ll_b32_b16', 51: 's_pack_lh_b32_b16', 52: 's_pack_hl_b32_b16', 53: 's_pack_hh_b32_b16',
              54: 's_mul_hi_u32'}
SOP1_NAMES = {3: 's_mov_b32', 4: 's_mov_b64', 7: 's_not_b32', 8: 's_not_b64'}
FOLD_MISS = Counter()


def operand(st, raw, lit, wide):
    """value (int, 32 or 64 bit) or None"""
    if raw < 106:
        a = st[raw]
        if not a or a[0] != 'C':
            return None
        if wide:
            b = st[raw + 1] if raw + 1 < 128 else None
            if not b or b[0] != 'C':
                return None
            return a[1] | (b[1] << 32)
        return a[1]
    if 128 <= raw <= 192:
        return raw - 128
    if 193 <= raw <= 208:
        return (-(raw - 192)) & (M64 if wide else M32)
    if raw == 255 and lit is not None:
        v = lit
        return (v | (M32 << 32 if v >> 31 else 0)) if wide else v
    return None


def fold(st, enc, op, w):
    """Constant-fold a scalar ALU instruction into st; return True when folded."""
    w0 = w[0]
    d = (w0 >> 16) & 0x7f
    lit = w[1] if len(w) > 1 else None
    if enc == 'SOPK' and op == 0:  # s_movk_i32
        imm = w0 & 0xffff
        st[d] = ('C', (imm | 0xffff0000) if imm & 0x8000 else imm)
        return True
    if enc == 'SOP1':
        name = SOP1_NAMES.get(op)
        if not name:
            return False
        wide = name.endswith('_b64')
        a = operand(st, w0 & 0xff, lit, wide)
        if a is None:
            return False
        r = {'s_mov_b32': a, 's_mov_b64': a, 's_not_b32': ~a & M32, 's_not_b64': ~a & M64}[name]
    elif enc == 'SOP2':
        name = SOP2_NAMES.get(op)
        if not name:
            FOLD_MISS[('SOP2', op)] += 1
            return False
        wide = name.endswith('_b64')
        shift_wide = name in ('s_lshl_b64', 's_lshr_b64')
        a = operand(st, w0 & 0xff, lit, wide or shift_wide)
        b = operand(st, (w0 >> 8) & 0xff, lit, wide and not shift_wide)
        if a is None or b is None:
            return False
        bits = 64 if (wide or shift_wide) else 32
        m = M64 if bits == 64 else M32
        n = name
        if n in ('s_add_u32', 's_add_i32'): r = (a + b) & M32
        elif n in ('s_sub_u32', 's_sub_i32'): r = (a - b) & M32
        elif n == 's_min_u32': r = min(a, b)
        elif n == 's_max_u32': r = max(a, b)
        elif n.startswith('s_and_'): r = a & b
        elif n.startswith('s_or_'): r = a | b
        elif n.startswith('s_xor_'): r = a ^ b
        elif n.startswith('s_andn2_'): r = a & ~b & m
        elif n.startswith('s_orn2_'): r = (a | ~b) & m
        elif n.startswith('s_nand_'): r = ~(a & b) & m
        elif n.startswith('s_nor_'): r = ~(a | b) & m
        elif n.startswith('s_xnor_'): r = ~(a ^ b) & m
        elif n in ('s_lshl_b32', 's_lshl_b64'): r = (a << (b & (63 if bits == 64 else 31))) & m
        elif n in ('s_lshr_b32', 's_lshr_b64'): r = (a >> (b & (63 if bits == 64 else 31))) & m
        elif n == 's_bfm_b32': r = (((1 << (a & 31)) - 1) << (b & 31)) & M32
        elif n == 's_bfm_b64': r = (((1 << (a & 63)) - 1) << (b & 63)) & M64
        elif n == 's_mul_i32': r = (a * b) & M32
        elif n == 's_bfe_u32':
            off, width = b & 31, (b >> 16) & 0x7f
            r = (a >> off) & ((1 << width) - 1)
        elif n in ('s_lshl1_add_u32', 's_lshl2_add_u32', 's_lshl3_add_u32', 's_lshl4_add_u32'):
            r = ((a << int(n[7])) + b) & M32
        elif n == 's_pack_ll_b32_b16': r = (a & 0xffff) | ((b & 0xffff) << 16)
        elif n == 's_pack_lh_b32_b16': r = (a & 0xffff) | (b & 0xffff0000)
        elif n == 's_pack_hl_b32_b16': r = (a >> 16) | ((b & 0xffff) << 16)
        elif n == 's_pack_hh_b32_b16': r = (a >> 16) | (b & 0xffff0000)
        elif n == 's_mul_hi_u32': r = (a * b) >> 32
        else:
            FOLD_MISS[('SOP2', name)] += 1
            return False
        wide = bits == 64
    else:
        return False
    st[d] = ('C', r & M32)
    if wide and d + 1 < 128:
        st[d + 1] = ('C', (r >> 32) & M32)
    return True


def join(a, b):
    ch = False
    for k in range(128):
        x, y = a[k], b[k]
        if x == y:
            continue
        if x is None:
            a[k] = y
            ch = True
        elif y is None:
            continue
        else:
            if x != ('O',):
                a[k] = ('O',)
                ch = True
    return ch


def blocks_of(words, insts, seen):
    idx = {pc: k for k, (pc, _, _, _) in enumerate(insts)}
    leaders = {0}
    for k, (pc, enc, op, n) in enumerate(insts):
        if enc == 'SOPP' and op in (1, 2, 4, 5, 6, 7, 8, 9):
            if op != 1:
                off = words[pc] & 0xffff
                off = off - 0x10000 if off & 0x8000 else off
                t = idx.get(pc + 1 + off)
                if t is not None:
                    leaders.add(t)
            leaders.add(k + 1)
    starts = sorted(l for l in leaders if l < len(insts) and seen[l])
    blocks = []
    for bi, s in enumerate(starts):
        e = (starts[bi + 1] if bi + 1 < len(starts) else len(insts)) - 1
        blocks.append([s, e, []])
    find = {s: bi for bi, (s, _, _) in enumerate(blocks)}
    for bi, (s, e, succ) in enumerate(blocks):
        pc, enc, op, n = insts[e]
        nxt = e + 1
        if enc == 'SOPP' and op == 1:
            continue
        if enc == 'SOPP' and op in (2, 4, 5, 6, 7, 8, 9):
            off = words[pc] & 0xffff
            off = off - 0x10000 if off & 0x8000 else off
            t = idx.get(pc + 1 + off)
            if t in find:
                succ.append(find[t])
            if op != 2 and nxt in find:
                succ.append(find[nxt])
        elif nxt in find:
            succ.append(find[nxt])
    return blocks


def step(st, k, inst, words):
    pc, enc, op, n = inst
    w = words[pc:pc + n]
    w0 = w[0]
    if enc == 'SOP1' and op in (3, 4):
        d = (w0 >> 16) & 0x7f
        cnt = 2 if op == 4 else 1
        src = w0 & 0xff
        for j in range(cnt):
            if d + j >= 106:
                continue
            if src == 255 and n > 1:
                st[d + j] = ('C', w[1] if j == 0 else (0xffffffff if w[1] >> 31 else 0))
            elif 128 <= src <= 192:
                st[d + j] = ('C', (src - 128) if j == 0 else 0)
            elif 193 <= src <= 208:
                st[d + j] = ('C', ((-(src - 192)) & 0xffffffff) if j == 0 else 0xffffffff)
            elif src < 106:
                st[d + j] = st[src + j]
            else:
                st[d + j] = ('O',)
        return
    if enc in ('SOP1', 'SOP2', 'SOPK') and fold(st, enc, op, w):
        return
    if enc in ('SOP1', 'SOP2', 'SOPK'):
        d, cnt, _ = sop_dst(enc, op, w0)
        for j in range(cnt):
            if d + j < 128:
                st[d + j] = ('O',)
        return
    if enc == 'SMEM':
        name = mem.SMEM.get(op, '')
        if name.startswith(('s_load', 's_buffer_load')):
            cnt = {'dword': 1, 'dwordx2': 2, 'dwordx4': 4, 'dwordx8': 8, 'dwordx16': 16}[name.split('_', 2)[2] if name.startswith('s_load') else name.split('_', 3)[3]]
            sd = (w0 >> 6) & 0x7f
            for j in range(cnt):
                if sd + j < 128:
                    st[sd + j] = ('L', k, j)
        return
    if enc == 'VOPC':
        for r in ((126, 127) if op >= 0x80 else (106, 107)):
            st[r] = ('O',)
        return
    if enc == 'VOP1' and op == 2:  # v_readfirstlane_b32
        st[(w0 >> 17) & 0xff & 0x7f] = ('O',)
        return
    if enc == 'VOP3':
        o = op
        if o < 0x100:  # VOP3-encoded compare: sdst pair
            d = w0 & 0xff
            for j in (0, 1):
                if d + j < 128:
                    st[d + j] = ('O',)
        elif o == 0x360:  # v_readlane_b32
            st[w0 & 0x7f] = ('O',)
        elif o in (0x30f, 0x30e, 0x319, 0x31a):  # v_add_co_u32 / v_addc / sub variants (carry out pair)
            d = (w0 >> 8) & 0x7f
            for j in (0, 1):
                st[d + j] = ('O',)
        return


def value_reads(enc, op, w, out):
    w0 = w[0]
    if enc == 'SOP1':
        out.append(w0 & 0xff)
        out.append((w0 & 0xff) + 1)
    elif enc in ('SOP2', 'SOPC'):
        out += [w0 & 0xff, (w0 >> 8) & 0xff, (w0 & 0xff) + 1, ((w0 >> 8) & 0xff) + 1]
    elif enc == 'SOPK':
        out.append((w0 >> 16) & 0x7f)
    elif enc in ('VOP1', 'VOP2', 'VOPC'):
        s0 = w0 & 0x1ff
        if s0 < 128:
            out += [s0, s0 + 1]
    elif enc in ('VOP3', 'VOP3P'):
        w1 = w[1]
        for k in range(3):
            s = (w1 >> (9 * k)) & 0x1ff
            if s < 128:
                out += [s, s + 1]
    elif enc == 'SMEM':
        soff = (w[1] >> 25) & 0x7f
        if soff < 125:
            out.append(soff)
    elif enc in ('MUBUF', 'MTBUF'):
        out.append((w[1] >> 24) & 0xff)


def analyse(code, user_end, srt_dword):
    words, insts, seen, stop, _ = mem.sweep(code)
    if not insts:
        return []
    blocks = blocks_of(words, insts, seen)
    if not blocks:
        return []
    init = [None] * 128
    for k in range(min(user_end, 16)):
        init[k] = ('U', k)
    state_in = {0: init}
    work = [0]
    while work:
        b = work.pop()
        st = list(state_in[b])
        s, e, succ = blocks[b]
        for k in range(s, e + 1):
            step(st, k, insts[k], words)
        for t in succ:
            if t not in state_in:
                state_in[t] = list(st)
                work.append(t)
            elif join(state_in[t], st):
                work.append(t)
    loads = {}
    uses = []
    numeric = set()
    for b, (s, e, succ) in enumerate(blocks):
        if b not in state_in:
            continue
        st = list(state_in[b])
        for k in range(s, e + 1):
            pc, enc, op, n = insts[k]
            w = words[pc:pc + n]
            w0 = w[0]
            if enc == 'SMEM':
                name = mem.SMEM.get(op, '')
                if name.startswith(('s_load', 's_buffer_load')):
                    sbase = (w0 & 0x3f) * 2
                    nb = 4 if name.startswith('s_buffer') else 2
                    soff = (w[1] >> 25) & 0x7f
                    imm = ((w[1] & 0x1fffff) ^ 0x100000) - 0x100000
                    extra, dyn = 0, False
                    if soff != 125:
                        sv = st[soff] if soff < 128 else None
                        if sv and sv[0] == 'C':
                            extra = sv[1]
                        else:
                            dyn = True
                    loads[k] = dict(base=st[sbase:sbase + nb], imm=(imm + extra) & 0xffffffff, dyn=dyn, vsharp=name.startswith('s_buffer'), name=name)
                    uses.append(('smem', k, pc, name, None))
            elif enc in ('MUBUF', 'MTBUF'):
                uses.append(('buf', k, pc, mem.MUBUF.get(op) or mem.MTBUF.get(op) or f'{enc}_{op:#x}', st[((w[1] >> 16) & 0x1f) * 4:((w[1] >> 16) & 0x1f) * 4 + 4]))
            elif enc == 'MIMG':
                nm = mem.mimg_name(op) or f'mimg_{op:#x}'
                sr = ((w[1] >> 16) & 0x1f) * 4
                ss = ((w[1] >> 21) & 0x1f) * 4
                samp = st[ss:ss + 4] if ('sample' in nm or 'gather' in nm or 'get_lod' in nm) else None
                uses.append(('img', k, pc, nm, (st[sr:sr + 8], samp)))
            elif enc == 'FLAT':
                saddr = (w[1] >> 16) & 0x7f
                if saddr not in (125, 127):
                    uses.append(('flat', k, pc, mem.FLAT.get(op, '?'), st[saddr:saddr + 2]))
            rd = []
            value_reads(enc, op, w, rd)
            for r in rd:
                if 0 <= r < 128 and st[r] and st[r][0] == 'L':
                    numeric.add(st[r][1])
            step(st, k, insts[k], words)
    memo = {}

    def region(base, vsharp, depth=0):
        if depth > 16:
            return None
        a = base[0] if base else None
        if a and a[0] == 'U' and not vsharp and len(base) > 1 and base[1] == ('U', a[1] + 1):
            return ('ptr', a[1], ())
        if a and a[0] == 'U' and vsharp and all(base[j] == ('U', a[1] + j) for j in range(len(base))):
            return ('direct', a[1], ())
        if a and a[0] == 'L' and all(base[j] == ('L', a[1], a[2] + j) for j in range(len(base))):
            f = loads.get(a[1])
            if not f:
                return None
            parent = region(f['base'], f['vsharp'], depth + 1)
            if not parent:
                return None
            return (parent[0], parent[1], parent[2] + ((f['imm'] + 4 * a[2], vsharp),))
        return None

    def desc(syms):
        a = syms[0] if syms else None
        if a and a[0] == 'U' and all(syms[j] == ('U', a[1] + j) for j in range(len(syms))):
            return ('direct', a[1], (), 0)
        if a and a[0] == 'L' and all(syms[j] == ('L', a[1], a[2] + j) for j in range(len(syms))):
            f = loads.get(a[1])
            if not f:
                return None
            r = region(f['base'], f['vsharp'])
            if not r:
                return None
            return (r[0], r[1], r[2], (f['imm'] + 4 * a[2]) & 0xffffffff, f['dyn'])
        if a and all(s and s[0] == 'C' for s in syms):
            return ('const', 0, (), 0, False, [x[1] for x in syms])
        return None

    out = []
    for kind, k, pc, name, payload in uses:
        if kind == 'smem':
            f = loads[k]
            if k not in numeric:
                out.append((pc, name, 'smem-nonnumeric(ptr/descriptor words)', ''))
                continue
            r = region(f['base'], f['vsharp'])
            out.append((pc, name, 'smem-region' if r else 'smem-UNRESOLVED', fmt_origin(r, 0)))
        elif kind == 'buf':
            d = desc(payload)
            out.append((pc, name, 'buffer', fmt_desc(d, srt_dword) if d else 'UNRESOLVED'))
        elif kind == 'img':
            d = desc(payload[0])
            out.append((pc, name, 'image', fmt_desc(d, srt_dword) if d else 'UNRESOLVED'))
            if payload[1] is not None:
                s = desc(payload[1])
                if s and s[0] == 'const' and len(s[5]) == 4:
                    out.append((pc, name, 'sampler-static', describe_sampler(s[5])))
                else:
                    out.append((pc, name, 'sampler', fmt_desc(s, srt_dword) if s else 'UNRESOLVED'))
        elif kind == 'flat':
            r = region(payload, False)
            out.append((pc, name, 'global-region', fmt_origin(r, 0)))
    return out


def describe_sampler(w):
    d = mem.decode_samp(w)
    hi_ok = (w[3] & 0x3fffffff) == 0
    return (f"clamp={d['clamp'][0]}{d['clamp'][1]}{d['clamp'][2]} mag={d['mag']} min={d['min']} z={d['z']} mip={d['mip']} "
            f"aniso={d['aniso']} cmp={d['cmp']} border={d['border']} fmode={d['filter_mode']} unorm={d['force_unorm']} "
            f"w3_zero_below_type={'y' if hi_ok else 'n'}")


def fmt_origin(r, byte):
    if not r:
        return 'UNRESOLVED'
    root, k, chain = r
    return f'{root}[{k}]' + ''.join(f'->{{{b:#x}{"V" if v else ""}}}' for b, v in chain) + f'+{byte:#x}'


def fmt_desc(d, srt):
    if d[0] in ('direct', 'const'):
        return f'{d[0]}[{d[1]}]' if d[0] == 'direct' else 'const'
    root, k, chain, byte = d[0], d[1], d[2], d[3]
    where = 'srt' if (srt is not None and k == srt) else 'userptr'
    if not chain:
        return f'{where}[{k}]+{byte:#x}' + ('[dyn]' if len(d) > 4 and d[4] else '')
    return f'{where}[{k}]' + ''.join(f'->{{{b:#x}{"V" if v else ""}}}' for b, v in chain) + f'+{byte:#x}'


def main():
    archive, out_tsv = sys.argv[1:3]
    import importlib
    with open(archive, 'rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        wa = {'shadowsmartblit': {'copyDepthBlit', 'computeDepthCopy'},
              'weathering': {'Weathering', 'TiledWeathering', 'heightMap_esmGaussianHorizontal9Compute',
                             'heightMap_esmGaussianVertical9Compute', 'weatheringvolume_draw'},
              'instanceculling': {'Prop', 'Slod'}, 'texturecompression': None}
        wb = {'scaleform_shaders_base': {'SF_VertexEAlpha', 'SF_TexTGCxformEAlphaDither'},
              'scaleform_shaders_base2': {'SF_BatchVertexCxformEAlpha'}}
        rows = mem.stage_slices(data, 0x40000, wa) + mem.stage_slices(data, 0xe980000, wb)
    seen = {}
    for r in rows:
        seen.setdefault((r['family'], r['key']), r)
    shapes = Counter()
    samp_fields = Counter()
    per_prog = defaultdict(Counter)
    srt_offsets = defaultdict(Counter)
    with open(out_tsv, 'w', encoding='utf-8', newline='') as f:
        f.write('program\tfamily\tkey\tuser_end\tsrt_user_dword\tsrt_dwords\tpc\tmnemonic\tkind\torigin\n')
        for (family, key), r in sorted(seen.items()):
            lay = mem.user_layout(r['header'])
            if lay is None:
                continue
            us, ue, srt_dw, srt_n, direct = lay
            res = analyse(r['code'], ue, srt_dw)
            for pc, name, kind, org in res:
                f.write(f'{r["program"]}\t{family}\t{key}\t{ue}\t{srt_dw}\t{srt_n}\t{pc:#x}\t{name}\t{kind}\t{org}\n')
                if kind == 'sampler-static':
                    samp_fields[org] += 1
                shape = re.sub(r'\[\d+\]', '[k]', re.sub(r'\+0x[0-9a-f]+', '+B', re.sub(r'\{0x[0-9a-f]+', '{b', org)))
                shapes[(kind, shape)] += 1
                per_prog[(family, key)][kind] += 1
                m = re.match(r'srt\[\d+\]\+(0x[0-9a-f]+)$', org)
                if m and kind in ('buffer', 'image', 'sampler'):
                    srt_offsets[kind][int(m.group(1), 16)] += 1
    print('sampler-static field combos:')
    for k, v in sorted(samp_fields.items(), key=lambda kv: -kv[1]):
        print(f'  {v:6d}  {k}')
    print('fold misses', dict(FOLD_MISS))
    print('origin shapes (kind, shape) -> uses')
    for k, v in sorted(shapes.items(), key=lambda kv: -kv[1]):
        print(f'  {v:6d}  {k}')
    for kind, c in srt_offsets.items():
        offs = sorted(c)
        print(kind, 'SRT byte offsets used', len(offs), 'min', hex(offs[0]), 'max', hex(offs[-1]),
              'dword-aligned', all(o % 4 == 0 for o in offs), '16B-aligned', all(o % 16 == 0 for o in offs),
              '32B-aligned(images)', all(o % 32 == 0 for o in offs) if kind == 'image' else '-')


if __name__ == '__main__':
    main()
