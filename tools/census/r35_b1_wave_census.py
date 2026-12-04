"""r35-b1: static census of the weathering v_readfirstlane_b32 / v_writelane_b32 refusals (GPU-free).

Mirrors crates/sv-shader/src/wave/{uniform,spill}.rs on the local dump extracts (target/shader-cache/r31/in) and
writes target/census/r35-gates-b1.tsv plus a JSON summary. Payload bytes are read locally and never written out.

usage: python -I tools/census/r35_b1_wave_census.py [--report target/shader-cache/r34/lower-report.tsv]
"""
import csv, json, os, re, struct, sys
from collections import Counter, defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DATA = os.environ.get('SV_DATA', 'D:/SkylineVice')
IN = os.path.join(DATA, 'target/shader-cache/r31/in')
REPORT = os.path.join(DATA, 'target/shader-cache/r34/lower-report.tsv')
FORMS = os.path.join(DATA, 'external/AnyPS5/tools/gfx1013_isa_forms.txt')

forms = {}
for line in open(FORMS, encoding='utf-8'):
    p = line.split()
    if len(p) == 4 and p[3].isdigit() and not line.startswith('#'):
        forms.setdefault((p[1], p[2]), {})[int(p[3])] = p[0].lower()


def nm(enc, form, op):
    return forms.get((enc, form), {}).get(op, f'{enc}#{op}')


def wide(n):
    return n.endswith(('_b64', '_u64', '_i64', '_f64')) or n.startswith(('v_mad_u64', 'v_mad_i64'))


class I:
    pass


def decode(code):
    w = struct.unpack('<%dI' % (len(code) // 4), code[: len(code) // 4 * 4])
    out, k = [], 0
    while k < len(w):
        a = w[k]
        i = I(); i.pc = k * 4; i.reads = set(); i.may = set(); i.full = set(); i.swrite = set(); i.sread = set()
        i.cross_src = set(); i.lane = None; i.target = None; i.enc = '?'; n = 1
        b = w[k + 1] if k + 1 < len(w) else 0
        if a >> 23 == 0x17f:
            i.enc = 'SOPP'; op = (a >> 16) & 0x7f; i.name = nm('SOPP', 'base', op)
            if i.name.startswith(('s_cbranch', 's_branch')):
                i.target = i.pc + 4 + 4 * struct.unpack('<h', struct.pack('<H', a & 0xffff))[0]
        elif a >> 23 == 0x17d:
            i.enc = 'SOP1'; op = (a >> 8) & 0xff; s0 = a & 0xff; n += s0 == 255; i.name = nm('SOP1', 'base', op)
            d = (a >> 16) & 0x7f; i.s0 = s0; i.sdst = d
            i.sread |= {s0, s0 + 1} if wide(i.name) else {s0}
            if 'saveexec' in i.name or 'wrexec' in i.name:
                i.swrite |= {126, 127, d, d + 1}; i.sread |= {126, 127}
            else:
                i.swrite |= {d, d + 1} if wide(i.name) else {d}
        elif a >> 23 == 0x17e:
            i.enc = 'SOPC'; s0 = a & 0xff; s1 = (a >> 8) & 0xff; n += 255 in (s0, s1); i.name = nm('SOPC', 'base', (a >> 16) & 0x7f)
        elif a >> 28 == 0xb:
            i.enc = 'SOPK'; i.name = nm('SOPK', 'base', (a >> 23) & 0x1f); i.swrite.add((a >> 16) & 0x7f)
            n += ((a >> 23) & 0x1f) == 0x14
        elif a >> 30 == 2:
            i.enc = 'SOP2'; s0 = a & 0xff; s1 = (a >> 8) & 0xff; n += 255 in (s0, s1); i.name = nm('SOP2', 'base', (a >> 23) & 0x7f)
            d = (a >> 16) & 0x7f; i.s0, i.s1, i.sdst = s0, s1, d
            i.swrite |= {d, d + 1} if wide(i.name) else {d}
        elif a >> 31 == 0:
            s0 = a & 0x1ff; vs1 = (a >> 9) & 0xff
            if a >> 25 == 0x3f:
                i.enc = 'VOP1'; op = (a >> 9) & 0xff; i.name = nm('VOP1', 'base', op); vd = (a >> 17) & 0xff; two = False
            elif a >> 25 == 0x3e:
                i.enc = 'VOPC'; op = (a >> 17) & 0xff; i.name = nm('VOPC', 'base', op); vd = None; two = True
            else:
                i.enc = 'VOP2'; op = (a >> 25) & 0x3f; i.name = nm('VOP2', 'base', op); vd = (a >> 17) & 0xff; two = True
                if op in (0x20, 0x21, 0x2c, 0x2d):
                    n += 1
            n += s0 in (255, 250, 249, 233, 234)
            width = 2 if wide(i.name) else 1
            if s0 == 249:
                d = b
                if not (d >> 23) & 1:
                    i.reads.add(d & 0xff)
                if two and not (d >> 31) & 1:
                    i.reads.add(vs1)
                partial = (d >> 8) & 7 != 6
            elif s0 in (250, 233, 234):
                i.cross_src = set(range(b & 0xff, (b & 0xff) + width)); i.reads |= i.cross_src
                # DPP16 with full row/bank masks and bound_ctrl writes every active lane (mirrors dpp_full_write)
                partial = not (s0 == 250 and b >> 24 == 0xff and (b >> 19) & 1)
                if two:
                    i.reads |= set(range(vs1, vs1 + width))
            else:
                if s0 >= 256:
                    i.reads |= set(range(s0 - 256, s0 - 256 + width))
                if two:
                    i.reads |= set(range(vs1, vs1 + width))
                partial = False
            if i.enc == 'VOPC':
                if i.name.startswith('v_cmpx'):
                    i.swrite |= {126, 127}
                else:
                    i.swrite |= {106, 107}
            elif i.name == 'v_readfirstlane_b32':
                i.swrite.add(vd); i.rfl_src = s0
            else:
                i.may |= set(range(vd, vd + width))
                if partial or i.name.startswith(('v_mac', 'v_fmac')) or i.name.endswith('16') or '_pk' in i.name:
                    i.reads |= set(range(vd, vd + width))
                else:
                    i.full |= set(range(vd, vd + width))
            if i.name.startswith(('v_movrel', 'v_swaprel')):
                i.unknown = True
        else:
            t = a >> 26
            if t == 0x35:
                i.enc = 'VOP3'; op = (a >> 16) & 0x3ff
                srcs = [b & 0x1ff, (b >> 9) & 0x1ff, (b >> 18) & 0x1ff]
                n = 2 + (255 in srcs)
                if op < 0x100:
                    i.name = nm('VOPC', 'vop3', op)
                elif ('VOP3', 'base') in forms and op in forms[('VOP3', 'base')]:
                    i.name = forms[('VOP3', 'base')][op]
                elif op < 0x180:
                    i.name = nm('VOP2', 'vop3', op)
                else:
                    i.name = nm('VOP1', 'vop3', op)
                i.op = op; i.srcs = srcs; vd = a & 0xff
                width = 2 if wide(i.name) else 1
                for s in srcs:
                    if s >= 256:
                        i.reads |= set(range(s - 256, s - 256 + width))
                if op < 0x100:
                    i.swrite |= {126, 127} if i.name.startswith('v_cmpx') else {vd, vd + 1}
                elif i.name in ('v_readlane_b32', 'v_readfirstlane_b32'):
                    i.swrite.add(vd); i.reads.clear()
                    if i.name == 'v_readlane_b32':
                        i.lane = srcs[1]; i.bank = srcs[0] - 256
                elif i.name == 'v_writelane_b32':
                    i.lane = srcs[1]; i.bank = vd; i.val = srcs[0]
                else:
                    i.may |= set(range(vd, vd + width))
                    if (a >> 14) & 1 or i.name.startswith(('v_mac', 'v_fmac')) or i.name.endswith('16') or '_pk' in i.name:
                        i.reads |= set(range(vd, vd + width))
                    else:
                        i.full |= set(range(vd, vd + width))
            elif t == 0x33:
                i.enc = 'VOP3P'; i.name = 'vop3p'; srcs = [b & 0x1ff, (b >> 9) & 0x1ff, (b >> 18) & 0x1ff]; n = 2 + (255 in srcs)
                for s in srcs:
                    if s >= 256:
                        i.reads.add(s - 256)
                i.may.add(a & 0xff); i.reads.add(a & 0xff)
            elif t == 0x3d:
                i.enc = 'SMEM'; n = 2; i.name = nm('SMEM', 'base', (a >> 18) & 0xff)
                if 'load' in i.name:
                    sd = (a >> 6) & 0x7f; i.swrite |= set(range(sd, sd + 16))
            elif t in (0x38, 0x3a):
                i.enc = 'MUBUF' if t == 0x38 else 'MTBUF'; n = 2
                i.name = nm(i.enc, 'base', (a >> 18) & 0x7f if t == 0x38 else (a >> 16) & 7)
                vaddr, vdata = b & 0xff, (b >> 8) & 0xff
                if (a >> 12) & 1 or (a >> 13) & 1:
                    i.reads |= {vaddr, vaddr + 1}
                if 'load' in i.name or ('atomic' in i.name and (a >> 14) & 1):
                    i.may |= set(range(vdata, vdata + 5))
                    cnt = {'x4': 4, 'x3': 3, 'x2': 2}.get(i.name[-2:], 1)
                    i.full |= set(range(vdata, vdata + cnt)) if 'd16' not in i.name and 'byte' not in i.name and 'short' not in i.name else set()
                else:
                    i.reads |= set(range(vdata, vdata + 4))
            elif t == 0x3c:
                i.enc = 'MIMG'; nsa = (a >> 1) & 3; n = 2 + nsa
                op = ((a >> 18) & 0x7f) | ((a & 1) << 7); i.name = nm('MIMG', 'base', op)
                vaddr, vdata = b & 0xff, (b >> 8) & 0xff; dmask = (a >> 8) & 15; dim = (a >> 3) & 7
                coords = {0: 1, 1: 2, 2: 3, 3: 3, 4: 2, 5: 3, 6: 3, 7: 3}[dim]
                if 0x20 <= op <= 0x5f:
                    base = op & 7; extra = (op & 16 != 0) + (op & 8 != 0) + (base in (5, 6)) + (base == 4) + (base in (1, 3, 6)) + (2 * {0: 1, 1: 2, 2: 3, 3: 3, 4: 2, 5: 2, 6: 2, 7: 2}[dim] if base in (2, 3) else 0)
                    cnt = coords + extra
                elif op in (0x01, 0x04, 0x05, 0x09, 0x0b):
                    cnt = coords + 1
                elif op == 0x0e:
                    cnt = 1
                else:
                    cnt = coords
                if nsa:
                    addrs = [vaddr] + [(w[k + 2 + j // 4] >> (8 * (j % 4))) & 0xff for j in range(cnt - 1)]
                else:
                    addrs = list(range(vaddr, vaddr + cnt))
                i.reads |= set(addrs)
                comps = 4 if 0x40 <= op <= 0x5f else max(1, bin(dmask).count('1'))
                if 0x08 <= op <= 0x0b:
                    i.reads |= set(range(vdata, vdata + comps))
                else:
                    i.may |= set(range(vdata, vdata + comps)); i.full |= set(range(vdata, vdata + comps))
            elif t == 0x36:
                i.enc = 'DS'; n = 2; i.name = nm('DS', 'base', (a >> 18) & 0xff)
                for s in (b & 0xff, (b >> 8) & 0xff, (b >> 16) & 0xff):
                    i.reads |= {s, s + 1}
                if any(p in i.name for p in ('read', 'load', '_rtn', 'swizzle', 'permute', 'append', 'consume')):
                    vd = b >> 24; i.may |= set(range(vd, vd + 4))
                i.cross_src = {(b >> 8) & 0xff} if any(p in i.name for p in ('swizzle', 'permute')) else set()
            elif t == 0x37:
                i.enc = 'FLAT'; n = 2; i.name = nm('FLAT', 'base', (a >> 18) & 0x7f)
                i.reads |= {b & 0xff, (b & 0xff) + 1} | set(range((b >> 8) & 0xff, ((b >> 8) & 0xff) + 4))
                if 'load' in i.name:
                    vd = b >> 24; i.may |= set(range(vd, vd + 4))
            elif t == 0x3e:
                i.enc = 'EXP'; n = 2; i.name = 'exp'
                for s in range(4):
                    if (a >> s) & 1:
                        i.reads.add((b >> (8 * s)) & 0xff)
            elif t == 0x32:
                i.enc = 'VINTRP'; i.name = 'v_interp'; i.reads.add(a & 0xff); i.may.add((a >> 18) & 0xff)
            else:
                i.enc = '?'; i.name = '?%08x' % a
        i.nw = n
        out.append(i)
        if i.name == 's_endpgm' and not any(getattr(x, 'target', None) and x.target > i.pc for x in out):
            break
        k += n
    return out


def exec_effect(i):
    if not (126 in i.swrite or 127 in i.swrite):
        return 'none'
    n = i.name
    if n.startswith('v_cmpx'):
        return 'narrow'
    if i.enc == 'SOP1':
        if n in ('s_and_saveexec_b64', 's_and_saveexec_b32', 's_andn1_saveexec_b64', 's_andn1_saveexec_b32', 's_andn1_wrexec_b64', 's_andn1_wrexec_b32'):
            return 'narrow'
        if n in ('s_mov_b64', 's_mov_b32') and i.sdst == 126 and i.s0 == 126:
            return 'narrow'
        return 'widen'
    if i.enc == 'SOP2' and i.sdst == 126:
        if n in ('s_and_b64', 's_and_b32') and 126 in (i.s0, i.s1):
            return 'narrow'
        if n in ('s_andn2_b64', 's_andn2_b32') and i.s0 == 126:
            return 'narrow'
    return 'widen'


def spill_form(i):
    if i.name not in ('v_writelane_b32', 'v_readlane_b32') or i.lane is None:
        return None
    if not (128 <= i.lane <= 192):
        return None
    if i.name == 'v_writelane_b32':
        if i.val >= 256:
            return None
        return (i.bank, (i.lane - 128) & 63)
    if i.bank < 0:
        return None
    return (i.bank, (i.lane - 128) & 63)


def cfg(ins):
    idx = {x.pc: k for k, x in enumerate(ins)}
    leaders = {0}
    for k, x in enumerate(ins):
        if x.target is not None:
            leaders.add(idx.get(x.target, 0)); leaders.add(k + 1)
        if x.name == 's_endpgm':
            leaders.add(k + 1)
    leaders = sorted(l for l in leaders if l < len(ins))
    blocks = []
    for j, f in enumerate(leaders):
        last = (leaders[j + 1] - 1) if j + 1 < len(leaders) else len(ins) - 1
        blocks.append((f, last))
    bid = {f: j for j, (f, _) in enumerate(blocks)}
    succ = []
    for f, l in blocks:
        x = ins[l]; s = []
        if x.name == 's_endpgm':
            pass
        elif x.name == 's_branch':
            s.append(bid[idx[x.target]])
        else:
            if x.target is not None:
                s.append(bid[idx[x.target]])
            if l + 1 < len(ins):
                s.append(bid[l + 1])
        succ.append(s)
    return blocks, succ


E, W, O = 1, 2, 4
CLEAN, AC, TAINT = 0, 1, 2


def prove_bank(ins, blocks, succ, bank, ops):
    def step(k):
        x = ins[k]
        if k in ops:
            return ('W' if x.name == 'v_writelane_b32' else 'R', ops[k][1])
        if getattr(x, 'unknown', False):
            raise ValueError(f'{x.name} may write any VGPR')
        return ('X', bank in x.reads, bank in x.full, bank in x.may, exec_effect(x), bank in x.cross_src)

    def transfer(s, st):
        slots, vec = s
        if st[0] == 'W':
            slots = list(slots); slots[st[1]] = W; return (tuple(slots), TAINT)
        if st[0] == 'R':
            return s
        _, rd, full, may, ex, cr = st
        if may:
            slots = tuple(v | O for v in slots)
            if full and vec == TAINT:
                vec = AC
        if ex == 'widen' and vec == AC:
            vec = TAINT
        return (slots, vec)

    def check(s, st, k):
        if st[0] == 'R':
            if s[0][st[1]] != W:
                return f'spill slot {st[1]} may hold {"entry" if s[0][st[1]] & E else "ordinary"} value at {ins[k].pc:#x}'
        elif st[0] == 'X':
            if st[5]:
                return f'cross-lane read of bank at {ins[k].pc:#x}'
            if st[1] and s[1] == TAINT:
                return f'ordinary read of bank may observe a spill lane at {ins[k].pc:#x} ({ins[k].name})'
        return None

    steps = [[(k, step(k)) for k in range(f, l + 1)] for f, l in blocks]
    inn = [None] * len(blocks); inn[0] = (tuple([E] * 64), CLEAN)
    changed = True
    while changed:
        changed = False
        for b in range(len(blocks)):
            if inn[b] is None:
                continue
            s = inn[b]
            for _, st in steps[b]:
                s = transfer(s, st)
            for t in succ[b]:
                if inn[t] is None:
                    inn[t] = s; changed = True
                else:
                    m = (tuple(a | c for a, c in zip(inn[t][0], s[0])), max(inn[t][1], s[1]))
                    if m != inn[t]:
                        inn[t] = m; changed = True
    for b in range(len(blocks)):
        if inn[b] is None:
            continue
        s = inn[b]
        for k, st in steps[b]:
            e = check(s, st, k)
            if e:
                return e
            s = transfer(s, st)
    return None


def main():
    rows = list(csv.DictReader(open(REPORT, encoding='utf-8'), delimiter='\t'))
    man = {r['key']: r for r in csv.DictReader(open(os.path.join(IN, 'manifest.tsv'), encoding='utf-8'), delimiter='\t')}
    out = []
    summary = Counter(); reasons = Counter()
    for r in rows:
        m = re.search(r'unsupported (v_readfirstlane_b32|v_writelane_b32) \(Some\((\w+)\)\) at (0x[0-9a-f]+)', r['lower'])
        if not m:
            continue
        blob = open(os.path.join(IN, man[r['key']]['blob']), 'rb').read()
        hl, cl = struct.unpack('<II', blob[8:16]); code = blob[16 + hl:16 + hl + cl]
        ins = decode(code)
        blocks, succ = cfg(ins)
        if m.group(1) == 'v_readfirstlane_b32':
            k = next(j for j, x in enumerate(ins) if x.name == 'v_readfirstlane_b32')
            start = 13  # s_inst_prefetch + 12-instruction NGG passthrough prologue
            bad = [x for x in ins[start:k] if exec_effect(x) != 'none' or x.target is not None]
            # backward slice
            chain, ok, work, seen = [], True, [(k, ins[k].rfl_src - 256)], set()
            while work:
                at, reg = work.pop()
                if (at, reg) in seen:
                    continue
                seen.add((at, reg))
                j = next((j for j in range(at - 1, start - 1, -1) if reg in ins[j].may or getattr(ins[j], 'unknown', False)), None)
                if j is None:
                    ok = False; chain.append(f'v{reg}=ENTRY'); continue
                d = ins[j]
                if d.enc not in ('VOP1', 'VOP2', 'VOP3') or d.cross_src or d.name.startswith(('v_cndmask', 'v_addc', 'v_subb', 'v_add_co_ci', 'v_sub_co_ci', 'v_mbcnt', 'v_interp', 'v_readlane', 'v_writelane')):
                    ok = False
                chain.append(d.name)
                work += [(j, s) for s in d.reads]
            sgpr_leaf = 's9'
            verdict = 'proven_uniform' if ok and not bad else 'refused'
            summary[('VS', verdict)] += 1
            out.append(dict(pkg='b1', root=r['program'], site_elf=f"{r['stage']}:{r['ordinal']}:{ins[k].pc:#x}", function='v_readfirstlane_b32',
                            kind='scalarization_uniform', owner='wave/uniform.rs', condition='slice=' + '<-'.join(chain) + f'; no EXEC write/branch after NGG prologue',
                            stock_evidence='r34 lower-report: needs exact Wave64 lane semantics (v_readfirstlane_b32)', observed_or_static='static',
                            fix_status='lowered:own-lane value in lane-local projection' if verdict == 'proven_uniform' else 'refused', note=f'key={r["key"]}'))
        else:
            ops, cands, spoiled = {}, defaultdict(dict), {}
            for k, x in enumerate(ins):
                if x.name in ('v_writelane_b32', 'v_readlane_b32'):
                    f = spill_form(x)
                    if f:
                        cands[f[0]][k] = f
                    else:
                        spoiled[x.bank] = f'non-constant lane form at {x.pc:#x}'
            proven, refused = [], {}
            for bank, ops in cands.items():
                if bank in spoiled:
                    refused[bank] = spoiled[bank]; continue
                e = prove_bank(ins, blocks, succ, bank, ops)
                (refused.__setitem__(bank, e) if e else proven.append(bank))
            nw = sum(1 for x in ins if x.name == 'v_writelane_b32'); nr = sum(1 for x in ins if x.name == 'v_readlane_b32')
            spilled = sorted({('exec' if x.val in (126, 127) else 's') for x in ins if x.name == 'v_writelane_b32'})
            verdict = 'proven_spill' if proven and not refused else 'refused'
            summary[('PS', verdict)] += 1
            for e in refused.values():
                reasons[re.sub(r'0x[0-9a-f]+', '#', e)] += 1
            nxt = next((x.name for x in ins if x.name.startswith('v_cmp') or x.name in ('v_add_co_u32', 'v_sub_co_u32', 'v_addc_co_u32', 'v_add_co_ci_u32')), None)
            out.append(dict(pkg='b1', root=r['program'], site_elf=f"{r['stage']}:{r['ordinal']}:{m.group(3)}", function='v_writelane_b32/v_readlane_b32',
                            kind='scalar_spill_to_vgpr_lane', owner='wave/spill.rs',
                            condition=f'banks={sorted(cands)} writes={nw} reads={nr} spilled={"+".join(spilled)}; blocks={len(blocks)}',
                            stock_evidence='r34 lower-report: needs exact Wave64 lane semantics (v_writelane_b32)', observed_or_static='static',
                            fix_status=('lowered:private scalar slots; next gate ' + (nxt or 'none')) if verdict == 'proven_spill' else 'refused: ' + '; '.join(f'v{b}: {e}' for b, e in refused.items()),
                            note=f'key={r["key"]}'))
    os.makedirs(os.path.join(DATA, 'target/census'), exist_ok=True)
    cols = ['pkg', 'root', 'site_elf', 'function', 'kind', 'owner', 'condition', 'stock_evidence', 'observed_or_static', 'fix_status', 'note']
    with open(os.path.join(DATA, 'target/census/r35-gates-b1.tsv'), 'w', encoding='utf-8', newline='') as f:
        wr = csv.DictWriter(f, cols, delimiter='\t'); wr.writeheader(); wr.writerows(out)
    print(json.dumps({'summary': {f'{a}:{b}': c for (a, b), c in summary.items()}, 'refusals': reasons.most_common(20), 'rows': len(out)}, indent=1))


if __name__ == '__main__':
    main()
