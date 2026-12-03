"""Receiver-type refinement for the census' open indirect-call sites (analysis only, no IDA, no boot).

Reads target/census/cha/ facts + indirect-candidates.tsv + the PS5 ELF (_decomp/ps5-retail/eboot.elf, ELF VA) and
adds ``refined_candidates / refined_n / refined_method / refined_conf`` columns to indirect-candidates.tsv.

Method (a small backward value-origin analysis, capstone over the ELF; linear back-scan inside one function, stops at
a block boundary that cannot fall through):

  origin(reg @ site) -> arg(i) | addr(va) | gld(va) | stk(off) | ld(origin,disp) | ret(callsite) | slot-spill | unk
  arg-fnptr         call target is a function-pointer argument (also through a spilled [rbp-N]) -> constants passed by
                    every direct caller (<= 3 hops)                                                [high/medium]
  arg-field-fnptr   call [arg+d]: caller passes a static object (RELA data), a stack struct (stores in the caller),
                    or recurses                                                                      [medium]
  rcv-static        receiver is lea [rip+obj]: vptr read from RELA data                                [high]
  rcv-local-ctor    receiver is a stack object / fresh call result: last vptr store or ctor call on it [high]
  rcv-this-ctor     receiver is `this` of a ctor that already stored its vptr                          [high]
  rcv-arg-callers   receiver is an argument: union of classes of the receivers at every direct caller [medium]
  rcv-this-vtable   function is a vtable slot: classes whose vtable holds it                           [medium]
  rcv-global-writer receiver loaded from a global: most-derived classes the global's writers construct [medium]
  rcv-field-type    receiver is field d of a typed object: classes stored into (class, d) by its ctors  [medium]
  jmp-intra         `jmp reg` through a rel32/abs jump table whose entries stay inside the function: not an
                    indirect call edge (dropped)
  eh-landing-pad    call/jmp in a block with no fall-through entry (cleanup after a throw): off the normal path

Anything not narrowed keeps its original set and is emitted as an open group with a runtime witness
(see indirect-witness-refined.cdb).
"""
import argparse
import bisect
import csv
import json
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

try:
    import capstone
    from capstone import x86_const as X
except ImportError:  # pragma: no cover
    sys.exit('capstone is required: py -3 -m pip install capstone')

REPO = Path(__file__).resolve().parents[2]
ELF = REPO / '_decomp/ps5-retail/eboot.elf'
csv.field_size_limit(1 << 30)
sys.setrecursionlimit(10000)

ARGREGS = ['rdi', 'rsi', 'rdx', 'rcx', 'r8', 'r9']
VOLATILE = {'rax', 'rcx', 'rdx', 'rsi', 'rdi', 'r8', 'r9', 'r10', 'r11'}
STACK = {'rsp', 'rbp'}
CANON = {}
for _r in ('ax', 'bx', 'cx', 'dx', 'si', 'di', 'sp', 'bp'):
    for _n in ('r' + _r, 'e' + _r, _r):
        CANON[_n] = 'r' + _r
for _r, _l in (('ax', 'al'), ('bx', 'bl'), ('cx', 'cl'), ('dx', 'dl'), ('si', 'sil'), ('di', 'dil'), ('sp', 'spl'),
               ('bp', 'bpl')):
    CANON[_l] = 'r' + _r
CANON.update({'ah': 'rax', 'bh': 'rbx', 'ch': 'rcx', 'dh': 'rdx'})
for _i in range(8, 16):
    for _s in ('', 'd', 'w', 'b'):
        CANON['r%d%s' % (_i, _s)] = 'r%d' % _i
UNC = {'jmp', 'ret', 'ud2', 'int', 'int3', 'retf', 'hlt'}


def hx(v):
    return '%08X' % v


class Ins:
    __slots__ = ('addr', 'size', 'mn', 'ops', 'wr', 'raw')


class Prog:
    def __init__(self, facts_dir, elf=ELF):
        d = Path(facts_dir)
        self.vts = json.loads((d / 'vtables.json').read_text())
        st = json.loads((d / 'stores.json').read_text())
        self.vptr = {int(k): v for k, v in st['vptr'].items()}       # func -> [[site, vt, reg, off]]
        self.gstore = {int(k): v for k, v in st['global'].items()}
        self.field = {int(k): v for k, v in st['field'].items()}
        self.sites = json.loads((d / 'sites.json').read_text())
        self.fstart, self.fend, self.fname = [], {}, {}
        for line in (d / 'funcs.tsv').read_text().splitlines():
            a, b, n = (line.split('\t') + [''])[:3]
            a = int(a, 16)
            self.fstart.append(a)
            self.fend[a] = int(b, 16)
            self.fname[a] = n
        self.fstart.sort()
        self.fset = set(self.fstart)
        self.out_e, self.in_e = defaultdict(set), defaultdict(set)
        for line in (d / 'edges.tsv').read_text().splitlines():
            a, b = line.split('\t')
            a, b = int(a, 16), int(b, 16)
            self.out_e[a].add(b)
            self.in_e[b].add(a)
        self.vt_by_start = sorted((v['start'], i) for i, v in enumerate(self.vts))
        self.vt_keys = [s for s, _ in self.vt_by_start]
        self.contains = defaultdict(set)
        for i, v in enumerate(self.vts):
            for t in v['slots']:
                self.contains[t].add(i)
        # observed address points per run
        self.runhs = defaultdict(set)
        for f, lst in self.vptr.items():
            for _, vt, _, _ in lst:
                h = self.vt_at(vt)
                if h:
                    self.runhs[h[0]].add(vt)
        # ELF image + RELA
        self.f = open(elf, 'rb')
        h = self.f.read(64)
        phoff, = struct.unpack_from('<Q', h, 32)
        pes, pn = struct.unpack_from('<HH', h, 54)
        self.f.seek(phoff)
        self.segs, dyn = [], None
        for _ in range(pn):
            t, fl, off, va, pa, fs, ms, al = struct.unpack('<IIQQQQQQ', self.f.read(pes)[:56])
            if t == 1:
                self.segs.append((va, fs, ms, off))
            if t == 2:
                dyn = (off, fs)
        self.rela = {}
        self.f.seek(dyn[0])
        raw = self.f.read(dyn[1])
        tags = dict(struct.unpack_from('<qQ', raw, i) for i in range(0, len(raw) - 15, 16))
        b = self.read(tags[7], tags[8])
        for off, info, add in struct.iter_unpack('<QQq', b[:len(b) // 24 * 24]):
            if (info & 0xffffffff) == 8:
                self.rela[off] = add
        self.addr_taken = set(self.rela.values())
        for lst in self.field.values():
            self.addr_taken.update(t for t, _ in lst)
        for lst in self.gstore.values():
            self.addr_taken.update(lst)
        self.gw = defaultdict(list)
        gp = d / 'gwriters.tsv'
        if gp.exists():
            for line in gp.read_text().splitlines():
                g, site, reg = line.split('\t')
                self.gw[int(g, 16)].append((int(site, 16), reg))
        self.gwriters = defaultdict(set)
        for v in self.sites.values():
            if v.get('recv_global') and v.get('recv_writers'):
                self.gwriters[int(v['recv_global'], 16)].update(v['recv_writers'])
        self.md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        self.md.detail = True
        self._dec = {}
        self._idx = {}
        self._memo = {}
        self.diag = {}
        self.work = 1 << 30

    # ---- memory
    def read(self, va, n):
        for v, fs, ms, off in self.segs:
            if v <= va < v + ms:
                k = min(n, v + ms - va)
                fk = max(0, min(k, v + fs - va))
                self.f.seek(off + va - v)
                return self.f.read(fk) + b'\0' * (k - fk)
        return b''

    def q(self, va):
        if va in self.rela:
            return self.rela[va]
        b = self.read(va, 8)
        return struct.unpack('<Q', b)[0] if len(b) == 8 else None

    def func_of(self, va):
        i = bisect.bisect_right(self.fstart, va) - 1
        if i >= 0 and va < self.fend[self.fstart[i]]:
            return self.fstart[i]
        return None

    def vt_at(self, addr):
        i = bisect.bisect_right(self.vt_keys, addr) - 1
        if i >= 0:
            v = self.vts[self.vt_by_start[i][1]]
            if v['start'] <= addr < v['start'] + 8 * len(v['slots']):
                return self.vt_by_start[i][1], (addr - v['start']) // 8
        return None

    def slot_target(self, vptr, idx):
        h = self.vt_at(vptr)
        if h and h[1] + idx < len(self.vts[h[0]]['slots']):
            return self.vts[h[0]]['slots'][h[1] + idx]
        return None

    # ---- decode
    def insns(self, f):
        if f in self._dec:
            return self._dec[f]
        end = self.fend.get(f, f + 4)
        code = self.read(f, min(end - f, 1 << 20))
        out = []
        for i in self.md.disasm(code, f):
            n = Ins()
            n.addr, n.size, n.mn = i.address, i.size, i.mnemonic
            ops = []
            for o in i.operands:
                if o.type == X.X86_OP_REG:
                    ops.append(('r', CANON.get(i.reg_name(o.reg), i.reg_name(o.reg)), o.size))
                elif o.type == X.X86_OP_IMM:
                    ops.append(('i', o.imm, o.size))
                else:
                    m = o.mem
                    base = i.reg_name(m.base) if m.base else None
                    idx = CANON.get(i.reg_name(m.index), i.reg_name(m.index)) if m.index else None
                    if base == 'rip':
                        ops.append(('a', i.address + i.size + m.disp, o.size))
                    else:
                        ops.append(('m', CANON.get(base, base), idx, m.scale, m.disp, o.size))
            n.ops = ops
            try:
                n.wr = {CANON.get(i.reg_name(r), i.reg_name(r)) for r in i.regs_access()[1]}
            except Exception:
                n.wr = set()
            out.append(n)
        self._dec[f] = out
        self._idx[f] = {n.addr: k for k, n in enumerate(out)}
        if len(self._dec) > 4000:
            for k in list(self._dec)[:1500]:
                self._dec.pop(k, None)
                self._idx.pop(k, None)
        return out

    def index(self, f, addr):
        self.insns(f)
        return self._idx[f].get(addr)

    # ---- value origin (backward, linear)
    def origin(self, f, at, reg, depth=0, off=0):
        """origin of `reg` just before the instruction at `at`; returns hashable tuple."""
        key = ('o', f, at, reg, off)
        if key in self._memo:
            return self._memo[key]
        if self.work <= 0:
            return ('unk', 'budget')
        self._memo[key] = ('unk', 'cycle')
        r = self._origin(f, at, reg, depth, off)
        if 'cycle' in repr(r) or 'budget' in repr(r):
            self._memo.pop(key, None)
        else:
            self._memo[key] = r
        return r

    def _wrap(self, o, off):
        if not off:
            return o
        if o[0] in ('unk', 'imm') and o[0] == 'unk':
            return o
        if o[0] == 'imm':
            return ('imm', o[1] + off)
        if o[0] == 'addr':
            return ('addr', o[1] + off)
        return ('add', o, off)

    def jumps_to(self, f):
        """target addr -> [instruction indices of direct jmp/jcc in f that land there]"""
        key = ('jt', f)
        if key not in self._memo:
            m = defaultdict(list)
            for k, i in enumerate(self.insns(f)):
                if i.mn.startswith('j') and i.ops and i.ops[0][0] == 'i':
                    m[i.ops[0][1]].append(k)
            self._memo[key] = m
        return self._memo[key]

    def _origin(self, f, at, reg, depth, off):
        k = self.index(f, at)
        if k is None or depth > 12:
            return ('unk', 'noidx')
        res = self._scan(f, k, reg, off, depth, set(), [400])
        res = list(dict.fromkeys(res)) or [('unk', 'blk')]
        known = [x for x in res if x[0] != 'unk']
        if len(res) == 1:
            return res[0]
        if known and len(known) == len(res):
            return ('set', tuple(known[:8]))
        if known:
            return ('set', tuple(known[:8]) + (('unk', 'partial'),))
        return res[0] if res else ('unk', 'none')

    def _scan(self, f, k, r, off, depth, seen, budget):
        """origins of r just before ins[k], following jump predecessors (list)"""
        ins = self.insns(f)
        jt = self.jumps_to(f)
        j = k - 1
        out = []
        while True:
            # fork at a jump-target boundary: ins[j+1] reached by jumps as well as by fall-through
            nxt = ins[j + 1]
            srcs = jt.get(nxt.addr)
            if srcs and (r, off, nxt.addr) not in seen:
                seen.add((r, off, nxt.addr))
                for s in srcs[:6]:
                    if budget[0] <= 0:
                        out.append(('unk', 'budget'))
                        break
                    budget[0] -= 1
                    out += self._scan(f, s, r, off, depth, seen, budget)
                if len(srcs) > 6:
                    out.append(('unk', 'preds'))
            elif srcs:
                # already explored this merge point for this state: loop back-edge
                pass
            if j < 0:
                if r in ARGREGS:
                    out.append(self._wrap(('arg', ARGREGS.index(r)), off))
                else:
                    out.append(('unk', 'entry'))
                return out
            i = ins[j]
            budget[0] -= 1
            self.work -= 1
            if budget[0] <= 0 or self.work <= 0:
                out.append(('unk', 'budget'))
                return out
            if i.mn in UNC:
                # block entered only through jump predecessors (already forked above) or EH tables / dead code
                return out
            op = i.ops
            if i.mn == 'call':
                if r in VOLATILE:
                    if r == 'rax':
                        tgt = op[0][1] if op and op[0][0] == 'i' else None
                        out.append(self._wrap(('ret', i.addr, tgt), off))
                    else:
                        out.append(('unk', 'clob'))
                    return out
                j -= 1
                continue
            if r in i.wr:
                mn = i.mn
                if mn in ('mov', 'movabs') and len(op) == 2 and op[0][0] == 'r' and op[0][1] == r:
                    s = op[1]
                    if s[0] == 'r':
                        r = s[1]
                        j -= 1
                        continue
                    if s[0] == 'i':
                        out.append(self._wrap(('imm', s[1]), off))
                        return out
                    if s[0] == 'a':
                        out.append(self._wrap(('gld', s[1]), off))
                        return out
                    if s[0] == 'm':
                        _, b, idx, sc, disp, sz = s
                        if idx is not None or b is None or sz != 8 or op[0][2] != 8:
                            out.append(('unk', 'idx'))
                            return out
                        if b in STACK:
                            out.append(self._wrap(self._slot(f, i.addr, b, disp, depth), off))
                        else:
                            out.append(self._wrap(('ld', self.origin(f, i.addr, b, depth + 1), disp), off))
                        return out
                if mn == 'lea' and len(op) == 2 and op[0][1] == r:
                    s = op[1]
                    if s[0] == 'a':
                        out.append(self._wrap(('addr', s[1]), off))
                        return out
                    if s[0] == 'm' and s[2] is None and s[1] is not None:
                        if s[1] in STACK:
                            out.append(self._wrap(('stk', s[1], s[4]), off))
                            return out
                        r, off = s[1], off + s[4]
                        j -= 1
                        continue
                    out.append(('unk', 'lea-idx'))
                    return out
                if mn == 'xor' and len(op) == 2 and op[0] == op[1]:
                    out.append(self._wrap(('imm', 0), off))
                    return out
                if mn in ('add', 'sub') and len(op) == 2 and op[1][0] == 'i' and op[0][1] == r:
                    off += op[1][1] if mn == 'add' else -op[1][1]
                    j -= 1
                    continue
                out.append(('unk', 'wr:' + mn))
                return out
            j -= 1

    def _slot(self, f, at, base, disp, depth):
        ins = self.insns(f)
        vals = []
        for i in ins:
            if i.addr >= at:
                break
            if i.mn in ('mov', 'movabs') and len(i.ops) == 2 and i.ops[0][0] == 'm' and i.ops[0][1] == base \
                    and i.ops[0][2] is None and i.ops[0][4] == disp and i.ops[0][5] == 8:
                s = i.ops[1]
                if s[0] == 'r':
                    vals.append(self.origin(f, i.addr, s[1], depth + 1))
                elif s[0] == 'i':
                    vals.append(('imm', s[1]))
        vals = [v for v in vals if v[0] != 'unk'] or vals
        uniq = list(dict.fromkeys(vals))
        if not uniq:
            return ('unk', 'slot-empty')
        if len(uniq) == 1:
            return uniq[0]
        return ('set', tuple(uniq[:6]))

    # ---- callers
    def callsites(self, c, f):
        """direct call/jmp sites inside function c that target f"""
        out = []
        for i in self.insns(c):
            if i.mn in ('call', 'jmp') and i.ops and i.ops[0][0] == 'i' and i.ops[0][1] == f:
                out.append(i.addr)
        return out

    def arg_sites(self, f, cap=300):
        key = ('cs', f)
        if key in self._memo:
            return self._memo[key]
        cs = sorted(self.in_e.get(f, ()))
        res = []
        if len(cs) <= cap and f not in self.contains and f not in self.addr_taken:
            for c in cs:
                if c == f:
                    continue
                for a in self.callsites(c, f):
                    res.append((c, a))
        else:
            res = None  # too many callers or address-taken: unconstrained
        self._memo[key] = res
        return res


# ------------------------------------------------------------------ resolvers
class Resolver:
    def __init__(self, P):
        self.P = P

    # -- function pointer values -------------------------------------------------
    def fnvals(self, f, at, o, depth=0):
        """-> (set of function VAs, complete) for origin `o` evaluated in function f at address `at`"""
        P = self.P
        if depth > 3 or o is None:
            return set(), False
        t = o[0]
        if t == 'addr':
            return ({o[1]}, True) if o[1] in P.fset else (set(), False)
        if t == 'gld':
            s = set()
            q = P.q(o[1])
            if q and q in P.fset:
                s.add(q)
            for x in P.gstore.get(o[1], ()):
                if x in P.fset:
                    s.add(x)
            if not s:
                for site, reg in P.gw.get(o[1], ())[:12]:
                    wf = P.func_of(site)
                    if wf is None or P.index(wf, site) is None:
                        continue
                    x, y = self.fnvals(wf, site, P.origin(wf, site, reg), depth + 1)
                    s |= x
            return s, bool(s)
        if t == 'set':
            tot, ok = set(), True
            for u in o[1]:
                a, b = self.fnvals(f, at, u, depth)
                tot |= a
                ok = ok and b
            return tot, ok
        if t == 'arg':
            sites = P.arg_sites(f)
            if not sites:
                return set(), False
            tot, ok = set(), True
            for c, a in sites:
                oo = P.origin(c, a, ARGREGS[o[1]])
                x, y = self.fnvals(c, a, oo, depth + 1)
                tot |= x
                ok = ok and y
            return tot, ok
        if t == 'ld':
            return self.fieldfn(f, at, o[1], o[2], depth)
        return set(), False

    def fieldfn(self, f, at, base, d, depth):
        P = self.P
        t = base[0]
        if depth > 3:
            return set(), False
        if t == 'set':
            tot, ok = set(), True
            for u in base[1]:
                x, y = self.fieldfn(f, at, u, d, depth)
                tot |= x
                ok = ok and y
            return tot, ok and bool(tot)
        if t == 'addr':
            q = P.q(base[1] + d)
            return ({q}, True) if q in P.fset else (set(), False)
        if t == 'stk':
            s, ok = set(), True
            for i in P.insns(f):
                if i.addr >= at:
                    break
                if i.mn == 'mov' and len(i.ops) == 2 and i.ops[0][0] == 'm' and i.ops[0][1] == base[1] \
                        and i.ops[0][2] is None and i.ops[0][4] == base[2] + d:
                    x, y = self.fnvals(f, i.addr, P.origin(f, i.addr, i.ops[1][1]) if i.ops[1][0] == 'r'
                                       else ('unk',), depth + 1)
                    s |= x
                    ok = ok and y
            return s, ok and bool(s)
        if t == 'arg':
            sites = P.arg_sites(f)
            if not sites:
                return set(), False
            tot, ok = set(), True
            for c, a in sites:
                oo = P.origin(c, a, ARGREGS[base[1]])
                x, y = self.fieldfn(c, a, oo, d, depth + 1)
                tot |= x
                ok = ok and y
            return tot, ok and bool(tot)
        return set(), False

    # -- receiver classes ---------------------------------------------------------
    def ctor_classes(self, x, voff, depth=0):
        """vptr values at sub-object voff that function x (a ctor or ctor wrapper) leaves behind"""
        P = self.P
        key = ('cc', x, voff)
        if key in P._memo:
            return P._memo[key]
        P._memo[key] = set()
        own = [e for e in P.vptr.get(x, ()) if e[3] == voff]
        res = set()
        if own:
            # last store per base register wins (base ctor first, derived last)
            last = {}
            for site, vt, reg, sd in sorted(own):
                last[reg] = vt
            res = set(last.values())
        elif depth < 3:
            for c in P.out_e.get(x, ()):
                if c in P.vptr:
                    res |= self.ctor_classes(c, voff, depth + 1)
        P._memo[key] = res
        return res

    def field_classes(self, vp, d, voff, depth):
        """classes stored into [this+d] (subobject voff) by the ctors / methods of class `vp`"""
        P = self.P
        key = ('fc', vp, d, voff)
        if key in P._memo:
            return P._memo[key]
        P._memo[key] = (set(), False)
        h = P.vt_at(vp)
        res, ok = set(), True
        if h:
            v = P.vts[h[0]]
            fns = list(dict.fromkeys(list(v['ctors']) + [t for t in v['slots'] if t in P.fset]))[:80]
            for w in fns:
                if P.fend.get(w, 0) - w > 0x6000:
                    continue
                for i in P.insns(w):
                    if i.mn == 'mov' and len(i.ops) == 2 and i.ops[0][0] == 'm' and i.ops[0][2] is None and \
                            i.ops[0][4] == d and i.ops[0][5] == 8 and i.ops[1][0] == 'r' and i.ops[0][1] not in STACK:
                        if P.origin(w, i.addr, i.ops[0][1]) != ('arg', 0):
                            continue
                        P.work = max(P.work, 20000)
                        x, y, m = self.classes(w, i.addr, P.origin(w, i.addr, i.ops[1][1]), voff, depth)
                        res |= x
                        ok = ok and y
        P._memo[key] = (res, bool(res) and ok)
        return P._memo[key]

    def obj_events(self, f, at, obj, voff):
        """(addr, vptr) events in f before `at` that put a vptr at obj+voff: inline stores and ctor calls on obj"""
        P = self.P
        ev = []
        for i in P.insns(f):
            if i.addr >= at:
                break
            if i.mn == 'mov' and len(i.ops) == 2 and i.ops[0][0] == 'm' and i.ops[0][2] is None \
                    and i.ops[1][0] == 'r' and (i.ops[0][4] == voff or obj[0] == 'stk'):
                b = i.ops[0][1]
                if obj[0] == 'stk':
                    if b == obj[1] and i.ops[0][4] == obj[2] + voff:
                        vo = P.origin(f, i.addr, i.ops[1][1])
                        if vo[0] == 'addr' and P.vt_at(vo[1]):
                            ev.append((i.addr, vo[1]))
            if i.mn == 'call' and i.ops and i.ops[0][0] == 'i' and i.ops[0][1] in P.fset:
                tgt = i.ops[0][1]
                if tgt in P.vptr or any(c in P.vptr for c in P.out_e.get(tgt, ())):
                    if P.origin(f, i.addr, 'rdi') == obj:
                        for vt in self.ctor_classes(tgt, voff):
                            ev.append((i.addr, vt))
        # inline vptr stores through registers: use facts (reg based) matched by origin
        for site, vt, reg, sd in P.vptr.get(f, ()):
            if site < at and sd == voff and obj[0] != 'stk':
                k = P.index(f, site)
                if k is None:
                    continue
                i = P.insns(f)[k]
                if i.ops and i.ops[0][0] == 'm' and i.ops[0][1]:
                    if P.origin(f, site, i.ops[0][1]) == obj:
                        ev.append((site, vt))
        return ev

    def classes(self, f, at, o, voff, depth=0):
        """-> (set of vptr values, complete, method) for the object origin `o` seen in f at `at`"""
        P = self.P
        if depth > 3 or o is None:
            return set(), False, ''
        t = o[0]
        if t == 'addr':
            q = P.q(o[1] + voff)
            if q and P.vt_at(q):
                return {q}, True, 'rcv-static'
            return set(), False, ''
        if t in ('stk', 'ret') or (t == 'arg' and depth == 0 and False):
            ev = self.obj_events(f, at, o, voff)
            if ev:
                ev.sort()
                return {ev[-1][1]}, True, 'rcv-local-ctor'
            if t == 'ret':
                tgt = o[2]
                if tgt in P.fset and depth < 3:
                    # factory: classes of rax at the callee's returns
                    s, ok = set(), True
                    for i in P.insns(tgt):
                        if i.mn == 'ret':
                            x, y, m = self.classes(tgt, i.addr, P.origin(tgt, i.addr, 'rax'), voff, depth + 1)
                            s |= x
                            ok = ok and y
                    if s:
                        return s, ok, 'rcv-factory-ret'
            return set(), False, ''
        if t == 'ld':
            bc, bok, bm = self.classes(f, at, o[1], 0, depth + 1)
            if not bc or len(bc) > 6:
                return set(), False, ''
            cl, ok = set(), True
            for vp in bc:
                x, y = self.field_classes(vp, o[2], voff, depth + 1)
                cl |= x
                ok = ok and y
            return cl, bool(cl) and ok and bok, 'rcv-field-type'
        if t == 'gld':
            cl, ok = set(), True
            for site, reg in P.gw.get(o[1], ())[:12]:
                wf = P.func_of(site)
                if wf is None or P.index(wf, site) is None:
                    continue
                oo = P.origin(wf, site, reg)
                x, y, m = self.classes(wf, P.fend[wf], oo, voff, depth + 1)
                cl |= x
                ok = ok and y
            if cl:
                return cl, ok, 'rcv-global-writer'
            ws = P.gwriters.get(o[1])
            if not ws:
                return set(), False, ''
            for w in ws:
                cl |= self.ctor_classes(w, voff)
            return cl, False, 'rcv-global-writer'
        if t == 'set':
            tot, ok, m = set(), True, ''
            for u in o[1]:
                a, b, mm = self.classes(f, at, u, voff, depth)
                tot |= a
                ok = ok and b
                m = m or mm
            return tot, ok and bool(tot), m
        if t == 'arg':
            if o[1] == 0:
                ev = [vt for site, vt, reg, sd in P.vptr.get(f, ()) if sd == voff and site < at and
                      P.index(f, site) is not None and P.insns(f)[P.index(f, site)].ops and
                      P.insns(f)[P.index(f, site)].ops[0][0] == 'm' and
                      P.origin(f, site, P.insns(f)[P.index(f, site)].ops[0][1]) == ('arg', 0)]
                if ev:
                    return {ev[-1]} if len(ev) == 1 else {sorted([(s, v) for s, v, r, d in P.vptr[f]
                                                                   if v in ev])[-1][1]}, True, 'rcv-this-ctor'
                runs = P.contains.get(f)
                if runs:
                    s = set()
                    for ri in runs:
                        s |= P.runhs.get(ri) or {P.vts[ri]['start']}
                    return s, True, 'rcv-this-vtable'
            sites = P.arg_sites(f)
            if not sites:
                return set(), False, ''
            tot, ok = set(), True
            for c, a in sites:
                oo = P.origin(c, a, ARGREGS[o[1]])
                x, y, m = self.classes(c, a, oo, voff, depth + 1)
                tot |= x
                ok = ok and y
            return tot, ok and bool(tot), 'rcv-arg-callers'
        return set(), False, ''


# ------------------------------------------------------------------ per-site driver
def classify_jmp(P, f, at):
    """'jmp-intra' if `jmp reg` is a jump-table dispatch with in-function targets, else None"""
    ins = P.insns(f)
    k = P.index(f, at)
    if k is None:
        return None, ''
    win = ins[max(0, k - 14):k]
    # pattern: lea rT,[rip+tbl] ; movsxd rX,[rT+idx*4] ; add rX,rT ; jmp rX
    tbl = None
    for i in win:
        if i.mn == 'lea' and len(i.ops) == 2 and i.ops[1][0] == 'a':
            tbl = i.ops[1][1]
    rel = [i for i in win if i.mn == 'movsxd' and len(i.ops) == 2 and i.ops[1][0] == 'm' and i.ops[1][3] == 4]
    if tbl is not None and rel:
        end = P.fend.get(f, 0)
        n_in = n = 0
        for e in range(64):
            b = P.read(tbl + 4 * e, 4)
            if len(b) < 4:
                break
            v = struct.unpack('<i', b)[0]
            t = tbl + v
            n += 1
            if f <= t < end:
                n_in += 1
            else:
                break
        if n_in >= 2:
            return 'jmp-intra', 'rel32 table @%X, %d in-function entries' % (tbl, n_in)
    # compiler switch idiom with the table base kept in a register: movsxd rX,[rT+rI*4] ; add rX,rT ; jmp rX
    if len(win) >= 2 and ins[k].ops and ins[k].ops[0][0] == 'r':
        a1, a2 = win[-1], win[-2]
        if a1.mn == 'add' and len(a1.ops) == 2 and a1.ops[0][0] == 'r' and a1.ops[1][0] == 'r' \
                and a2.mn == 'movsxd' and len(a2.ops) == 2 and a2.ops[1][0] == 'm' and a2.ops[1][3] == 4 \
                and a2.ops[1][1] == a1.ops[1][1] and a1.ops[0][1] == ins[k].ops[0][1]:
            return 'jmp-intra', 'switch idiom (movsxd/add/jmp), table base in register'
    # absolute table: jmp [reg*8+tbl]
    jm = ins[k]
    if jm.ops and jm.ops[0][0] == 'm' and jm.ops[0][2] is not None and jm.ops[0][3] == 8:
        tb = jm.ops[0][4]
        ent = [P.q(tb + 8 * e) for e in range(32)]
        inside = [x for x in ent if x and f <= x < P.fend.get(f, 0)]
        if len(inside) >= 2:
            return 'jmp-table-abs', 'abs table @%X, %d in-function entries' % (tb, len(inside))
    return None, ''


def shape(o):
    if o[0] == 'ld':
        return 'ld(%s)' % shape(o[1])
    if o[0] == 'add':
        return 'add(%s)' % shape(o[1])
    if o[0] == 'unk':
        return 'unk:' + str(o[1])
    if o[0] == 'set':
        return 'set[' + ','.join(sorted({shape(x) for x in o[1]})) + ']'
    if o[0] == 'ret':
        return 'ret' + ('D' if o[2] else 'I')
    return o[0]


def landing_pad(P, f, at):
    ins = P.insns(f)
    k = P.index(f, at)
    jt = P.jumps_to(f)
    j = k
    while j > 0 and ins[j - 1].mn not in UNC:
        if ins[j].addr in jt:
            return False
        j -= 1
    return ins[j].addr not in jt and j > 0


def has_fallthrough_entry(P, f, at):
    ins = P.insns(f)
    k = P.index(f, at)
    return not (k and ins[k - 1].mn in UNC)


def refine_site(P, R, sid):
    P.work = 40000
    d = P.sites[sid]
    f = int(d['func'], 16)
    at = int(sid, 16)
    k = P.index(f, at)
    if k is None:
        return None
    i = P.insns(f)[k]
    if i.mn == 'jmp' and i.ops and i.ops[0][0] in ('r', 'm'):
        m, why = classify_jmp(P, f, at)
        if m:
            return set(), m, 'high', why
    if not i.ops or i.ops[0][0] not in ('r', 'm', 'a'):
        return None
    o0 = i.ops[0]
    sbo = False
    if i.mn == 'call' and o0[0] == 'r' and k >= 2:
        p1, p2 = P.insns(f)[k - 1], P.insns(f)[k - 2]
        sbo = (p1.mn == 'and' and len(p1.ops) == 2 and p1.ops[0] == ('r', 'rdi', 8) and p1.ops[1][0] == 'i'
               and p1.ops[1][1] in (-16, 0xfffffffffffffff0))
    if o0[0] == 'r':
        T = P.origin(f, at, o0[1])
    elif o0[0] == 'a':
        T = ('gld', o0[1])
    else:
        _, b, idx, sc, disp, sz = o0
        if idx is not None or b is None:
            return None
        if b in STACK:
            T = P._slot(f, at, b, disp, 0)
        else:
            T = ('ld', P.origin(f, at, b), disp)
    # vtable dispatch?
    if T[0] == 'ld' and T[1][0] == 'ld' and T[2] % 8 == 0 and 0 <= T[2] < 0x1000:
        recv, voff, slot = T[1][1], T[1][2], T[2]
        cl, ok, m = R.classes(f, at, recv, voff)
        if cl:
            c = {P.slot_target(v, slot // 8) for v in cl}
            c.discard(None)
            if c:
                conf = 'high' if ok and m in ('rcv-static', 'rcv-local-ctor', 'rcv-this-ctor') else \
                    'medium' if ok else 'low'
                return c, m, conf, ''
    if sbo:
        P.diag[sid] = 'sbo-callable'
    else:
        P.diag[sid] = ('vslot:' if (T[0] == 'ld' and T[1][0] == 'ld') else '') + shape(T)
    if sbo:
        return None
    vals, ok = R.fnvals(f, at, T)
    if vals:
        kind = {'arg': 'arg-fnptr', 'ld': 'arg-field-fnptr', 'set': 'arg-fnptr', 'gld': 'global-fnptr',
                'addr': 'const'}.get(T[0], 'fnptr')
        return vals, kind, 'medium' if ok else 'low', ''
    if T[0] == 'unk' and T[1] == 'blk' and landing_pad(P, f, at):
        return set(), 'eh-landing-pad', 'low', 'block entered only via EH tables (no jump/fall-through pred)'
    return None


BUCKETS = [
    ('sbo-callable', 'type-erased small-buffer callable: call [obj+k](aligned obj+0xf) - field fnptr, destroy/invoke thunk'),
    ('idx', 'receiver loaded from an indexed array (type-id / handle registry): dynamic'),
    ('gld', 'receiver or pointer is a global singleton whose writer chain is not statically typed'),
    ('arg', 'receiver is an argument; callers pass values that are themselves open (needs deeper flow)'),
    ('ret', 'receiver is a call result (factory/getter) not typed'),
    ('stk', 'stack object/struct built without a recognised ctor or fn store'),
    ('budget', 'back-scan budget exhausted (huge function)'),
]


def bucket(note):
    if not note:
        return 'unresolved'
    for k, _ in BUCKETS:
        if k in note:
            return k
    return 'other'


def main():
    import indirect_candidates as ic
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--census-dir', type=Path, default=REPO / 'target/census')
    ap.add_argument('--only', default='', help='comma list of sites (debug)')
    a = ap.parse_args()
    cd = a.census_dir
    facts, rows, prod, Pm, out = ic.build(cd, cd / 'cha')
    prog = Prog(cd / 'cha')
    res = Resolver(prog)
    byid = {r['site']: r for r in out}
    tsv = list(csv.DictReader(open(cd / 'indirect-candidates.tsv', encoding='utf8'), delimiter='\t'))
    cols = list(tsv[0].keys())
    for c in ('refined_n', 'refined_candidates', 'refined_method', 'refined_conf', 'refined_producers', 'refined_note'):
        if c in cols:
            cols.remove(c)
    cols += ['refined_n', 'refined_candidates', 'refined_method', 'refined_conf', 'refined_producers', 'refined_note']
    todo = [r for r in tsv if int(r['n_candidates']) > 4 or int(r['n_raw']) == 0]
    only = set(filter(None, a.only.split(',')))
    nres = Counter()
    refined = {}
    for n, r in enumerate(todo):
        if only and r['site'] not in only:
            continue
        try:
            x = refine_site(prog, res, r['site'])
        except Exception as e:  # keep the run alive, record the failure
            x = None
            prog.diag[r['site']] = 'EXC ' + repr(e)[:60]
        refined[r['site']] = x
        nres[x[1] if x else 'none'] += 1
        if n % 3000 == 0:
            print(n, len(todo), flush=True)
    bm = {}
    for r in tsv:
        site = r['site']
        x = refined.get(site)
        if x is None:
            note = prog.diag.get(site, '') if site in refined else ''
            if site in refined:
                r.update(refined_n=r['n_candidates'], refined_candidates=r['candidates'], refined_method='open',
                         refined_conf='none', refined_producers=r['n_producers'], refined_note=bucket(note) + ':' + note)
            else:
                r.update(refined_n=r['n_candidates'], refined_candidates=r['candidates'],
                         refined_method=r['method'], refined_conf=r['confidence'], refined_producers=r['n_producers'],
                         refined_note='')
            continue
        cs, m, conf, why = x
        keep = sorted(c for c in cs if Pm.get(c))
        mask = 0
        for c in keep:
            mask |= Pm[c]
        if conf == 'low':
            tag = 'hint-low'
        elif m in ('jmp-intra', 'jmp-table-abs'):
            tag = 'dropped-intra-function'
        elif m == 'eh-landing-pad':
            tag = 'dropped-eh-landing-pad'
        elif not keep:
            tag = 'pruned-no-producer'
        else:
            tag = m
        if tag == 'hint-low':
            why = 'UNPROVEN (partial: some caller/path unresolved) ' + why
        r.update(refined_n=len(keep), refined_candidates=';'.join(hx(c) for c in keep[:40]) +
                 (';+%d' % (len(keep) - 40) if len(keep) > 40 else ''),
                 refined_method=tag if tag != m else m, refined_conf=conf, refined_producers=bin(mask).count('1'),
                 refined_note=('raw=%d ' % len(cs)) + why + (' via ' + m if tag != m else ''))
    # observed targets from earlier boots (observed_indirect.tsv, retail.exe only; ELF VA) are ground truth
    obsf = cd / 'observed_indirect.tsv'
    if obsf.exists():
        ob = defaultdict(set)
        for o in csv.DictReader(open(obsf, encoding='utf8'), delimiter='\t'):
            try:
                ob[o['site'].upper().zfill(8)].add(int(o['target'], 16))
            except ValueError:
                pass
        byt = {r['site']: r for r in tsv}
        for site, tg in ob.items():
            r = byt.get(site)
            if not r or r['refined_method'] in ('dropped-intra-function',):
                continue
            tg = sorted(t for t in tg if t in prog.fset)
            if tg and (int(r['n_candidates']) > 4 or int(r['n_raw']) == 0):
                r.update(refined_n=len(tg), refined_candidates=';'.join(hx(t) for t in tg), refined_method='observed',
                         refined_conf='high', refined_producers=r['n_producers'],
                         refined_note='observed in an earlier boot (observed_indirect.tsv); other targets may exist')
    with open(cd / 'indirect-candidates.tsv', 'w', encoding='utf8', newline='') as fh:
        w = csv.DictWriter(fh, fieldnames=cols, delimiter='\t', lineterminator='\n', extrasaction='ignore')
        w.writeheader()
        w.writerows(tsv)
    print(json.dumps(nres))


if __name__ == '__main__':
    main()
