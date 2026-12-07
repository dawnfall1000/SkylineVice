"""r31 x1: static control-flow / decode census of the r30-w4 menu-path shader inventory for sv-shader.

Reads the local retail FXDB (`shaders.rpf`) and `target/census/r30-shader-programs-w4.tsv`; for every unique
(family, key) stage it decodes the reachable code by recursive descent (instruction lengths from the RDNA2 encoding
fields, mirroring `sv-shader/src/decode.rs::classify`), builds the CFG, finds loops (dominator back edges), checks
reducibility and runs a faithful Python mirror of `sv-shader/src/structurize.rs::plan`. It also checks every reachable
(encoding, opcode) against the sv-shader decoder tables (`optab.inc` + `optab_ext.inc`).

Emits only derived facts (no original or generated shader bytes):
  target/census/r31-x1-cfg.tsv          one row per unique stage
  target/census/r31-gates-x1.tsv        gate rows (pkg schema of target/r31-packages.md)

  py -3.12 -B tools/census/r31_x1_cfg.py $SKYLINEVICE_DUMP/shaders.rpf [--repo D:/SkylineVice-wt/r31-x1] [--out-dir DIR]
"""

import argparse
import csv
import mmap
import re
import struct
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from r30_w4_programs import Cursor  # noqa: E402

ARCHIVE_OFFSETS = (0x40000, 0xe980000)
FAMILY = {0: 'VS', 1: 'PS', 2: 'family2', 3: 'family3', 4: 'family4', 5: 'CS'}
COND = {4: 'scc0', 5: 'scc1', 6: 'vccz', 7: 'vccnz', 8: 'execz', 9: 'execnz'}
SOPP_ENDPGM, SOPP_BRANCH = 1, 2
SOP1_GETPC, SOP1_SETPC, SOP1_SWAPPC = 31, 32, 33


def load_optab(repo):
    names = {}
    for f in ('optab.inc', 'optab_ext.inc'):
        p = repo / 'crates/sv-shader/src' / f
        if not p.exists():
            continue
        for enc, op, name in re.findall(r'\(Enc::(\w+),\s*(\d+),\s*"([^"]+)"\)', p.read_text()):
            names.setdefault((enc, int(op)), name)
    return names


def classify(w, w1):
    """(encoding, opcode, dwords) or None. Mirror of decode.rs::classify (+ VINTRP)."""
    t9 = w >> 23
    if t9 == 0x17d:
        enc, op = 'SOP1', (w >> 8) & 0xff
    elif t9 == 0x17e:
        enc, op = 'SOPC', (w >> 16) & 0x7f
    elif t9 == 0x17f:
        enc, op = 'SOPP', (w >> 16) & 0x7f
    elif w >> 28 == 0xb:
        enc, op = 'SOPK', (w >> 23) & 0x1f
    elif w >> 30 == 2:
        enc, op = 'SOP2', (w >> 23) & 0x7f
    elif w >> 31 == 0:
        if w >> 25 == 0x3f:
            enc, op = 'VOP1', (w >> 9) & 0xff
        elif w >> 25 == 0x3e:
            enc, op = 'VOPC', (w >> 17) & 0xff
        else:
            enc, op = 'VOP2', (w >> 25) & 0x3f
    else:
        top = w >> 26
        table = {0x35: ('VOP3', (w >> 16) & 0x3ff), 0x33: ('VOP3P', (w >> 16) & 0x7f),
                 0x3d: ('SMEM', (w >> 18) & 0xff), 0x38: ('MUBUF', (w >> 18) & 0x7f),
                 0x3a: ('MTBUF', (w >> 16) & 7), 0x3c: ('MIMG', ((w >> 18) & 0x7f) | ((w & 1) << 7)),
                 0x36: ('DS', (w >> 18) & 0xff), 0x37: ('FLAT', (w >> 18) & 0x7f), 0x3e: ('EXP', 0),
                 0x32: ('VINTRP', (w >> 16) & 3)}
        if top not in table:
            return None
        enc, op = table[top]
    base = 2 if enc in ('SMEM', 'MUBUF', 'MTBUF', 'MIMG', 'DS', 'FLAT', 'EXP', 'VOP3', 'VOP3P') else 1
    s0 = w & 0x1ff
    extra = 0
    if enc == 'SOP1':
        extra = int(w & 0xff == 255)
    elif enc in ('SOPC', 'SOP2'):
        extra = int(w & 0xff == 255 or (w >> 8) & 0xff == 255)
    elif enc == 'SOPK':
        extra = int(op == 0x14)
    elif enc in ('VOP1', 'VOPC'):
        extra = int(s0 in (255, 250, 249, 233, 234))
    elif enc == 'VOP2':
        extra = int(s0 in (255, 250, 249, 233, 234)) + int(op in (0x20, 0x21, 0x2c, 0x2d))
    elif enc in ('VOP3', 'VOP3P'):
        extra = int(any((w1 >> (9 * k)) & 0x1ff == 255 for k in range(3)))
    elif enc == 'MIMG':
        extra = (w >> 1) & 3
    return enc, op, base + extra


def decode_reachable(code):
    words = struct.unpack_from(f'<{len(code) // 4}I', code)
    ins = {}
    work = [0]
    problems = []
    while work:
        at = work.pop()
        if at in ins:
            continue
        if at >= len(words):
            problems.append(f'falls off code at dword {at}')
            continue
        c = classify(words[at], words[at + 1] if at + 1 < len(words) else 0)
        if c is None:
            problems.append(f'unclassifiable word {words[at]:08x} at {at * 4:#x}')
            continue
        enc, op, nw = c
        ins[at] = (enc, op, nw, words[at])
        nxt = at + nw
        if enc == 'SOPP' and op in (SOPP_BRANCH, *COND):
            simm = words[at] & 0xffff
            simm = simm - 0x10000 if simm & 0x8000 else simm
            work.append(at + 1 + simm)
            if op == SOPP_BRANCH:
                continue
        if enc == 'SOPP' and op == SOPP_ENDPGM:
            continue
        if enc == 'SOP1' and op == SOP1_SETPC:
            problems.append(f's_setpc_b64 at {at * 4:#x}')
            continue
        if enc == 'SOPP' and op in (23, 24, 25, 26):
            problems.append(f's_cbranch_cdbg* at {at * 4:#x}')
        work.append(nxt)
    return ins, problems


def build_cfg(ins):
    order = sorted(ins)
    leaders = {0}
    for at in order:
        enc, op, nw, w = ins[at]
        if enc == 'SOPP' and op in (SOPP_BRANCH, *COND, SOPP_ENDPGM):
            if op != SOPP_ENDPGM:
                simm = w & 0xffff
                simm = simm - 0x10000 if simm & 0x8000 else simm
                leaders.add(at + 1 + simm)
            leaders.add(at + nw)
    leaders &= set(ins)
    starts = sorted(leaders)
    idx = {s: k for k, s in enumerate(starts)}
    blocks = []
    for k, s in enumerate(starts):
        end = starts[k + 1] if k + 1 < len(starts) else None
        at, last = s, s
        while at in ins and (end is None or at < end):
            last = at
            enc, op, nw, w = ins[at]
            at += nw
            if enc == 'SOPP' and op in (SOPP_BRANCH, *COND, SOPP_ENDPGM):
                break
        enc, op, nw, w = ins[last]
        if enc == 'SOPP' and op == SOPP_ENDPGM:
            term = ('end',)
        elif enc == 'SOPP' and op in (SOPP_BRANCH, *COND):
            simm = w & 0xffff
            simm = simm - 0x10000 if simm & 0x8000 else simm
            t = idx[last + 1 + simm]
            if op == SOPP_BRANCH:
                term = ('jump', t)
            else:
                f = idx[last + nw]
                term = ('jump', t) if t == f else ('cond', COND[op], t, f)
        else:
            term = ('jump', idx[last + nw]) if last + nw in idx else ('end',)
        blocks.append(term)
    succ = [[] if t[0] == 'end' else ([t[1]] if t[0] == 'jump' else [t[2], t[3]]) for t in blocks]
    return blocks, succ


def rpo_of(succ):
    seen, post, stack = {0}, [], [(0, 0)]
    while stack:
        b, k = stack[-1]
        if k < len(succ[b]):
            stack[-1] = (b, k + 1)
            s = succ[b][k]
            if s not in seen:
                seen.add(s)
                stack.append((s, 0))
        else:
            post.append(b)
            stack.pop()
    return post[::-1]


def dominators(succ, rpo):
    pred = [[] for _ in succ]
    for b, ss in enumerate(succ):
        for s in ss:
            pred[s].append(b)
    order = {b: k for k, b in enumerate(rpo)}
    idom = {rpo[0]: rpo[0]}
    changed = True
    while changed:
        changed = False
        for b in rpo[1:]:
            new = None
            for p in pred[b]:
                if p not in idom:
                    continue
                if new is None:
                    new = p
                else:
                    a, c = p, new
                    while a != c:
                        while order[a] > order[c]:
                            a = idom[a]
                        while order[c] > order[a]:
                            c = idom[c]
                    new = a
            if idom.get(b) != new:
                idom[b] = new
                changed = True
    return idom, pred, order


def dominates(idom, a, b):
    while True:
        if a == b:
            return True
        p = idom.get(b)
        if p is None or p == b:
            return False
        b = p


def loops_of(succ, idom, pred, order):
    loops = {}
    for b, ss in enumerate(succ):
        for s in ss:
            if order.get(s, -1) <= order.get(b, -1):
                if not dominates(idom, s, b):
                    raise ValueError(f'irreducible edge {b}->{s}')
                body = loops.setdefault(s, {s})
                work = [b]
                while work:
                    x = work.pop()
                    if x not in body:
                        body.add(x)
                        work.extend(pred[x])
    out = []
    for h, body in loops.items():
        exits = sorted({s for x in body for s in succ[x] if s not in body})
        out.append({'header': h, 'body': body, 'exits': exits})
    return out


def ipdoms(succ, loops, scope):
    n = len(succ)
    inside = (lambda x: True) if scope is None else (lambda x: x in loops[scope]['body'])
    header = None if scope is None else loops[scope]['header']
    sink = n
    nodes = [x for x in range(n) if inside(x)]

    def sx(x):
        v = sorted({sink if (s == header or not inside(s)) else s for s in succ[x]} or {sink})
        return v
    full = set(nodes) | {sink}
    pd = {x: set(full) for x in nodes}
    pd[sink] = {sink}
    changed = True
    while changed:
        changed = False
        for x in reversed(nodes):
            acc = None
            for s in sx(x):
                acc = set(pd[s]) if acc is None else acc & pd[s]
            new = (acc or set()) | {x}
            if new != pd[x]:
                pd[x] = new
                changed = True
    out = {}
    for b in nodes:
        strict = [x for x in pd[b] if x != b]
        best = max(strict, key=lambda x: len(pd[x])) if strict else None
        out[b] = None if best == sink else best
    return out


class Plan:
    """Mirror of structurize.rs::plan."""

    def __init__(self, blocks, succ, loops):
        self.blocks, self.succ, self.loops = blocks, succ, loops
        self.visited = [False] * len(blocks)
        self.opened = [False] * len(loops)
        self.ip = {}
        self.ifs = 0

    def loop_of_header(self, b):
        for k, l in enumerate(self.loops):
            if l['header'] == b:
                return k
        return None

    def ipdom(self, scope, b):
        if scope not in self.ip:
            self.ip[scope] = ipdoms(self.succ, self.loops, scope)
        return self.ip[scope].get(b)

    def edge(self, t, lp, stop):
        if lp is not None:
            lo = self.loops[lp]
            if t == lo['header']:
                return 'continue'
            if lo['exits'] and lo['exits'][0] == t:
                return 'break'
            if t not in lo['body']:
                raise ValueError(f'multi-level break to block {t}')
        if t == stop:
            return 'stop'
        return 'next'

    def region(self, start, stop, lp):
        b = start
        while True:
            if b == stop:
                return
            k = self.loop_of_header(b)
            if k is not None and not self.opened[k]:
                self.opened[k] = True
                self.region(b, None, k)
                if not self.loops[k]['exits']:
                    return
                m = self.loops[k]['exits'][0]
                e = self.edge(m, lp, stop)
                if e == 'next':
                    b = m
                    continue
                return
            if self.visited[b]:
                raise ValueError(f'block {b} reached by two structured paths')
            self.visited[b] = True
            t = self.blocks[b]
            if t[0] == 'end':
                return
            if t[0] == 'jump':
                e = self.edge(t[1], lp, stop)
                if e == 'next':
                    b = t[1]
                    continue
                return
            _, kind, taken, fall = t
            m = self.ipdom(lp, b)
            if m is None:
                m = stop
            self.ifs += 1
            for arm in (taken, fall):
                if arm == m:
                    continue
                e = self.edge(arm, lp, stop)
                if e == 'stop':
                    raise ValueError(f'selection arm jumps to an enclosing merge (block {arm})')
                if e == 'next':
                    self.region(arm, m, lp)
            if m is None or m == stop:
                return
            e = self.edge(m, lp, stop)
            if e == 'next':
                b = m
                continue
            return


def stage_tables(data, offset):
    r = Cursor(data, offset)
    assert r.get(4) == b'SGD5'
    r.get(8)
    for _ in range(r.u32()):
        r.sized()
    r.sized()
    out = []
    for _ in range(6):
        fam = []
        for _ in range(r.u32()):
            name = r.name()
            r.get(1)
            n = r.u32()
            start = r.at
            r.at += n
            end = r.at
            key = struct.unpack('<Q', r.get(8))[0]
            r.get(0x90)
            r.sized()
            fam.append((name, key, start, end))
        out.append(fam)
    return out


def analyse(code, optab):
    ins, problems = decode_reachable(code)
    res = {'reach_ins': len(ins), 'problems': problems}
    unknown = Counter()
    encs = Counter()
    for at, (enc, op, nw, w) in ins.items():
        encs[enc] += 1
        if (enc, op) not in optab:
            unknown[f'{enc}:{op}'] += 1
    res['encs'] = encs
    res['unknown'] = unknown
    conds = Counter()
    for at, (enc, op, nw, w) in ins.items():
        if enc == 'SOPP' and op in COND:
            conds[COND[op]] += 1
        if enc == 'SOP1' and op in (SOP1_GETPC, SOP1_SWAPPC):
            problems.append(f'{"s_getpc_b64" if op == SOP1_GETPC else "s_swappc_b64"} at {at * 4:#x}')
    res['conds'] = conds
    if any(p.startswith(('unclassifiable', 'falls off', 's_setpc', 's_cbranch_cdbg')) for p in problems):
        res['plan'] = 'no-cfg'
        return res
    blocks, succ = build_cfg(ins)
    res['blocks'] = len(blocks)
    rpo = rpo_of(succ)
    idom, pred, order = dominators(succ, rpo)
    try:
        loops = loops_of(succ, idom, pred, order)
    except ValueError as e:
        res['plan'] = f'irreducible: {e}'
        res['loops'] = '-'
        return res
    res['loops'] = len(loops)
    res['multi_exit'] = sum(1 for l in loops if len(l['exits']) > 1)
    if res['multi_exit']:
        res['plan'] = 'state-machine: multi-exit loop'
        return res
    p = Plan(blocks, succ, loops)
    try:
        p.region(0, None, None)
        missing = [b for b in range(len(blocks)) if not p.visited[b] and b in order]
        res['plan'] = 'structured' if not missing else f'structured-incomplete {missing[:5]}'
        res['ifs'] = p.ifs
    except ValueError as e:
        res['plan'] = f'state-machine: {e}'
    return res

# Crate-level gates of the x1 slice (static; kept here so a re-run reproduces the whole ledger).
EXTRA_GATES = [
    ['x1', 'sv-shader crate', '-', 'sv-rt::startup_rt_sr_lower::{decode,sem,cpu,isa,plan,interp,spv}', 'native',
     'crates/sv-shader/src/{decode,sem,cpu}.rs, src/sr/*; crates/sv-rt/src/startup_rt_sr_lower.rs (pub use)',
     'SR lowering must stay byte-identical after the move',
     'git mv (rename detected, 100% for cpu/sem/optab/interp/plan/spv); decode.rs adds VINTRP classify + general '
     'table only, SR path decode_program -> decode_with(code, mnemonic) unchanged; isa.rs adds an unreachable VINTRP arm',
     'static', 'closed', 'parent: run sv-rt CPU tests listed in handoff-r31-x1.md to confirm'],
    ['x1', 'sv-shader control flow', 'FXDB 5-3145', 'weathering classifier CS (s_getpc_b64 at 0x1a8)', 'uncovered',
     'x3 mem.rs (SMEM) + Ctx::code_dword', 's_getpc_b64-relative scalar load of constants embedded in the stage code',
     'r31-x1-cfg.tsv row 5-3145 problems column', 'static', 'open',
     'not a CF gate: x1 provides Ctx::code_dword(byte) so x2 (s_getpc_b64 -> constant pc) and x3 (s_load from that '
     'base -> folded constants) close it statically; no boot witness needed'],
    ['x1', 'sv-shader wave model', 'all Wave64 menu stages', 'Ctx::ballot/read_lane/set_lane_mask (Subgroup model)',
     'native', 'crates/sv-shader/src/ctx.rs',
     'Wave64 source mapped to one native subgroup; masks clip to live lanes; exact Wave64 only via '
     'require_workgroup_wave (compute <= 64 lanes)', 'design per AGENTS.md wave64->32-lane rule', 'static', 'closed',
     'x4 decides per program which cross-lane ops need the workgroup model; graphics stages with lane-count-dependent '
     'cross-lane ops have no exact model yet (they refuse through require_workgroup_wave)'],
    ['x1', 'sv-shader wave model', 'pixel stages using ballot/readlane',
     'SubgroupLocalInvocationId / OpGroupNonUniformBallot in fragment shaders', 'guarded',
     'crates/sv-shader/src/ctx.rs ballot()',
     "helper invocations' participation in non-uniform group ops is implementation-defined in Vulkan",
     'Vulkan spec (helper invocations / subgroup ops); the inventory execz skips rely only on EXEC tests, exact for '
     'live lanes', 'static', 'open',
     'witness: GPU fixture (parent) comparing a PS with helper lanes against the x5 CPU interpreter'],
]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('archive', type=Path)
    ap.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[2])
    ap.add_argument('--inventory', type=Path, default=Path('D:/SkylineVice/target/census/r30-shader-programs-w4.tsv'))
    ap.add_argument('--out-dir', type=Path, default=Path('D:/SkylineVice/target/census'))
    args = ap.parse_args()
    optab = load_optab(args.repo)
    rows = list(csv.DictReader(args.inventory.open(encoding='utf-8'), delimiter='\t'))
    wanted = {}
    for r in rows:
        wanted.setdefault((int(r['family']), r['key']), []).append(r)
    found = {}
    with args.archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        for off in ARCHIVE_OFFSETS:
            for fam, table in enumerate(stage_tables(data, off)):
                for name, key, start, end in table:
                    k = (fam, f'{key:016x}')
                    if k in wanted and k not in found:
                        assert data[start:start + 8] == b'sgaProg\0'
                        hl, cl = struct.unpack_from('<II', data, start + 8)
                        code_at = start + 16 + hl
                        found[k] = analyse(bytes(data[code_at:code_at + cl]), optab)
    out_rows = []
    gates = []
    totals = Counter()
    for k, links in sorted(wanted.items()):
        fam, key = k
        r0 = links[0]
        a = found.get(k)
        if a is None:
            continue
        unk = sum(a['unknown'].values())
        plan = a['plan']
        totals[plan.split(':')[0]] += 1
        out_rows.append([f'{fam}-{r0["ordinal"]}', FAMILY.get(fam, fam), key, r0['program'], r0['effect'],
                         len(links), r0['code_len'], a['reach_ins'], a.get('blocks', '-'), a.get('loops', '-'),
                         a.get('multi_exit', '-'), a.get('ifs', '-'),
                         ','.join(f'{c}={n}' for c, n in sorted(a['conds'].items())) or '-', plan,
                         unk, ','.join(f'{c}x{n}' for c, n in a['unknown'].most_common(8)) or '-',
                         ';'.join(a['problems'][:4]) or '-'])
        cf_ok = plan == 'structured' or plan.startswith('state-machine')
        decode_ok = unk == 0
        site = f'FXDB {fam}-{r0["ordinal"]} key {key}'
        func = f'{r0["program"]} ({FAMILY.get(fam, fam)})'
        ev = (f'static: r31_x1_cfg.py over shaders.rpf; {a["reach_ins"]} reachable instrs, '
              f'{a.get("blocks", "-")} blocks, {a.get("loops", "-")} loops; links={len(links)} '
              f'({r0["effect"]}/{r0["technique"]})')
        gates.append(['x1', 'sv-shader control flow', site, func,
                      'native' if cf_ok else 'owner-refusal',
                      'crates/sv-shader/src/structurize.rs + cfg.rs',
                      f'cfg::build + structurize::plan -> {plan}', ev, 'static',
                      'closed' if cf_ok else 'open',
                      ('pc-switch fallback (valid, uniform selector)' if plan.startswith('state-machine') else '')
                      + (f'; problems: {";".join(a["problems"][:3])}' if a['problems'] else '')])
        gates.append(['x1', 'sv-shader decode', site, func,
                      'native' if decode_ok else 'uncovered',
                      'crates/sv-shader/src/decode.rs optab.inc+optab_ext.inc',
                      'every reachable (encoding, opcode) has a decoder row' if decode_ok else
                      f'{unk} reachable instrs without a decoder row', ev, 'static',
                      'closed' if decode_ok else 'open',
                      '' if decode_ok else 'x2 appends optab_ext.inc rows from the independent AnyPS5 decode: '
                      + ','.join(f'{c}x{n}' for c, n in a['unknown'].most_common(6))])
    args.out_dir.mkdir(parents=True, exist_ok=True)
    hdr = ['stage', 'kind', 'key', 'program', 'effect', 'links', 'code_len', 'reach_ins', 'blocks', 'loops',
           'multi_exit_loops', 'selections', 'cbranch', 'plan', 'undecodable', 'undecodable_top', 'problems']
    with (args.out_dir / 'r31-x1-cfg.tsv').open('w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(hdr)
        w.writerows(out_rows)
    ghdr = ['pkg', 'root', 'site_elf', 'function', 'kind', 'owner', 'condition', 'stock_evidence',
            'observed_or_static', 'fix_status', 'note']
    with (args.out_dir / 'r31-gates-x1.tsv').open('w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(ghdr)
        w.writerows(gates + EXTRA_GATES)
    print(f'{len(rows)} links, {len(wanted)} unique stages, {len(found)} analysed; plans {dict(totals)}')
    print('undecodable stages:', sum(1 for r in out_rows if r[14]), 'gates', Counter((g[0+4], g[9]) for g in gates))


if __name__ == '__main__':
    main()
