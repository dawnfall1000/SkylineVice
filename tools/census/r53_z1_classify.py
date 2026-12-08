"""r53-z1: classify every reader of the 21 default-texture slots and of the heap base 0E7911F8.

GPU-free, ELF-only. Inputs: target/census/r53-default-slot-refs.json (raw rip-displacement hits),
the retail ELF, menu-path evidence (menu-path-tree.tsv from rendermap/r21-p16, menu-x1 observed
producers, r52-u7 rows, r52-witness-b survey log) and prior gate tables for offmenu evidence.
Output: target/census/r53-gates-z1.tsv (+ a JSON summary next to it).

Usage: python -I tools/census/r53_z1_classify.py   (Python with capstone)
"""
import collections
import csv
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import r53_z1_elf as E  # noqa: E402
import capstone as cs  # noqa: E402

X = cs.x86
MAIN = Path('D:/SkylineVice')
CENSUS = MAIN / 'target/census'
OUT = CENSUS / 'r53-gates-z1.tsv'

SLOTS = {
    0x0E769EE8: 'white2d', 0x0E769EF8: 'white_rgb_alpha0', 0x0E769EF0: 'black_opaque2d',
    0x0E3D1C40: 'black_uint2d', 0x0E77D1F8: 'transparent_black2d', 0x0E3D1C58: 'grey2d',
    0x0E3D1C30: 'r32_zero2d', 0x0E3D1C38: 'r32_one2d', 0x0E53FCD0: 'white3d',
    0x0E3D1C48: 'black_opaque3d', 0x0E3D1C50: 'transparent3d', 0x0E5401E0: 'flat_normal2d',
    0x0E3D1CA8: 'r32_allones2d', 0x0E3D1C60: 'cube_zero', 0x0E3D1C68: 'array6_zero',
    0x0E3D1C70: 'cube_white', 0x0E3D1C78: 'array6_white', 0x0E3D1C80: 'cubearray_white',
    0x0E3D1C88: 'cubearray_zero', 0x0E3D1C90: 'array2_flat_normal', 0x0E3D1CB0: 'white1d256',
}
HEAP = E.HEAP_BASE
ARG_REGS = [X.X86_REG_RDI, X.X86_REG_RSI, X.X86_REG_RDX, X.X86_REG_RCX, X.X86_REG_R8, X.X86_REG_R9]
CALLER_SAVED = set(ARG_REGS + [X.X86_REG_RAX, X.X86_REG_R10, X.X86_REG_R11])

# Native owners already handling callees that receive a default object / its inline view.
KNOWN_CALLEES = {
    0x0092A310: 'bind setter: [obj+28h] -> ctx+40 view slot; stock draw copies reach startup_reader_chokes',
    0x00C87990: 'refcount release (+46h) of a registry backing; teardown',
    0x0092E0D0: 'bind-slot release of E780 blocks (row180 c06c09: no view dereference)',
    0x01BCA490: 'texfamily sampled view (native backing arm)',
    0x01BC9780: 'texfamily texture view of native backing',
}
# RecordResourceAccessBookkeeping 0023F890: every caller gates on (u16)([obj+12h] - 1) < [E7BBC50]
# (e.g. 02D75874, 036B0254); registry default objects carry id 0, so the call is skipped.
# __cxa_guard_acquire / __cxa_guard_release PLT stubs: the tracked register is only a live-over.
ABI_NOISE = {0x08F66530, 0x08F66540}
# Stock writers whose stores the arena NOPs and this owner republishes.
OWNER_STORE_FUNCS = {0x01BC4120}
# Engine renderer teardown (docs/history/ps5-startup-default-textures.md, Teardown).
TEARDOWN = [(0x084E5400, 0x084E5900)]


def full64(reg_id):
    """Map 32/16/8-bit regs to their 64-bit parent."""
    return E_REG64.get(reg_id, reg_id)


def _reg64_table():
    md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
    names64 = ['rax', 'rbx', 'rcx', 'rdx', 'rsi', 'rdi', 'rbp', 'rsp'] + ['r%d' % i for i in range(8, 16)]
    sub = {
        'rax': ['eax', 'ax', 'al', 'ah'], 'rbx': ['ebx', 'bx', 'bl', 'bh'], 'rcx': ['ecx', 'cx', 'cl', 'ch'],
        'rdx': ['edx', 'dx', 'dl', 'dh'], 'rsi': ['esi', 'si', 'sil'], 'rdi': ['edi', 'di', 'dil'],
        'rbp': ['ebp', 'bp', 'bpl'], 'rsp': ['esp', 'sp', 'spl'],
    }
    for i in range(8, 16):
        sub['r%d' % i] = ['r%dd' % i, 'r%dw' % i, 'r%db' % i]
    ids = {}
    for r in range(1, X.X86_REG_ENDING):
        n = md.reg_name(r)
        if n:
            ids[n] = r
    t = {}
    for p in names64:
        for s in sub[p] + [p]:
            if s in ids:
                t[ids[s]] = ids[p]
    return t


E_REG64 = _reg64_table()


def regs_written(ins):
    try:
        _, w = ins.regs_access()
    except cs.CsError:
        return set()
    return {full64(r) for r in w}


def mem_ops(ins):
    return [op for op in ins.operands if op.type == X.X86_OP_MEM]


def analyse_load(insns, k, reg, kind_root):
    """Forward linear scan from insns[k] (which loaded `reg` with the object / heap base)."""
    tags = collections.OrderedDict()
    roles = {full64(reg): kind_root}  # reg -> role
    calls = []
    for ins in insns[k + 1:k + 64]:
        m = ins.mnemonic
        if m in ('ret', 'ud2', 'int3') or m.startswith('jmp'):
            if m.startswith('jmp') and ins.operands and ins.operands[0].type == X.X86_OP_IMM:
                tags['tail:%X' % ins.operands[0].imm] = 1
            break
        if not roles:
            break
        ops = ins.operands
        # memory uses through tracked roles
        for op in mem_ops(ins):
            base = full64(op.mem.base) if op.mem.base else 0
            idx = full64(op.mem.index) if op.mem.index else 0
            r = roles.get(base)
            if r is None and roles.get(idx) == 'heap':
                tags['heap-as-index-scale'] = 1
            if r is None:
                continue
            d = op.mem.disp
            if m == 'lea':
                tags['%s-addr+%X' % (r, d)] = 1
                continue
            if r == 'obj':
                tags['obj+%X' % d] = 1
            elif r == 'view':
                tags['view+%X' % d] = 1
            elif r == 'tsharp':
                tags['tsharp-deref+%X' % d] = 1
            elif r == 'heap':
                tags['heap-deref+%X' % d] = 1
            elif r == 'heapaddr':
                tags['heapaddr-deref+%X' % d] = 1
            elif r == 'idx':
                tags['idx-as-pointer'] = 1
        # stores of tracked regs to memory
        if m.startswith('mov') and len(ops) == 2 and ops[0].type == X.X86_OP_MEM and ops[1].type == X.X86_OP_REG:
            r = roles.get(full64(ops[1].reg))
            if r:
                t = E.rip_target(ins)
                tags['store-%s%s' % (r, ':%X' % t if t else '')] = 1
        # null checks
        if m in ('test', 'cmp') and len(ops) == 2:
            a = ops[0]
            if a.type == X.X86_OP_REG and roles.get(full64(a.reg)) in ('obj', 'view', 'tsharp'):
                tags['nullchk-%s' % roles[full64(a.reg)]] = 1
        # arithmetic on tracked regs
        if m == 'sub' and len(ops) == 2 and ops[0].type == X.X86_OP_REG:
            dst = full64(ops[0].reg)
            src_heap = (ops[1].type == X.X86_OP_REG and roles.get(full64(ops[1].reg)) == 'heap') or \
                       (ops[1].type == X.X86_OP_MEM and E.rip_target(ins) == HEAP)
            if src_heap:
                roles[dst] = 'heapdiff'
                tags['heap-sub'] = 1
                continue
        if m == 'shr' and len(ops) == 2 and ops[0].type == X.X86_OP_REG and roles.get(full64(ops[0].reg)) == 'heapdiff':
            if ops[1].type == X.X86_OP_IMM and ops[1].imm == 5:
                roles[full64(ops[0].reg)] = 'idx'
                tags['heap-index'] = 1
                continue
        if m in ('add', 'lea') and len(ops) == 2 and ops[0].type == X.X86_OP_REG:
            dst = full64(ops[0].reg)
            srcs = []
            if ops[1].type == X.X86_OP_REG:
                srcs.append(roles.get(full64(ops[1].reg)))
            for op in mem_ops(ins):
                if m == 'lea':
                    srcs += [roles.get(full64(op.mem.base)) if op.mem.base else None,
                             roles.get(full64(op.mem.index)) if op.mem.index else None]
            if m == 'add':
                srcs.append(roles.get(dst))
            if 'heap' in srcs:
                roles[dst] = 'heapaddr'
                tags['heap-add (index->address)'] = 1
                continue
        if m == 'call':
            tgt = ops[0].imm if ops and ops[0].type == X.X86_OP_IMM else None
            passed = [(i, roles.get(a)) for i, a in enumerate(ARG_REGS) if roles.get(a)]
            if passed:
                for i, r in passed:
                    calls.append((tgt, i, r))
                    tags['arg%d-%s->%s' % (i, r, ('%X' % tgt) if tgt else 'indirect')] = 1
            for r in CALLER_SAVED:
                roles.pop(r, None)
            continue
        if m.startswith('cmov') and len(ops) == 2 and ops[0].type == X.X86_OP_REG:
            dst = full64(ops[0].reg)
            src = roles.get(full64(ops[1].reg)) if ops[1].type == X.X86_OP_REG else None
            if src and dst not in roles:
                roles[dst] = src  # conditional: one arm carries the tracked value
            continue  # a cmov never removes the tracked value from the other arm
        # register-to-register moves / role creation from loads
        if m.startswith('mov') and len(ops) == 2 and ops[0].type == X.X86_OP_REG:
            dst = full64(ops[0].reg)
            if ops[1].type == X.X86_OP_REG and m == 'mov':
                r = roles.get(full64(ops[1].reg))
                if r:
                    roles[dst] = r
                    continue
            if ops[1].type == X.X86_OP_MEM:
                op = ops[1]
                base = full64(op.mem.base) if op.mem.base else 0
                r = roles.get(base)
                if r == 'slotptr' and op.mem.disp == 0 and not op.mem.index:
                    roles[dst] = 'obj'
                    tags['slotptr-deref'] = 1
                    continue
                if r == 'obj' and op.mem.disp == 0x28 and not op.mem.index:
                    roles[dst] = 'view'
                    continue
                if r == 'view' and op.mem.disp == 0x18 and not op.mem.index:
                    roles[dst] = 'tsharp'
                    continue
                if E.rip_target(ins) == HEAP:
                    roles[dst] = 'heap'
                    continue
        for w in regs_written(ins):
            roles.pop(w, None)
    return list(tags), calls


def site_instruction(elf, site, target):
    f = elf.func(site)
    if not f:
        return None, None, None
    insns = elf.insns(*f)
    for k, ins in enumerate(insns):
        if ins.address <= site < ins.address + ins.size and E.rip_target(ins) == target:
            return f, insns, k
    return f, insns, None


def hexes(text):
    return {int(h, 16) for h in re.findall(r'\b(?:0x)?([0-9A-Fa-f]{8})\b', text)}


def menu_evidence(elf):
    funcs = collections.defaultdict(set)
    tree = subprocess.run(['git', '-C', str(MAIN), 'show', 'rendermap/r21-p16:target/census/menu-path-tree.tsv'],
                          capture_output=True, text=True).stdout
    for row in csv.DictReader(tree.splitlines(), delimiter='\t'):
        for col, label in (('path', 'menu-tree:path'), ('call_chain', 'menu-tree:chain'),
                           ('static_root_paths', 'menu-tree:static')):
            for a in hexes(row.get(col) or ''):
                f = elf.func(a)
                if f:
                    funcs[f[0]].add(label)
    with open(CENSUS / 'menu-x1-observed-producers.tsv') as fh:
        for row in csv.DictReader(fh, delimiter='\t'):
            f = elf.func(int(row['producer_va'], 16))
            if f:
                funcs[f[0]].add('menu-x1-observed')
    with open(CENSUS / 'r52-u7-rows.tsv') as fh:
        for row in csv.DictReader(fh, delimiter='\t'):
            for col in ('caller', 'registrar', 'callback'):
                f = elf.func(int(row[col], 16))
                if f:
                    funcs[f[0]].add('r52-u7-row')
    log = (MAIN / 'target/ps5-menu-r52-witness-b.log').read_text(errors='replace')
    for m in re.finditer(r'R25W pkg=\S+ site=([0-9A-F]{8})', log):
        f = elf.func(int(m.group(1), 16))
        if f:
            funcs[f[0]].add('r52-witness-b R25W')
    for m in re.finditer(r'"elf":"0x([0-9a-f]+)"', log):
        f = elf.func(int(m.group(1), 16))
        if f:
            funcs[f[0]].add('r52-witness-b stop rip')
    with open(CENSUS / 'r53-gates-master.tsv', encoding='utf-8', errors='replace') as fh:
        for row in csv.DictReader(fh, delimiter='\t'):
            if row.get('reached_on_menu') == 'yes':
                try:
                    f = elf.func(int(row['site_elf'], 16))
                except (TypeError, ValueError):
                    continue
                if f:
                    funcs[f[0]].add('r53-master reached_on_menu=yes')
    for m in re.finditer(r'"returns":\[([^\]]*)\]', log):
        for r in re.findall(r'0x([0-9a-f]+)', m.group(1)):
            f = elf.func(int(r, 16) - 0x400000 - 1)
            if f:
                funcs[f[0]].add('r52-witness-b stop chain')
    return funcs


def prior_status():
    """Function-level prior statuses from earlier gate tables (closed/open/witness/offmenu)."""
    st = collections.defaultdict(collections.Counter)
    for p in sorted(CENSUS.glob('r*-gates-*.tsv')):
        if p.name == OUT.name:
            continue
        try:
            with open(p, encoding='utf-8', errors='replace') as fh:
                for row in csv.DictReader(fh, delimiter='\t'):
                    fn = (row.get('function') or '')[:8]
                    if re.fullmatch(r'[0-9A-Fa-f]{8}', fn) and row.get('fix_status'):
                        st[int(fn, 16)][row['fix_status']] += 1
        except (csv.Error, KeyError):
            continue
    return st


CPU_SAFE = re.compile(r'^(obj\+(28|46|0|8|C|E|10|38|3C|40|48|4C|4E|50|3A|30)|view\+(18|8|10|0|12|16)|nullchk-.*|heap-sub|'
                      r'heap-index|store-(obj|view|idx|tsharp).*|obj-addr\+.*|view-addr\+.*|tail:.*)$')


def classify(kind, tags, calls, func, menu, prior):
    """Return (fix_status, owner, condition, note)."""
    in_menu = func in menu
    bad = []
    for t in tags:
        if t.startswith(('tsharp-deref', 'heap-deref', 'heapaddr-deref', 'idx-as-pointer', 'heap-as-index')):
            bad.append(t)
    unknown_calls = [(t, i, r) for t, i, r in calls
                     if t not in KNOWN_CALLEES and t not in ABI_NOISE
                     and not (t == 0x0023F890 and 'obj+12' in tags)]
    if kind == 'store':
        if func in OWNER_STORE_FUNCS:
            return 'closed', 'default_slots::publish_default_slot', 'stock store NOPed by arena', \
                'owner writes the slot with the stock-shaped object at the same point'
        if any(a <= func < b for a, b in TEARDOWN):
            return 'offmenu', 'stock (kept)', 'renderer teardown', 'CPU zeroing after 00C87990 release'
        return 'closed', 'stock (kept)', 'CPU store of a slot', 'store of an engine object pointer; no console word'
    if bad:
        cond = 'console-word use: ' + ','.join(bad)
        if in_menu:
            return 'open', 'unlowered', cond, 'menu evidence: ' + ';'.join(sorted(menu[func]))
        if any(a <= func < b for a, b in TEARDOWN) or prior.get(func, {}).get('offmenu'):
            return 'offmenu', 'unlowered', cond, 'prior offmenu evidence / teardown'
        return 'witness', 'unlowered', cond, 'no menu evidence for the function; needs a witness hit before lowering'
    if unknown_calls:
        cond = 'object/view/index passed to ' + ','.join(
            '%s(arg%d %s)' % (('%08X' % t) if t else 'indirect', i, r) for t, i, r in unknown_calls)
        note = 'CPU object is stock-shaped; callee consumer not yet mapped'
        if in_menu:
            return 'witness', 'default_slots (CPU object) + callee unmapped', cond, note + '; menu evidence: ' + ';'.join(sorted(menu[func]))
        if prior.get(func, {}).get('offmenu'):
            return 'offmenu', 'default_slots (CPU object)', cond, note + '; prior offmenu evidence'
        return 'witness', 'default_slots (CPU object) + callee unmapped', cond, note
    owner = 'default_slots (stock-shaped object, registry token)'
    note = 'CPU-only window'
    if 'heap-index' in tags:
        owner += ' + default_slots::resolve_heap_index'
        note = 'index dword is a CPU value derived from a registry token; native binders resolve it with resolve_heap_index'
    return 'closed', owner, ','.join(tags) or 'load only', note


def main():
    elf = E.Elf()
    refs = json.loads((CENSUS / 'r53-default-slot-refs.json').read_text())
    menu = menu_evidence(elf)
    prior = prior_status()
    rows = []
    jobs = [(int(s, 16), int(v, 16)) for s, vs in refs['hits'].items() for v in vs]
    jobs += [(HEAP, int(v, 16)) for v in refs['heap']]
    for target, site in jobs:
        f, insns, k = site_instruction(elf, site, target)
        name = SLOTS.get(target, 'heap_base')
        base = dict(pkg='z1', root='%08X %s' % (target, name), site_elf='0x%08X' % site)
        if f is None or k is None:
            rows.append(dict(base, function='%08X' % f[0] if f else '-', kind='not-an-instruction',
                             owner='-', condition='raw displacement hit without a rip-relative operand',
                             stock_evidence='eh_frame bounds + capstone', observed_or_static='static',
                             fix_status='closed', note='false positive of the byte census',
                             reached_on_menu='n/a'))
            continue
        ins = insns[k]
        ops = ins.operands
        if ops and ops[0].type == X.X86_OP_MEM and E.rip_target(ins) == target and ins.mnemonic.startswith('mov'):
            kind, tags, calls = 'store', ['store:%s' % ins.op_str], []
        elif ins.mnemonic in ('mov', 'movq') and ops[0].type == X.X86_OP_REG:
            kind = 'heap-load' if target == HEAP else 'slot-load'
            tags, calls = analyse_load(insns, k, ops[0].reg, 'heap' if target == HEAP else 'obj')
        elif ins.mnemonic == 'sub' and target == HEAP:
            kind, tags, calls = 'heap-sub', ['heap-sub'], []
            if k + 1 < len(insns) and insns[k + 1].mnemonic == 'shr':
                tags.append('heap-index')
        elif ins.mnemonic == 'cmp':
            kind, tags, calls = 'slot-cmp', ['nullchk-obj'], []
        elif ins.mnemonic == 'lea':
            kind = 'slot-address'
            tags, calls = analyse_load(insns, k, ops[0].reg, 'slotptr')
        elif ins.mnemonic in ('vbroadcastsd', 'vmovsd', 'vpbroadcastq', 'vmovq', 'movq', 'movsd'):
            kind, tags, calls = 'slot-vector-copy', ['vector-copy:%s' % ins.op_str], []
        else:
            kind, tags, calls = 'other:%s' % ins.mnemonic, [ins.mnemonic], []
        if 0x01BC4D9C <= site < 0x01BC4E60:
            status, owner, cond, note = ('closed', 'skylinevice_publish_default_tail + default_slots::publish_tail_consumers',
                                         'stock tail window replaced by the arena (01BD4D9C..01BD4E60 PE)',
                                         'owner writes 0E3D1CB8..CCC indices and 0E3D1CD0 view from the published objects')
            rows.append(dict(base, function='%08X' % f[0], kind=kind if 'kind' in dir() else 'tail', owner=owner,
                             condition=cond, stock_evidence='%08X %s %s' % (ins.address, ins.mnemonic, ins.op_str),
                             observed_or_static='static', fix_status=status, note=note,
                             reached_on_menu='yes' if f[0] in menu else 'unknown'))
            continue
        status, owner, cond, note = classify(kind.split('-')[0] if kind == 'store' else kind, tags, calls,
                                             f[0], menu, prior)
        if kind == 'slot-address' and 'slotptr-deref' not in tags:
            status, owner, cond, note = ('witness', 'unlowered', 'slot address escapes (lea)',
                                         'address-taken slot; consumer of the pointer-to-slot not mapped')
        if kind == 'slot-vector-copy':
            status, owner, cond, note = ('witness', 'default_slots (CPU object)', 'slot pointer copied through a vector register',
                                         'object pointer copied into a table; table readers are generic texture-object readers (not individually mapped)')
        rows.append(dict(base, function='%08X' % f[0], kind=kind, owner=owner, condition=cond,
                         stock_evidence='%08X %s %s; window: %s' % (ins.address, ins.mnemonic, ins.op_str,
                                                                   ' '.join(tags)[:300]),
                         observed_or_static='observed' if 'r52-witness-b stop chain' in menu.get(f[0], ()) or
                         'r52-witness-b R25W' in menu.get(f[0], ()) or 'menu-x1-observed' in menu.get(f[0], ())
                         else 'static',
                         fix_status=status, note=note,
                         reached_on_menu='yes' if f[0] in menu else 'unknown'))
    cols = ['pkg', 'root', 'site_elf', 'function', 'kind', 'owner', 'condition', 'stock_evidence',
            'observed_or_static', 'fix_status', 'note', 'reached_on_menu']
    with open(OUT, 'w', newline='', encoding='utf-8') as fh:
        w = csv.DictWriter(fh, cols, delimiter='\t', lineterminator='\n')
        w.writeheader()
        for r in sorted(rows, key=lambda r: (r['fix_status'] != 'open', r['fix_status'], r['site_elf'])):
            w.writerow(r)
    summary = collections.Counter((r['root'].split()[0] == '%08X' % HEAP and 'heap' or 'slot', r['fix_status'])
                                  for r in rows)
    menu_rows = collections.Counter(r['fix_status'] for r in rows if r['reached_on_menu'] == 'yes')
    js = dict(total=len(rows), by_class={'%s/%s' % k: v for k, v in sorted(summary.items())},
              menu_rows=dict(menu_rows), menu_functions=len(menu))
    (CENSUS / 'r53-gates-z1.summary.json').write_text(json.dumps(js, indent=1))
    print(json.dumps(js, indent=1))


if __name__ == '__main__':
    main()
