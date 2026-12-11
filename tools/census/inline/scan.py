#!/usr/bin/env python3
"""Prototype scanner for the inlined console-code families of the PS5 retail title.

READ-ONLY.  Reproduces copies.tsv / residual.tsv from:
  - the ELF   (D:/SkylineVice/_decomp/ps5-retail/eboot.elf)           -> instructions, CFG
  - site-func (target/rdecomp/site-func.tsv)                           -> import call sites + function ranges
  - funcs.tsv (function ranges from pseudoc headers; rebuilt by --rebuild-funcs)
  - cutcensus (target/cutcensus.tsv)                                   -> already-patched sites
Matching is on decoded instructions (mnemonic, operand kind, displacement), never on raw bytes,
except the F5 pre-filter (E8 rel32 to the fixed address 0x23F890, which is invariant by definition).

Run:  py -3.12 -I scan.py            (writes copies.tsv, residual.tsv, scan.log next to this file)
"""
import sys, os, re, csv, struct, bisect, collections, json
HERE = os.path.dirname(os.path.abspath(__file__))
import capstone
from capstone.x86 import X86_OP_REG, X86_OP_IMM, X86_OP_MEM

ELF = r'D:/SkylineVice/_decomp/ps5-retail/eboot.elf'
SITEFUNC = r'D:/SkylineVice/target/rdecomp/site-func.tsv'
CUTCENSUS = r'D:/SkylineVice/target/cutcensus.tsv'
PSEUDOC = r'D:/SkylineVice/target/pseudoc'
FUNCS = os.path.join(HERE, 'funcs.tsv')

# ----------------------------------------------------------------------------- ELF
class Elf:
    def __init__(s, path=ELF):
        s.f = open(path, 'rb'); h = s.f.read(64)
        phoff, = struct.unpack_from('<Q', h, 32); phentsize, phnum = struct.unpack_from('<HH', h, 54)
        s.segs = []
        for i in range(phnum):
            s.f.seek(phoff + i * phentsize); p = s.f.read(phentsize)
            t, fl, off, va, pa, fs, ms, al = struct.unpack('<IIQQQQQQ', p)
            if t == 1: s.segs.append((va, fs, off, ms, fl))
        s.md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64); s.md.detail = True
    def read(s, va, n):
        for v, fs, off, ms, fl in s.segs:
            if v <= va < v + fs:
                s.f.seek(off + va - v); return s.f.read(min(n, v + fs - va))
        return b''
    def dis(s, va, n): return list(s.md.disasm(s.read(va, n), va))
E = Elf()

# ----------------------------------------------------------------------------- registers
_CANON = {}
for r64, subs in {
    'rax': 'eax ax al ah', 'rbx': 'ebx bx bl bh', 'rcx': 'ecx cx cl ch', 'rdx': 'edx dx dl dh',
    'rsi': 'esi si sil', 'rdi': 'edi di dil', 'rbp': 'ebp bp bpl', 'rsp': 'esp sp spl'}.items():
    _CANON[r64] = r64
    for x in subs.split(): _CANON[x] = r64
for n in range(8, 16):
    for suf in ('', 'd', 'w', 'b'): _CANON['r%d%s' % (n, suf)] = 'r%d' % n
def canon(name):
    if name in _CANON: return _CANON[name]
    if name.startswith(('xmm', 'ymm', 'zmm')): return 'vec'
    return None
CALLEE_SAVED = {'rbx', 'rbp', 'r12', 'r13', 'r14', 'r15'}

def regs_rw(i):
    try: rd, wr = i.regs_access()
    except Exception: return set(), set()
    R = {canon(i.reg_name(x)) for x in rd}; W = {canon(i.reg_name(x)) for x in wr}
    R.discard(None); W.discard(None); R.discard('vec'); W.discard('vec')
    return R, W

# ----------------------------------------------------------------------------- data
def load_sites():
    out = []
    for r in csv.DictReader(open(SITEFUNC), delimiter='\t'):
        r['site'] = int(r['site'], 16); r['func'] = int(r['func'], 16); r['func_end'] = int(r['func_end'], 16)
        r['imp'] = r['import'].replace('sceAgc', '').replace('sceVideoOut', 'VO_').split(' ')[0]
        out.append(r)
    return out

def rebuild_funcs():
    rx = re.compile(r'// function ([0-9A-F]+)\.\.([0-9A-F]+)\s*(.*)'); n = 0
    with open(FUNCS, 'w') as out:
        for d in sorted(x for x in os.listdir(PSEUDOC) if os.path.isdir(os.path.join(PSEUDOC, x))):
            for fn in os.listdir(os.path.join(PSEUDOC, d)):
                with open(os.path.join(PSEUDOC, d, fn), 'r', errors='replace') as f: l = f.readline()
                m = rx.match(l)
                if m: out.write('%s\t%s\t%s\n' % (m.group(1), m.group(2), m.group(3).strip())); n += 1
    return n

def load_funcs():
    if not os.path.exists(FUNCS): rebuild_funcs()
    fl = []
    for l in open(FUNCS):
        a, b, n = l.rstrip('\n').split('\t'); fl.append((int(a, 16), int(b, 16), n))
    fl.sort(); return fl

def load_cut():
    rows = []
    for l in open(CUTCENSUS):
        p = l.rstrip('\r\n').split('\t')
        if len(p) >= 4: rows.append((int(p[0], 16), p[1], p[2], p[3]))
    rows.sort(); return rows

# ----------------------------------------------------------------------------- function / CFG
class Func:
    def __init__(s, start, end):
        s.start, s.end = start, end
        s.ins = E.dis(start, end - start)
        s.byaddr = {i.address: k for k, i in enumerate(s.ins)}
        s._cfg = None; s._idom = None
    def build(s):
        if s._cfg: return s._cfg
        ins = s.ins; n = len(ins); lead = {s.start}
        for k, i in enumerate(ins):
            g = i.groups
            if capstone.CS_GRP_JUMP in g or capstone.CS_GRP_RET in g or i.mnemonic in ('ud2', 'int3'):
                if k + 1 < n: lead.add(ins[k + 1].address)
                if capstone.CS_GRP_JUMP in g and i.operands and i.operands[0].type == X86_OP_IMM:
                    t = i.operands[0].imm
                    if s.start <= t < s.end: lead.add(t)
        L = sorted(a for a in lead if a in s.byaddr)
        blocks = {}
        for bi, a in enumerate(L):
            blocks[a] = (s.byaddr[a], s.byaddr[L[bi + 1]] if bi + 1 < len(L) else n)
        succ = {a: [] for a in blocks}
        for a, (k0, k1) in blocks.items():
            last = ins[k1 - 1]; g = last.groups; nxt = ins[k1].address if k1 < n else None
            if capstone.CS_GRP_RET in g or last.mnemonic in ('ud2', 'int3'): continue
            if capstone.CS_GRP_JUMP in g:
                if last.operands and last.operands[0].type == X86_OP_IMM and last.operands[0].imm in blocks:
                    succ[a].append(last.operands[0].imm)
                if last.mnemonic != 'jmp' and nxt in blocks: succ[a].append(nxt)
            elif nxt in blocks: succ[a].append(nxt)
        pred = {a: [] for a in blocks}
        for a, ss in succ.items():
            for t in ss: pred[t].append(a)
        # block start lookup
        s._bstarts = sorted(blocks)
        s._cfg = (blocks, succ, pred); return s._cfg
    def blk_of(s, addr):
        s.build(); k = bisect.bisect_right(s._bstarts, addr) - 1
        return s._bstarts[k] if k >= 0 else None
    def idom(s):
        if s._idom: return s._idom
        blocks, succ, pred = s.build()
        order = []; seen = {s.start}; st = [(s.start, iter(succ[s.start]))]
        while st:
            a, it = st[-1]
            for t in it:
                if t not in seen: seen.add(t); st.append((t, iter(succ[t]))); break
            else: order.append(a); st.pop()
        rpo = order[::-1]; num = {a: i for i, a in enumerate(rpo)}; idom = {s.start: s.start}
        def inter(a, b):
            while a != b:
                while num[a] > num[b]: a = idom[a]
                while num[b] > num[a]: b = idom[b]
            return a
        ch = True
        while ch:
            ch = False
            for a in rpo[1:]:
                ps = [p for p in pred[a] if p in idom]
                if not ps: continue
                n = ps[0]
                for p in ps[1:]: n = inter(p, n)
                if idom.get(a) != n: idom[a] = n; ch = True
        s._idom = idom; return idom
    def block_ins(s, b):
        k0, k1 = s.build()[0][b]; return s.ins[k0:k1]
    def block_range(s, b):
        k0, k1 = s.build()[0][b]; return s.ins[k0].address, s.ins[k1 - 1].address + s.ins[k1 - 1].size

def mem_of(i):
    for o in i.operands:
        if o.type == X86_OP_MEM: return o
    return None

def fmt_mem_base(m, f=None):
    if m is None: return None
    b = m.mem.base
    return None

_regname = lambda i, r: i.reg_name(r) if r else None

# ----------------------------------------------------------------------------- shared constants (read from code, see families.md)
D_DCB_BASE = 0x12610       # DCB sub-object inside console ctx (75280)
D_ROLL_ZERO = 0x12640      # dword reserved-for-jump = 0 at the start of the close path
D_ROLL_ZERO_OBJ = 0x30     # same field relative to the DCB sub-object (ACB/dcb-object based variant)
D_BYTE_ST = 0x12124        # byte 74020 stored =1 before every 0023F890 call
D_DEFER_CNT = 0x1E690      # deferred-op count (124560)
D_SHADOW_FLAG = 0x1E6A0    # state flag word (124576) bit0 gates CbDispatch
D_RSV_CUR = 0x12628        # top-down reserve cursor (75304)
D_DIRTY = 0x20
MEMCPY_PLT = 0x8F67840
RECORD_BOOKKEEPING = 0x23F890
CLS_FLAG = 0x30005004

ACB6 = {'AcbJump', 'JumpPatchSetTarget_0300', 'CbNopGetSize', 'AcbCondExec', 'AsyncCondExecPatchSetEnd', 'SetNop'}
D_ACB_ZERO = 0x121E0       # ACB sub-object (ctx+0x121C0) analogue of the DCB 0x12640 field
QUEUES = [  # (family, jump import, condexec import, close-path zero-store displacements, six-import set)
    ('F1', 'DcbJump', 'DcbCondExec', (D_ROLL_ZERO, D_ROLL_ZERO_OBJ), None),
    ('F1b', 'AcbJump', 'AcbCondExec', (D_ACB_ZERO,), None)]
ROLL6 = {'DcbJump', 'JumpPatchSetTarget_0300', 'CbNopGetSize', 'DcbCondExec', 'CondExecPatchSetEnd', 'SetNop'}
ROLLALL = ROLL6 | ACB6
DRAWPK = {'DcbDrawIndirect', 'DcbDrawIndexAuto', 'DcbDrawIndex', 'DcbDrawIndexIndirect', 'DcbSetBaseIndirectArgs',
          'DcbSetNumInstances', 'DcbSetIndexBuffer', 'DcbSetIndexCount', 'DcbSetUcRegisterDirect', 'DcbDispatchIndirect',
          'DcbSetIndexSize_0600'}
REF_BODIES = {  # out-of-line reference bodies named in the brief (+ two reference-like helpers)
    0x1399A0: 'DcbOutOfSpaceCallback', 0x13AA30: 'RolloverDcbCommandSegment', 0x11F7180: 'RolloverRendererCommandContext',
    0xAF2A0: 'EmitRetailComputeDispatchStateFlush_AF2A0', 0x2E08E0: 'sub_2E08E0 (flush)', 0x129BB0: 'FlushRetailPendingDrawState',
    0x2EC680: 'BindRetailShaderResourceTables', 0xB4DF0: 'DcbIf_PublishTransientConstantRecord',
    0x90520: 'PublishTransientShaderConstantRecord', 0x23F890: 'RecordResourceAccessBookkeeping',
    0x1299B0: 'EmitShUserDataInlineTail (ref-like)', 0x90C10: 'UploadAndBindTransientBufferViewDcb (ref-like)'}

# ============================================================================= scan state
SITES = load_sites()
FUNCS_L = load_funcs(); FSTARTS = [x[0] for x in FUNCS_L]
IMP = {}            # PLT address -> import name
for r in SITES:
    i = E.dis(r['site'], 8)[0]
    r['plt'] = i.operands[0].imm if i.operands and i.operands[0].type == X86_OP_IMM else None
    if r['plt']: IMP[r['plt']] = r['imp']
SITE_AT = {r['site']: r for r in SITES}
FUNC_NAME = {r['func']: r['func_name'] for r in SITES}
CUT = load_cut(); CUT_ADDRS = [c[0] for c in CUT]
_fcache = {}
def get_func(s, e):
    if (s, e) not in _fcache: _fcache[(s, e)] = Func(s, e)
    return _fcache[(s, e)]
def func_range_of(a):
    # pseudoc headers truncate chunked functions (e.g. RecordBloomPass 629EFB0..629F521 but code continues): extend the
    # end to the next function start (max 1 MiB) so code in later chunks is attributed to the owning function.
    k = bisect.bisect_right(FSTARTS, a) - 1
    if k < 0: return None
    s_, e_, n_ = FUNCS_L[k]
    nxt = FUNCS_L[k + 1][0] if k + 1 < len(FUNCS_L) else e_
    e2 = max(e_, min(nxt - 1, s_ + 0x100000))
    return (s_, e2, n_) if a <= e2 else None

def imp_calls(f):
    """{address: import name} for every call/jmp to an import PLT inside f."""
    out = {}
    for i in f.ins:
        if i.mnemonic in ('call', 'jmp') and i.operands and i.operands[0].type == X86_OP_IMM and i.operands[0].imm in IMP:
            out[i.address] = IMP[i.operands[0].imm]
    return out

COPIES = []    # dict rows
def add_copy(**kw):
    kw.setdefault('notes', ''); kw.setdefault('quality', ''); kw.setdefault('regs', '')
    COPIES.append(kw); return kw

def patched_info(ranges, site_list):
    ag = [s for s in site_list if SITE_AT.get(s) and SITE_AT[s].get('patched_today') == 'yes']
    k0 = bisect.bisect_left(CUT_ADDRS, min(a for a, b in ranges)); k1 = bisect.bisect_right(CUT_ADDRS, max(b for a, b in ranges))
    cr = []
    for c in CUT[k0:k1]:
        if any(a <= c[0] < b for a, b in ranges) and c[3]: cr.append('%08X:%s' % (c[0], c[3]))
    return ('agc:%d' % len(ag) if ag else '') + (' cut:' + ','.join(cr) if cr else '')

def regio(f, blocks_set):
    """live-in reads / clobbers of a region (per-block use/def + fixpoint over the region subgraph)."""
    _, succ, _ = f.build(); use = {}; dfn = {}
    for b in blocks_set:
        u = set(); d = set()
        for i in f.block_ins(b):
            R, W = regs_rw(i)
            u |= (R - d); d |= W
        use[b] = u; dfn[b] = d
    live = {b: set(use[b]) for b in blocks_set}; ch = True
    while ch:
        ch = False
        for b in blocks_set:
            out = set()
            for t in succ[b]:
                if t in blocks_set: out |= live[t]
            n = use[b] | (out - dfn[b])
            if n != live[b]: live[b] = n; ch = True
    return live, set().union(*dfn.values()) if dfn else set()

def runs(ranges):
    ranges = sorted(ranges); out = []
    for a, b in ranges:
        if out and a <= out[-1][1]: out[-1][1] = max(out[-1][1], b)
        else: out.append([a, b])
    return out

# ============================================================================= F1  rollover copies
def scan_f1():
    local_dcb = []
    for fam, JMP, CND, ZD, _ in QUEUES:
        local_dcb += _scan_f1(fam, JMP, CND, ZD, ROLL6 if fam == 'F1' else ACB6)
    return local_dcb

def _scan_f1(fam, JMP, CND, ZD, SET6):
    byf = collections.defaultdict(list)
    for r in SITES: byf[(r['func'], r['func_end'])].append(r)
    local_dcb = []   # jump sites that are not a ctx rollover (F6)
    for (fs, fe), l in sorted(byf.items()):
        if not any(r['imp'] == JMP for r in l): continue
        f = get_func(fs, fe); blocks, succ, pred = f.build(); idm = f.idom(); ci = imp_calls(f)
        for a in sorted(x for x, n in ci.items() if n == JMP):
            b = f.blk_of(a)
            # 1. close block: nearest predecessor block (BFS, depth<=6) holding `mov dword [X+0x12640|0x30],0` before the call
            found = None; kind = None; q = [(b, 0)]; seen = {b}
            while q and not found:
                x, d = q.pop(0)
                for i in f.block_ins(x):
                    if x == b and i.address > a: break
                    m = mem_of(i)
                    if i.mnemonic == 'mov' and m and len(i.operands) == 2 and i.operands[1].type == X86_OP_IMM and i.operands[1].imm == 0 \
                       and m.size == 4 and m.mem.disp in ZD and m.mem.base not in (0,):
                        found = (x, i); kind = 'ctx' if m.mem.disp in (D_ROLL_ZERO, D_ACB_ZERO) else 'dcbobj'; break
                if found or d >= 6: continue
                for p in pred[x]:
                    if p not in seen: seen.add(p); q.append((p, d + 1))
            if not found:
                local_dcb.append(a); continue
            cb, store = found
            H = idm.get(cb)
            if H is None or H == cb and len(pred[cb]) == 0:
                local_dcb.append(a); continue
            # 2. nearest DcbCondExec call reachable from the DcbJump block (the re-arm at the end of the acquire path)
            cx = None; q = [b]; seen = {b}
            while q and cx is None:
                nq = []
                for x in q:
                    for i in f.block_ins(x):
                        if ci.get(i.address) == CND and not (x == b and i.address < a): cx = (x, i.address); break
                    if cx: break
                    for t in succ[x]:
                        if t not in seen: seen.add(t); nq.append(t)
                q = nq
            if cx is None:
                add_copy(family=fam, func=fs, entry=H, exits=[], blocks=set(), quality='partial: no %s reachable' % CND + '', sites=[a], f=f, kind=kind, notes='DcbJump close only'); continue
            cbk, ca = cx
            # 3. M = target of the `if (ctx.cond != 0)` skip that guards the DcbCondExec re-arm
            M = None
            for p in pred[cbk]:
                if len(succ[p]) == 2: M = [t for t in succ[p] if t != cbk][0]
            if M is None and len(pred[cbk]) == 1:
                for q2 in pred[pred[cbk][0]]:
                    if len(succ[q2]) == 2: M = [t for t in succ[q2] if t != pred[cbk][0]][0]
            if M is None:
                add_copy(family=fam, func=fs, entry=H, exits=[], blocks=set(), quality='partial: no join found', sites=[a], f=f, kind=kind); continue
            reach = set(); st = [H]
            while st:
                x = st.pop()
                if x in reach or x == M: continue
                reach.add(x); st.extend(succ[x])
            ext = sorted({t for x in reach for t in succ[x] if t not in reach and t != M})
            imps = [(ad, n) for ad, n in sorted(ci.items()) if f.blk_of(ad) in reach]
            cnt = collections.Counter(n for ad, n in imps)
            exact = all(cnt[k] == 1 for k in SET6) and set(cnt) == SET6
            # entry facts: branch(es) into H from outside the region = the reserve-failure test of the enclosing publish body
            resv = []
            for p in pred[H]:
                if p in reach: continue
                last = f.block_ins(p)[-1]
                resv.append('%08X:%s %s' % (last.address, last.mnemonic, last.op_str))
            live, clob = regio(f, reach)
            ctxreg = None
            for bb in sorted(reach):
                for i in f.block_ins(bb):
                    m = mem_of(i)
                    if m and (0x12610 <= m.mem.disp <= 0x12690 or 0x121C0 <= m.mem.disp <= 0x12240):
                        ctxreg = _regname(i, m.mem.base); break
                if ctxreg: break
            lin = sorted(live[H] - {'rsp', 'rbp'})
            rng = [f.block_range(x) for x in reach]
            sl = [ad for ad, n in imps]
            add_copy(family=fam, func=fs, entry=H, exits=[M] + ext, blocks=reach, quality='exact skeleton' if exact else 'partial: imports %s' % dict(cnt),
                     sites=sl, f=f, kind=kind, ctxreg=ctxreg, livein=lin, clobber=sorted(clob - {'rsp', 'rbp'}), resv=resv,
                     ranges=rng, regs='ctx=%s livein=%s' % (ctxreg, ','.join(lin)))
    return local_dcb

# ============================================================================= F4  record reserve + copy bodies
def scan_f4():
    byf = collections.defaultdict(list)
    for r in SITES: byf[(r['func'], r['func_end'])].append(r)
    for (fs, fe), l in sorted(byf.items()):
        if not any(r['imp'] in ROLL6 or r['imp'] in ('CbDispatch', 'DcbSetShRegistersIndirect') for r in l): continue
        f = get_func(fs, fe); ins = f.ins
        for k, i in enumerate(ins):
            if not (i.mnemonic == 'call' and i.operands and i.operands[0].type == X86_OP_IMM and i.operands[0].imm == MEMCPY_PLT): continue
            win = ins[max(0, k - 14):k]
            # segment refcount bump: inc dword [A+B+0x20] preceded by lea x,[x+x*4]; shl x,4  (x = segment index * 80)
            inc = [w for w in win if w.mnemonic == 'inc' and (m := mem_of(w)) and m.size == 4 and m.mem.disp == 0x20 and m.mem.index]
            if not inc: continue
            # reserve idiom: look back for load of [R+0x12628] and `and r, -16`
            ent = None; back = ins[max(0, k - 60):k]
            for w in back:
                m = mem_of(w)
                if w.mnemonic == 'mov' and m and m.mem.disp == D_RSV_CUR and w.operands[0].type == X86_OP_REG: ent = w; break
            fwd = ins[k + 1:k + 60]
            kindb = None; ex = None
            for w in fwd:
                m = mem_of(w)
                if w.mnemonic == 'mov' and m and len(w.operands) == 2 and w.operands[1].type == X86_OP_IMM and (w.operands[1].imm & 0xffffffff) == CLS_FLAG and kindb is None:
                    kindb = 'F4b-republish(0x30005004)'; ex = w
                if w.mnemonic == 'or' and len(w.operands) == 2 and w.operands[1].type == X86_OP_IMM and w.operands[1].imm == 0x10 and kindb is None:
                    kindb = 'F4c-republish-hdr(word|0x10)'
                    nxt = [z for z in fwd[fwd.index(w):fwd.index(w) + 4] if z.mnemonic == 'mov' and (mz := mem_of(z)) and mz.size == 2]
                    ex = nxt[0] if nxt else w
                if w.mnemonic == 'or' and m and m.mem.disp == D_DIRTY and m.size == 8:
                    kindb = 'F4a-publish(or ctx+0x20)'; ex = w; break
                if w.mnemonic == 'ret': break
            if kindb is None: kindb = 'F4?-anchor-only'
            # sites in this copy: its own memcpy has none; attribute rollover copies whose reserve-branch lies inside [entry, memcpy]
            lo = (ent.address if ent else i.address - 0x80); hi = i.address
            add_copy(family='F4', func=fs, entry=lo, exits=[(ex.address + ex.size) if ex else i.address + i.size], blocks=set(), sites=[],
                     quality='exact skeleton' if (ent and ex and kindb != 'F4?-anchor-only') else 'partial', f=f, kind=kindb, anchor=i.address,
                     notes='memcpy@%08X refcount-inc@%08X' % (i.address, inc[-1].address), ranges=[(lo, (ex.address + ex.size) if ex else i.address + 5)])

# ============================================================================= F5  RecordResourceAccessBookkeeping bracket
def scan_f5():
    data = E.read(0, 0x8F692DC); hits = []
    for m in re.finditer(b'\xe8', data):
        p = m.start()
        if p + 5 > len(data): break
        if p + 5 + struct.unpack_from('<i', data, p + 1)[0] == RECORD_BOOKKEEPING: hits.append(p)
    byfunc = collections.defaultdict(list)
    for h in hits:
        fr = func_range_of(h)
        if fr: byfunc[(fr[0], fr[1])].append(h)
    n_store = 0; n_bare = 0
    for (fs, fe), hl in sorted(byfunc.items()):
        f = get_func(fs, fe); ins = f.ins
        for h in hl:
            k = f.byaddr.get(h)
            if k is None or ins[k].mnemonic != 'call': continue
            st = None
            for w in reversed(ins[max(0, k - 28):k]):
                m = mem_of(w)
                if w.mnemonic == 'mov' and m and m.mem.disp == D_BYTE_ST and m.size == 1 and len(w.operands) == 2 and w.operands[1].type == X86_OP_IMM and w.operands[1].imm == 1:
                    st = w; break
            # argument set-up: last writer of each SysV arg register inside the window
            args = {}
            lo = ins[max(0, k - 28):k]
            for w in reversed(lo):
                R, W = regs_rw(w)
                for r in ('rdi', 'rsi', 'rdx', 'rcx', 'r8', 'r9'):
                    if r in W and r not in args and w.mnemonic in ('mov', 'lea', 'xor', 'movabs', 'movzx', 'movsxd'):
                        args[r] = '%s %s' % (w.mnemonic, w.op_str)
            cls = None
            for r in ('r8', 'r9', 'rcx'):
                a_ = args.get(r, '')
                mm = re.match(r'mov [re]?[a-z0-9]+d?, (0x[0-9a-f]+|\d+)$', a_)
                if mm and r in ('r8', 'r9'): cls = int(mm.group(1), 0); break
            if st:
                n_store += 1
                sm = mem_of(st)
                add_copy(family='F5', func=fs, entry=st.address, exits=[ins[k].address + ins[k].size], blocks=set(), sites=[], f=f,
                         quality='exact skeleton' if k - f.byaddr[st.address] <= 24 else 'variant', kind='store+call', anchor=ins[k].address,
                         regs='ctx=%s class=%s args=%s' % (_regname(st, sm.mem.base), cls, '; '.join('%s<-%s' % (r, args[r]) for r in sorted(args))),
                         ranges=[(st.address, ins[k].address + ins[k].size)], notes='store@%08X call@%08X' % (st.address, ins[k].address))
            else:
                n_bare += 1
                add_copy(family='F5', func=fs, entry=ins[k].address, exits=[ins[k].address + ins[k].size], blocks=set(), sites=[], f=f,
                         quality='partial: call without ctx+0x12124 store in 28 insns', kind='bare-call', anchor=ins[k].address,
                         regs='args=%s' % '; '.join('%s<-%s' % (r, args[r]) for r in sorted(args)), ranges=[(ins[k].address, ins[k].address + 5)])
    return len(hits), n_store, n_bare

# ============================================================================= F2  compute/ctx state flush + CbDispatch tail
def scan_f2():
    byf = collections.defaultdict(list)
    for r in SITES: byf[(r['func'], r['func_end'])].append(r)
    for (fs, fe), l in sorted(byf.items()):
        if fs in REF_BODIES or fs in (0x26A900,): continue
        if not any(r['imp'] == 'DcbSetShRegistersIndirect' for r in l): continue
        f = get_func(fs, fe); blocks, succ, pred = f.build(); ci = imp_calls(f); ins = f.ins
        for a in sorted(x for x, n in ci.items() if n == 'DcbSetShRegistersIndirect'):
            k = f.byaddr[a]
            pre = ins[max(0, k - 14):k]; post = ins[k + 1:k + 18]
            has20000 = any((w.mnemonic == 'bt' and w.operands[1].type == X86_OP_IMM and w.operands[1].imm == 0x11) or
                           (w.mnemonic in ('test', 'and') and any(o.type == X86_OP_IMM and o.imm == 0x20000 for o in w.operands)) for w in pre)
            hasflag = any(w.mnemonic == 'mov' and (m := mem_of(w)) and m.mem.disp == D_SHADOW_FLAG and m.size == 4 for w in post)
            if not (has20000 or hasflag): continue
            # entry: nearest preceding read of ctx+0x1E690 (deferred-op count) -> its block start
            ent = None
            for w in reversed(ins[max(0, k - 400):k]):
                m = mem_of(w)
                if m and m.mem.disp == D_DEFER_CNT: ent = w; break
            eb = f.blk_of(ent.address) if ent else None
            # exit: first CbDispatch reachable (BFS) whose predecessor window reads ctx+0x1E6A0
            disp = None; b0 = f.blk_of(a); q = [b0]; seen = {b0}; steps = 0
            while q and disp is None and steps < 500:
                x = q.pop(0); steps += 1
                for i in f.block_ins(x):
                    if ci.get(i.address, '').startswith('CbDispatch') and i.address > a:
                        kk = f.byaddr[i.address]
                        if any((m := mem_of(w)) and m.mem.disp == D_SHADOW_FLAG for w in ins[max(0, kk - 30):kk]): disp = i; break
                if disp: break
                for t in succ[x]:
                    if t not in seen: seen.add(t); q.append(t)
            ex = disp.address + disp.size if disp else None
            lo = f.block_range(eb)[0] if eb else a
            sl = [a] + ([disp.address] if disp else [])
            q_ = 'exact skeleton' if (ent and disp and has20000 and hasflag) else 'partial'
            add_copy(family='F2', func=fs, entry=lo, exits=[ex] if ex else [], blocks=set(), sites=sl, f=f, quality=q_, kind='flush+dispatch' if disp else 'flush-only',
                     anchor=a, regs='ctx=%s' % (_regname(ent, mem_of(ent).mem.base) if ent else None),
                     ranges=[(lo, ex if ex else a + 5)], notes='defer-count-read@%s, bt0x11=%s, flagstore=%s' % ('%08X' % ent.address if ent else None, has20000, hasflag))

# ============================================================================= F3  SH user-data / draw-packet tails
def scan_f3():
    byf = collections.defaultdict(list)
    for r in SITES: byf[(r['func'], r['func_end'])].append(r)
    for (fs, fe), l in sorted(byf.items()):
        if fs in REF_BODIES: continue
        f = get_func(fs, fe); ci = imp_calls(f); ins = f.ins
        # pair: CbSetShRegisterRangeDirect followed (<=12 insns) by GetDataPacketPayloadAddress  -> SH range write + payload patch (F3a)
        for a, n in sorted(ci.items()):
            if n != 'CbSetShRegisterRangeDirect': continue
            k = f.byaddr[a]; nxt = [w for w in ins[k + 1:k + 14] if ci.get(w.address) == 'GetDataPacketPayloadAddress_0090']
            if nxt:
                w = nxt[0]; kk = f.byaddr[w.address]
                add_copy(family='F3', func=fs, entry=a, exits=[ins[kk + 1].address if kk + 1 < len(ins) else w.address + 5], blocks=set(),
                         sites=[a, w.address], f=f, quality='variant: anchor-pair (call+call), region not delimited', kind='F3a SH-range+payload', anchor=a,
                         ranges=[(a, w.address + w.size)])
        # F3b: remaining SH-range writes inside a function that carries inlined flush/rollover copies (user-data range from the shadow tables)
        if fs in {c['func'] for c in COPIES if c['family'] in ('F1', 'F1b')}:
            paired = {a for a, n in ci.items() if n == 'CbSetShRegisterRangeDirect' and any(ci.get(w.address) == 'GetDataPacketPayloadAddress_0090' for w in ins[f.byaddr[a] + 1:f.byaddr[a] + 14])}
            for a, n in sorted(ci.items()):
                if n in ('CbSetShRegisterRangeDirect', 'CbSetShRegistersDirect') and a not in paired:
                    add_copy(family='F3', func=fs, entry=a, exits=[a + 5], blocks=set(), sites=[a], f=f, quality='variant: anchor-only (single call), region not delimited',
                             kind='F3b SH-range singleton', anchor=a, ranges=[(a, a + 5)])
        # draw packet emitters (F3c): group the draw-packet imports of a function by proximity (<=0x300 B)
        pk = sorted(a for a, n in ci.items() if n in DRAWPK)
        grp = []
        for a in pk:
            if grp and a - grp[-1][-1] <= 0x300: grp[-1].append(a)
            else: grp.append([a])
        for g in grp:
            add_copy(family='F3', func=fs, entry=g[0], exits=[g[-1] + 5], blocks=set(), sites=g, f=f, quality='variant: anchor-group (draw packets), region not delimited',
                     kind='F3c draw-packet group', anchor=g[0], ranges=[(g[0], g[-1] + 5)],
                     notes=','.join(sorted({ci[x] for x in g})))

# ============================================================================= assignment of sites to copies, residual, outputs
def main():
    log = []
    local_dcb = scan_f1()
    scan_f4(); n5 = scan_f5(); scan_f2(); scan_f3()
    # region -> site assignment with precedence F1 > F2 > F3 > F4 > F5 (sites only live in F1/F2/F3 anyway)
    owner = {}
    prec = {'F1': 0, 'F1b': 0, 'F2': 1, 'F3': 2}
    for c in sorted([c for c in COPIES if c['sites']], key=lambda c: prec.get(c['family'], 9)):
        for s in c['sites']:
            if s in SITE_AT and s not in owner: owner[s] = c
    # F3 groups also claim nearby CbSetShRegisterRangeDirect singletons inside functions that have draw packets? (not claimed: left to residual-sh)
    # per-copy columns
    for idx, c in enumerate(COPIES):
        c['id'] = '%s-%04d' % (c['family'], idx)
    rows = []
    for c in COPIES:
        f = c['f']
        ranges = c.get('ranges') or []
        sites_here = [s for s in c['sites'] if owner.get(s) is c or c['family'] == 'F1' and s in SITE_AT]
        length = sum(b - a for a, b in ranges) if ranges else 0
        rr = runs(ranges) if ranges else []
        rows.append(dict(id=c['id'], family=c['family'], func='%08X' % c['func'], func_name=FUNC_NAME.get(c['func']) or (func_range_of(c['func']) or (0, 0, ''))[2],
                         entry='%08X' % c['entry'], exits=' '.join('%08X' % x for x in c['exits']), bytes=length, runs=len(rr),
                         sites=' '.join('%s@%08X' % (SITE_AT[s]['imp'], s) for s in sorted(c['sites']) if s in SITE_AT),
                         regs_at_entry=c.get('regs', ''), clobbers=','.join(c.get('clobber', [])) if 'clobber' in c else '',
                         quality=c['quality'], variant=c.get('kind', ''), patched=patched_info(ranges, c['sites']) if ranges else '',
                         in_ref_body=REF_BODIES.get(c['func'], ''), notes=(c.get('notes', '') + (' reserve-branch=' + ';'.join(c.get('resv', [])) if c.get('resv') else '')).strip()))
    cols = ['id', 'family', 'func', 'func_name', 'entry', 'exits', 'bytes', 'runs', 'sites', 'regs_at_entry', 'clobbers', 'quality', 'variant', 'patched', 'in_ref_body', 'notes']
    with open(os.path.join(HERE, 'copies.tsv'), 'w', newline='') as fo:
        w = csv.DictWriter(fo, cols, delimiter='\t', lineterminator='\n'); w.writeheader(); w.writerows(rows)
    # self check
    in_copy = {}; in_ref = {}; resid = []
    fam_sites = collections.Counter()
    for r in SITES:
        s = r['site']
        if s in owner: in_copy[s] = owner[s]['family']; fam_sites[owner[s]['family']] += 1
        elif r['func'] in REF_BODIES: in_ref[s] = REF_BODIES[r['func']]
        else: resid.append(r)
    # residual categorisation (inferred from import names / function)
    def rcat(r):
        n = r['imp']
        if s_in_localdcb(r['site']): return 'R-localdcb: DcbJump/SetNop/CbNopGetSize on a local (non-ctx) command buffer'
        if n.startswith('VO_'): return 'R-videoout'
        if n in ('CreateShader', 'CreatePrimState', 'CreateInterpolantMapping_10000', 'GetFusedShaderSize_0080') or n.startswith('Driver'): return 'R-resource/shader-creation'
        if n.startswith('Acb') or n.startswith('Async') or n.startswith('Queue'): return 'R-async-compute (Acb*)'
        if r['func'] in lfuncs and n in (ROLLALL | {'DcbJump'}): return 'R-localdcb: segment close/open on a local (non-ctx) command buffer'
        if re.search(r'Acquire|SubmitRendererCommandSpan|SubmitAndRollover|SubmitAcb|SwitchRetailLegacy|CloseAndSubmit|Rollover|CommandSegmentPool', r['func_name'] or ''): return 'R-segment-management helper (out-of-line, by name)'
        if n in ROLLALL: return 'R-rollover-unmatched'
        if n == 'CbSetShRegisterRangeDirect' or n == 'CbSetShRegistersDirect' or n.startswith('CbSet'): return 'R-sh-register-direct (toolkit/psr/flush singletons)'
        return 'R-direct-AGC-use (%s)' % ('psr/toolkit' if r['func'] >= 0x8500000 else 'engine')
    ldset = set(local_dcb)
    lfuncs = {SITE_AT[x]['func'] for x in local_dcb if x in SITE_AT}
    def s_in_localdcb(site): return site in ldset
    # sites of a local-dcb close: the 6-import cluster near each local DcbJump (nopsize/jump/patch/setnop within 0x200 B) are labelled by import
    with open(os.path.join(HERE, 'residual.tsv'), 'w', newline='') as fo:
        w = csv.writer(fo, delimiter='\t', lineterminator='\n'); w.writerow(['site', 'import', 'func', 'func_name', 'category'])
        for r in resid: w.writerow(['%08X' % r['site'], r['imp'], '%08X' % r['func'], r['func_name'], rcat(r)])
    byfn = collections.defaultdict(list)
    for r in resid: byfn[r['func']].append(r)
    with open(os.path.join(HERE, 'residual_by_func.tsv'), 'w', newline='') as fo:
        w = csv.writer(fo, delimiter='\t', lineterminator='\n'); w.writerow(['func', 'func_name', 'n_sites', 'categories', 'sites'])
        for fn, l in sorted(byfn.items(), key=lambda x: -len(x[1])):
            w.writerow(['%08X' % fn, FUNC_NAME.get(fn, ''), len(l), '; '.join('%s x%d' % (k, v) for k, v in collections.Counter(rcat(r) for r in l).most_common()),
                        ' '.join('%s@%08X' % (r['imp'], r['site']) for r in sorted(l, key=lambda r: r['site']))])
    # per function / family totals
    perfam = collections.Counter(c['family'] for c in COPIES)
    perfam_q = collections.Counter((c['family'], c['quality'].split(':')[0]) for c in COPIES)
    perfunc = collections.defaultdict(collections.Counter)
    for c in COPIES: perfunc[c['func']][c['family']] += 1
    with open(os.path.join(HERE, 'totals.tsv'), 'w', newline='') as fo:
        w = csv.writer(fo, delimiter='\t', lineterminator='\n')
        w.writerow(['family', 'copies', 'sites_claimed'])
        for fam in sorted(perfam): w.writerow([fam, perfam[fam], fam_sites[fam]])
        w.writerow([]); w.writerow(['func', 'func_name', 'F1', 'F2', 'F3', 'F4', 'F5', 'residual_sites'])
        rs = collections.Counter(r['func'] for r in resid)
        for fn in sorted(set(perfunc) | set(rs)):
            w.writerow(['%08X' % fn, FUNC_NAME.get(fn, ''), *[perfunc[fn][x] for x in ('F1', 'F2', 'F3', 'F4', 'F5')], rs[fn]])
    print('copies per family:', dict(perfam)); print('quality:', dict(perfam_q))
    print('F5 raw call-sites to 0023F890: %d  (store+call %d, bare %d)' % n5)
    tot = len(SITES)
    print('SELF-CHECK  total import sites %d = in matched copy %d + in out-of-line reference body %d + residual %d  (%s)' %
          (tot, len(in_copy), len(in_ref), len(resid), 'OK' if tot == len(in_copy) + len(in_ref) + len(resid) else 'MISMATCH'))
    print('sites in copies by family:', dict(fam_sites))
    print('residual categories:', dict(collections.Counter(rcat(r) for r in resid)))
    print('local-dcb DcbJump anchors (not ctx rollover):', len(local_dcb))
    return dict(owner=owner, in_copy=in_copy, in_ref=in_ref, resid=resid, local_dcb=ldset, rcat=rcat)

if __name__ == '__main__':
    if '--rebuild-funcs' in sys.argv: print(rebuild_funcs())
    else:
        R = main()
        sys.path.insert(0, HERE); import ext2; ext2.run(sys.modules[__name__], R)
