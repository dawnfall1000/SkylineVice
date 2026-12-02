"""Read-only class-hierarchy facts for unresolved indirect calls (census).

idat -A -L<log> -S"<this.py> <unresolved_indirect.tsv> <out-dir>" <private-copy.i64>
Writes into <out-dir>: vtables.json, funcs.tsv, edges.tsv, stores.json, sites.json.
Run only on a disposable IDB copy; nothing is written to the IDB.
Join with tools/title-startup/indirect_candidates.py.
"""
import collections
import csv
import json
import re
import struct
import sys
import time
import traceback
from pathlib import Path

import ida_bytes as B
import ida_funcs as F
import ida_name
import ida_segment as S
import ida_ua as U
import idautils
import idc
XrefsTo = idautils.XrefsTo

csv.field_size_limit(1 << 30)
SITES, OUT = sys.argv[1], Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
T0 = time.time()


def log(*a):
    print('[cha %6.1fs]' % (time.time() - T0), *a, flush=True)


try:
    import ida_pro
    idc.auto_wait()
except Exception:
    pass

REGS = ('rax rcx rdx rbx rsp rbp rsi rdi r8 r9 r10 r11 r12 r13 r14 r15').split()
CANON = {}
for r in REGS:
    CANON[r] = r
for a, b in (('eax', 'rax'), ('ecx', 'rcx'), ('edx', 'rdx'), ('ebx', 'rbx'), ('esp', 'rsp'), ('ebp', 'rbp'),
             ('esi', 'rsi'), ('edi', 'rdi')):
    CANON[a] = b
for i in range(8, 16):
    CANON['r%dd' % i] = 'r%d' % i
VOLATILE = {'rax', 'rcx', 'rdx', 'rsi', 'rdi', 'r8', 'r9', 'r10', 'r11'}
REG_TOK = re.compile(r'\b(r(?:ax|cx|dx|bx|sp|bp|si|di|8|9|1[0-5])d?|e(?:ax|cx|dx|bx|sp|bp|si|di))\b(?:\*(\d))?')

# ---- segments / function table
funcs = sorted(idautils.Functions())
fstarts = set(f for f in funcs if f > 0x1000)
fend = {}
for f in funcs:
    fn = F.get_func(f)
    fend[f] = fn.end_ea if fn else f
log('functions', len(funcs))
texts = []
datas = []
for i in range(S.get_segm_qty()):
    s = S.getnseg(i)
    (texts if s.perm & S.SEGPERM_EXEC else datas).append((s.start_ea, s.end_ea, S.get_segm_name(s)))
    if s.perm & S.SEGPERM_EXEC:  # PS5 load0 mixes code and rodata; scan it for pointer runs too
        datas.append((s.start_ea, s.end_ea, S.get_segm_name(s)))
    if s.perm & S.SEGPERM_EXEC:
        datas.append((s.start_ea, s.end_ea, S.get_segm_name(s)))
log('exec segs', texts, 'data segs', datas)


def in_text(a):
    return any(s <= a < e for s, e, _ in texts)


def q(a):
    return reloc.get(a, B.get_qword(a)) if 'reloc' in globals() else B.get_qword(a)


# ---- 1. runs of function pointers in data = vtables / fn-pointer tables.
# The IDB holds unrelocated zeros in .data.rel.ro, so pointer values come from the ELF RELA (R_X86_64_RELATIVE)
# table pre-extracted to RELOC (pairs of u64: r_offset, r_addend).
import os
RELOC = Path(os.environ.get('CHA_RELOC', str(OUT.parent / 'relative.u64')))
_rel = struct.unpack('<%dQ' % (RELOC.stat().st_size // 8), RELOC.read_bytes())
reloc = dict(zip(_rel[0::2], _rel[1::2]))
log('relative relocs', len(reloc))
runs = []
cur = None
prev = None
for off in sorted(reloc):
    v = reloc[off]
    if v in fstarts and (prev is not None and off == prev + 8) and cur is not None:
        cur[1].append(v)
    elif v in fstarts:
        if cur is not None:
            runs.append(cur)
        cur = (off, [v])
    else:
        if cur is not None:
            runs.append(cur)
        cur = None
    prev = off
if cur is not None:
    runs.append(cur)
log('raw runs', len(runs))
runs = [r for r in runs if len(r[1]) >= 2]
run_starts = {r[0]: r for r in runs}
runs_sorted = sorted(runs)
log('runs>=2', len(runs))
import bisect
run_keys = [r[0] for r in runs_sorted]


def run_at(addr):
    i = bisect.bisect_right(run_keys, addr) - 1
    if i >= 0:
        s, t = runs_sorted[i]
        if s <= addr < s + 8 * len(t):
            return s, t
    return None


# ---- instruction helpers
def mn(ea):
    return (idc.print_insn_mnem(ea) or '').lower()


def optext(ea, n):
    return U.ida_lines.tag_remove(idc.print_operand(ea, n) or '') if hasattr(U, 'ida_lines') else idc.print_operand(ea, n)


import ida_lines


def optext(ea, n):  # noqa: F811
    return ida_lines.tag_remove(idc.print_operand(ea, n) or '')


def decode(ea):
    insn = U.insn_t()
    return insn if U.decode_insn(insn, ea) else None


def regs_of(text):
    base = idx = None
    sc = 1
    for m in REG_TOK.finditer(text):
        r = CANON.get(m.group(1))
        if r is None:
            continue
        if m.group(2):
            idx, sc = r, int(m.group(2))
        elif base is None:
            base = r
        else:
            idx = idx or r
    return base, idx, sc


def s64(v):
    v &= (1 << 64) - 1
    return v - (1 << 64) if v >> 63 else v


def prev_insn(ea):
    p = idc.prev_head(ea)
    return p


def resolve_reg(reg, ea, fs, depth=0, maxback=40):
    reg = CANON.get(reg, reg)
    if depth > 4:
        return ('unk',)
    cur = ea
    for _ in range(maxback):
        cur = idc.prev_head(cur)
        if cur == idc.BADADDR or cur < fs:
            break
        m = mn(cur)
        if m == 'call' or m == 'syscall':
            if reg in VOLATILE:
                return ('callret', cur) if reg == 'rax' else ('unk',)
            continue
        insn = decode(cur)
        if insn is None:
            continue
        o0 = insn.ops[0]
        if o0.type != U.o_reg:
            continue
        t0 = optext(cur, 0).lower()
        if CANON.get(t0) != reg:
            # implicit writers
            if m in ('cdqe', 'cqo', 'cdq') and reg in ('rax', 'rdx'):
                return ('unk',)
            continue
        full = t0 in REGS
        if m in ('mov', 'movabs', 'movzx', 'movsxd', 'movsx', 'lea'):
            o1 = insn.ops[1]
            if m == 'lea':
                return addrtree(cur, 1, fs, depth)
            if not full and m == 'mov' and not t0.startswith('e') and not t0.endswith('d'):
                return ('unk',)
            if o1.type == U.o_reg:
                return resolve_reg(optext(cur, 1).lower(), cur, fs, depth + 1)
            if o1.type == U.o_imm:
                return ('const', o1.value & ((1 << 64) - 1))
            if o1.type in (U.o_mem, U.o_displ, U.o_phrase):
                return ('load', addrtree(cur, 1, fs, depth), m)
            return ('unk',)
        if m == 'xor' and optext(cur, 1).lower() == t0:
            return ('const', 0)
        if m in ('add', 'sub') and insn.ops[1].type == U.o_imm:
            inner = resolve_reg(reg, cur, fs, depth + 1)
            return ('add', inner, s64(insn.ops[1].value) * (1 if m == 'add' else -1))
        return ('unk',)
    return ('arg', reg)


def addrtree(ea, n, fs, depth):
    insn = decode(ea)
    op = insn.ops[n]
    if op.type == U.o_mem:
        return ('addr', ('const', op.addr), None, 1, 0)
    txt = optext(ea, n).lower()
    base, idx, sc = regs_of(txt)
    disp = s64(op.addr) if op.type == U.o_displ else 0
    if base == 'rip' or (base is None and idx is None):
        return ('addr', ('const', op.addr), None, 1, 0)
    bt = resolve_reg(base, ea, fs, depth + 1) if base else None
    it = resolve_reg(idx, ea, fs, depth + 1) if idx else None
    if idx and it and it[0] == 'const':
        disp += it[1] * sc
        it = None
    return ('addr', bt, it, sc, disp)


def tstr(t, d=0):
    if t is None:
        return '-'
    k = t[0]
    if k == 'const':
        return 'K%X' % t[1]
    if k == 'arg':
        return 'arg:' + t[1]
    if k == 'load':
        return 'L[' + tstr(t[1], d + 1) + ']'
    if k == 'addr':
        if t[2] is None and t[4] == 0:
            return tstr(t[1], d + 1)
        s = tstr(t[1], d + 1)
        if t[2] is not None:
            s += '+' + tstr(t[2], d + 1) + '*%d' % t[3]
        if t[4]:
            s += '%+d' % t[4]
        return s
    if k == 'add':
        return tstr(t[1], d + 1) + '%+d' % t[2]
    return k


def static_qword(a):
    if a is None:
        return None
    v = q(a)  # RELA-overlaid
    return v if v else None


# ---- 2. xrefs to function starts / run starts: call graph, field stores, vptr stores
edges = []
field_stores = collections.defaultdict(set)  # disp -> {(target, storing function)}
global_stores = collections.defaultdict(set)  # global addr -> {target}
vptr_stores = collections.defaultdict(list)  # func start -> [(store_ea, vt_start, basereg)]
ctor_fn_of_vt = collections.defaultdict(set)
code_ref_vt = set()
CALLT = {16, 17, 18, 19}


def container(ea):
    fn = F.get_func(ea)
    return fn.start_ea if fn else None


def scan_store_after(ea, reg, fs):
    """From a `lea reg,[x]` at ea, find `mov [mem], reg` within 8 insns. returns (store_ea, mem_op_text, insn)"""
    cur = ea
    for _ in range(8):
        cur = idc.next_head(cur, fs + 0x100000)
        if cur == idc.BADADDR:
            return None
        m = mn(cur)
        if m == 'mov':
            insn = decode(cur)
            if insn and insn.ops[0].type in (U.o_displ, U.o_phrase, U.o_mem) and insn.ops[1].type == U.o_reg \
                    and CANON.get(optext(cur, 1).lower()) == reg:
                return cur, insn
        if m in ('call', 'ret', 'jmp'):
            return None
        insn = decode(cur)
        if insn and insn.ops[0].type == U.o_reg and CANON.get(optext(cur, 0).lower()) == reg and m != 'cmp':
            return None
    return None


def handle_ref(frm, target, is_vt):
    fs = container(frm)
    if fs is None or mn(frm) not in ('lea', 'mov'):
        return
    insn = decode(frm)
    if insn is None:
        return
    if insn.ops[0].type == U.o_mem:  # mov [G], imm
        if not is_vt:
            global_stores[insn.ops[0].addr].add(target)
        return
    if insn.ops[0].type != U.o_reg:
        return
    reg = CANON.get(optext(frm, 0).lower())
    st = scan_store_after(frm, reg, fs)
    if st is None:
        return
    sea, sins = st
    o = sins.ops[0]
    if o.type == U.o_mem:
        if not is_vt:
            global_stores[o.addr].add(target)
        return
    base, idx, sc = regs_of(optext(sea, 0).lower())
    disp = s64(o.addr) if o.type == U.o_displ else 0
    if is_vt:
        if disp == 0 or True:
            vptr_stores[fs].append((sea, target, base, disp))
            ctor_fn_of_vt[target].add(fs)
    else:
        field_stores[disp].add((target, fs))


cnt = 0
for f in funcs:
    for xr in XrefsTo(f, 0):
        if xr.type in CALLT:
            c = container(xr.frm)
            if c is not None:
                edges.append((c, f))
        elif xr.type in (1, 2, 3, 4, 5):  # data refs: offset/read/write/text/info
            if not in_text(xr.frm) or F.get_func(xr.frm) is None:
                continue
            handle_ref(xr.frm, f, False)
    cnt += 1
log('edges', len(edges), 'field_store disps', len(field_stores), 'global stores', len(global_stores))
for st, tg in runs_sorted:
    for xr in XrefsTo(st, 0):
        if in_text(xr.frm) and F.get_func(xr.frm) is not None:
            code_ref_vt.add(st)
            handle_ref(xr.frm, st, True)
log('runs with code refs', len(code_ref_vt), 'vptr store sites', sum(len(v) for v in vptr_stores.values()))

# ---- dump vtables, funcs, edges, stores
vts = []
for st, tg in runs_sorted:
    vts.append({'start': st, 'name': ida_name.get_name(st) or '', 'ref': st in code_ref_vt,
                'ctors': sorted(ctor_fn_of_vt.get(st, [])), 'slots': tg})
(OUT / 'vtables.json').write_text(json.dumps(vts))
with open(OUT / 'funcs.tsv', 'w') as fh:
    for f in funcs:
        fh.write('%X\t%X\t%s\n' % (f, fend[f], ida_name.get_name(f) or ''))
with open(OUT / 'edges.tsv', 'w') as fh:
    for a, b in set(edges):
        fh.write('%X\t%X\n' % (a, b))
(OUT / 'stores.json').write_text(json.dumps({
    'field': {str(k): sorted(v) for k, v in field_stores.items()},
    'global': {str(k): sorted(v) for k, v in global_stores.items()},
    'vptr': {str(k): v for k, v in vptr_stores.items()}}))
log('dumped base tables')

# ---- 3. sites
sites = []
with open(SITES, encoding='utf8', newline='') as fh:
    for r in csv.DictReader(fh, delimiter='\t'):
        sites.append((int(r['site'], 16), r['function'].split(' ')[0]))
log('sites', len(sites))
res = {}
fail = 0
for si, (ea, fname) in enumerate(sites):
    d = {'site': '%08X' % ea}
    try:
        fs = container(ea)
        d['func'] = '%08X' % fs if fs else ''
        insn = decode(ea)
        m = mn(ea)
        d['mn'] = m
        o = insn.ops[0]
        if o.type == U.o_reg:
            t = resolve_reg(optext(ea, 0).lower(), ea, fs or ea)
        elif o.type in (U.o_mem, U.o_displ, U.o_phrase):
            t = ('load', addrtree(ea, 0, fs or ea, 0), 'call')
        else:
            t = ('unk',)
        d['tree'] = tstr(t)
        d['kind'] = 'unk'
        if t[0] == 'const':
            d['kind'] = 'const'
            d['targets'] = [t[1]] if t[1] in fstarts else []
        elif t[0] == 'load' and t[1][0] == 'addr':
            _, base, idx, sc, disp = t[1]
            if base is not None and base[0] == 'const':
                T = base[1] + disp
                if idx is None:
                    d['kind'] = 'global-fnptr'
                    d['global'] = '%X' % T
                    v = static_qword(T)
                    d['static'] = [v] if v in fstarts else []
                    d['stored'] = sorted(global_stores.get(T, []))
                else:
                    d['kind'] = 'fnptr-table'
                    r_ = run_at(T)
                    d['table'] = '%X' % T
                    if r_:
                        s0, tg = r_
                        d['targets'] = tg[(T - s0) // 8:]
                        d['table_run'] = '%X' % s0
                    else:
                        d['targets'] = []
            elif base is not None and base[0] == 'load' and idx is None and base[1][0] == 'addr' \
                    and base[1][1] is not None and base[1][2] is None and base[1][1][0] != 'const' \
                    and base[1][4] in (0, 8, 0x10, 0x18, 0x20) and False:
                pass
            elif base is not None and base[0] == 'load' and base[1][0] == 'addr' and idx is None:
                # call [ [recv+voff] + slot ]
                _, rb, ri, rsc, voff = base[1]
                d['kind'] = 'vslot'
                d['slot'] = disp
                d['voff'] = voff
                d['recv'] = tstr(rb) if ri is None else 'idx'
                # receiver refinement
                if rb is not None and rb[0] == 'arg' and ri is None:
                    d['recv_class'] = 'this/arg:' + rb[1]
                elif rb is not None and rb[0] == 'load' and rb[1][0] == 'addr' and rb[1][1] is not None \
                        and rb[1][1][0] == 'const' and rb[1][2] is None:
                    d['recv_class'] = 'global'
                    d['recv_global'] = '%X' % (rb[1][1][1] + rb[1][4])
                    ws = []
                    for xr in XrefsTo(rb[1][1][1] + rb[1][4], 0):
                        if xr.type == 2 and in_text(xr.frm):
                            c_ = container(xr.frm)
                            if c_ is not None and c_ not in ws:
                                ws.append(c_)
                    d['recv_writers'] = ws[:24]
                elif rb is not None and rb[0] == 'load' and rb[1][0] == 'addr' and rb[1][2] is None:
                    d['recv_class'] = 'field'
                    d['recv_field'] = rb[1][4]
                elif rb is not None and rb[0] == 'const':
                    d['recv_class'] = 'static-object'
                    d['recv_global'] = '%X' % rb[1]
                    vp = static_qword(rb[1] + voff)
                    if vp:
                        d['static_vptr'] = '%X' % vp
                else:
                    d['recv_class'] = 'other'
                # same-function vptr stores to an identical receiver
                if rb is not None and fs is not None and ri is None:
                    ex = []
                    for sea, vt, breg, sdisp in vptr_stores.get(fs, []):
                        if sea < ea and sdisp == voff and breg:
                            bt = resolve_reg(breg, sea, fs)
                            if bt == rb:
                                ex.append(vt)
                    if ex:
                        d['local_vptr_stores'] = sorted(set(ex))
            elif base is not None and base[0] == 'arg' and idx is None:
                d['kind'] = 'field-fnptr'
                d['slot'] = disp
                d['recv'] = base[1]
            elif base is not None and idx is None and base[0] == 'load' and False:
                pass
            elif base is None:
                d['kind'] = 'unk'
            else:
                d['kind'] = 'other-load'
                d['slot'] = disp
        elif t[0] == 'load':
            d['kind'] = 'load-other'
        elif t[0] == 'arg':
            d['kind'] = 'arg-fnptr'
        elif t[0] == 'callret':
            d['kind'] = 'callret'
    except Exception:
        fail += 1
        d['err'] = traceback.format_exc(limit=2)[-300:]
    res[d['site']] = d
    if si % 2000 == 0:
        log('site', si)
(OUT / 'sites.json').write_text(json.dumps(res))
log('done sites', len(res), 'errors', fail, collections.Counter(v.get('kind') for v in res.values()))
idc.qexit(0)
