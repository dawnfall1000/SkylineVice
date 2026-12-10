"""Extension of scan.py (census completion).  Called by scan.py after main().  READ-ONLY on the repo.
Adds: F2 re-delimitation (flush entries by deferred-count loads, tail kinds), F3 sub-families (what each packet encodes),
F5 pattern variants, ProcessDeferredRendererOperations typed-op table, residual site -> family/kind/domain, the function
table (renderer vs game core, caller classes) and the new self-check (every import site inside a listed function)."""
import os, re, csv, json, struct, bisect, collections, sys
HERE = os.path.dirname(os.path.abspath(__file__))
CTXMAP = r'D:/SkylineVice/target/wk-ctxmap'
RMAP = r'D:/SkylineVice/docs/engine/renderer-decomp/renderer-map.tsv'
NAMES = r'D:/SkylineVice/_decomp-text/ps5-retail/names.tsv'

# ------------------------------------------------------------------ import kinds (semantics: boundary.tsv + AGC packet names)
SYNC = {'CbReleaseMem', 'DcbEventWrite', 'AcbEventWrite', 'DcbAcquireMem', 'AcbAcquireMem', 'AcquireMemSetEngine', 'DcbWaitRegMem',
        'AcbWaitRegMem', 'DcbWriteData', 'AcbWriteData', 'DcbDmaData', 'DcbStallCommandBufferParser', 'DcbWaitUntilSafeForRendering',
        'DcbContextStateOp_0100', 'DcbSetFlip'}
REGW = {'CbSetShRegisterRangeDirect', 'CbSetShRegistersDirect', 'DcbSetShRegistersIndirect', 'DcbSetCxRegistersIndirect',
        'DcbSetUcRegistersIndirect', 'DcbSetCxRegisterDirect', 'DcbSetUcRegisterDirect', 'SetCxRegIndirectPatchSetAddress',
        'SetCxRegIndirectPatchAddRegisters', 'SetUcRegIndirectPatchSetAddress', 'SetUcRegIndirectPatchAddRegisters'}
DISP = {'CbDispatch', 'AcbDispatchIndirect', 'DcbDispatchIndirect', 'DcbDrawIndirect', 'DcbDrawIndexAuto', 'DcbDrawIndex',
        'DcbDrawIndexIndirect', 'DcbSetBaseIndirectArgs', 'DcbSetNumInstances', 'DcbSetIndexBuffer', 'DcbSetIndexCount', 'DcbSetIndexSize_0600'}
CREATE = {'CreateShader', 'CreatePrimState', 'CreateInterpolantMapping_10000', 'GetFusedShaderSize_0080', 'FuseShaderHalves_0200',
          'DriverRegisterResource', 'DriverRegisterOwner'}
DEVINIT = {'Init_0090', 'GetRegisterDefaults2', 'GetRegisterDefaults2Internal', 'GetIsTrinityMode', 'DriverSetTFRing', 'DriverSetHsOffchipParam'}
SUBMIT = {'DriverSubmitDcb', 'DriverSubmitAcb', 'QueueEndOfPipeActionPatchAddress', 'QueueEndOfPipeActionPatchData', 'RewindPatchSetRewindState', 'SuspendPoint'}
ROLL_ENC = {'DcbJump', 'AcbJump', 'DcbCondExec', 'AcbCondExec', 'CondExecPatchSetEnd', 'AsyncCondExecPatchSetEnd', 'JumpPatchSetTarget_0300',
            'SetNop', 'CbNop', 'DcbRewind'}
def kind_of(n):
    if n.startswith('VO_'): return 'videoout'
    if n.endswith('GetSize') or n == 'CbNopGetSize': return 'size getter'
    if n in SYNC: return 'sync/label'
    if n in REGW: return 'encoder:register write'
    if n in DISP: return 'encoder:draw/dispatch'
    if n in ROLL_ENC: return 'encoder:segment/condexec'
    if n in CREATE: return 'resource creation'
    if n in DEVINIT: return 'device init'
    if n in SUBMIT: return 'submission'
    return 'other'

def run(S, R):
    SITES, SITE_AT, COPIES, E = S.SITES, S.SITE_AT, S.COPIES, S.E
    mem_of, regs_rw, imp_calls, get_func, func_range_of = S.mem_of, S.regs_rw, S.imp_calls, S.get_func, S.func_range_of
    owner, in_copy, in_ref, resid, ldset, rcat = R['owner'], R['in_copy'], R['in_ref'], R['resid'], R['local_dcb'], R['rcat']
    OUT = {}
    names = {}
    for l in open(NAMES, encoding='utf8', errors='replace'):
        p = l.rstrip('\r\n').split('\t')
        try: names[int(p[0], 16)] = p[1]
        except Exception: pass
    fname = lambda a: S.FUNC_NAME.get(a) or names.get(a) or (func_range_of(a) or (0, 0, ''))[2]

    # ============================================================ F2 revised: flush entries = loads of ctx+0x1E690 (deferred count)
    f2 = []   # entries
    fs_with = {r['func']: (r['func'], r['func_end']) for r in SITES}
    TAILS = {'CbDispatch': 'dispatch', 'DcbDrawIndirect': 'draw-indirect', 'DcbDrawIndexIndirect': 'draw-indexindirect',
             'DcbDrawIndexAuto': 'draw-auto', 'DcbDrawIndex': 'draw-indexed', 'DcbDispatchIndirect': 'dispatch-indirect'}
    funcs_f2 = {c['func'] for c in COPIES if c['family'] == 'F2'}
    for fs in sorted(funcs_f2):
        k = func_range_of(fs); f = get_func(k[0], k[1]); blocks, succ, pred = f.build(); ci = imp_calls(f)
        loads = [i for i in f.ins if i.mnemonic == 'mov' and (m := mem_of(i)) and m.mem.disp == S.D_DEFER_CNT and i.operands[0].type == S.X86_OP_REG]
        lblk = {f.blk_of(x.address) for x in loads}
        for ld in loads:
            b0 = f.blk_of(ld.address); q = [b0]; seen = {b0}; tail = None; n = 0; sh = None
            while q and n < 900 and tail is None:
                x = q.pop(0); n += 1
                for i in f.block_ins(x):
                    if i.address <= ld.address and x == b0: continue
                    nm = ci.get(i.address)
                    if nm == 'DcbSetShRegistersIndirect' and sh is None: sh = i.address
                    if nm in TAILS and sh is not None: tail = (i.address, TAILS[nm]); break
                if tail: break
                for t in succ[x]:
                    if t not in seen and t not in lblk: seen.add(t); q.append(t)
            f2.append(dict(func=fs, entry=f.block_range(b0)[0], defer_load=ld.address, shreg=sh, tail=tail))
    OUT['f2_entries'] = f2
    with open(os.path.join(HERE,'f2_entries.tsv'),'w') as fo:
        fo.write('func\tname\tentry_block\tdefer_load\tfirst_DcbSetShRegistersIndirect\ttail_site\ttail_kind\n')
        for x in f2: fo.write('%08X\t%s\t%08X\t%08X\t%s\t%s\t%s\n'%(x['func'],fname(x['func']),x['entry'],x['defer_load'],'%08X'%x['shreg'] if x['shreg'] else '-','%08X'%x['tail'][0] if x['tail'] else '-',x['tail'][1] if x['tail'] else 'none(flush-only)'))

    # ============================================================ F5 variants (ctx source, distance, arg sources)
    f5 = [c for c in COPIES if c['family'] == 'F5']
    var = collections.Counter(); bare = []; f5rows = []
    for c in f5:
        f = c['f']; ins = f.ins
        if c['kind'] == 'bare-call':
            k = f.byaddr[c['anchor']]
            near = [i for i in ins[max(0, k - 12):k]]
            bare.append((c['func'], c['anchor'], ' ; '.join('%s %s' % (i.mnemonic, i.op_str) for i in near[-6:])))
            var[('bare', '', '', '')] += 1; continue
        st = f.byaddr[c['entry']]; k = f.byaddr[c['anchor']]
        sm = mem_of(ins[st]); base = ins[st].reg_name(sm.mem.base)
        # ctx register source: look back <=8 insns from the store for a write of that register
        src = 'live-reg'
        for w in reversed(ins[max(0, st - 8):st]):
            R_, W_ = regs_rw(w)
            if S.canon(base) in W_:
                mm = mem_of(w)
                src = 'reload-stack' if (mm and S.canon(w.reg_name(mm.mem.base)) in ('rbp', 'rsp')) else ('reload-mem' if mm else 'move-reg'); break
        # rdx (record) source, rdi source
        a = {}
        for w in reversed(ins[st:k]):
            R_, W_ = regs_rw(w)
            for r in ('rdi', 'rdx'):
                if r in W_ and r not in a:
                    mm = mem_of(w)
                    a[r] = 'rip-rel' if (mm and w.reg_name(mm.mem.base) == 'rip') else ('stack' if (mm and S.canon(w.reg_name(mm.mem.base)) in ('rbp', 'rsp')) else ('mem' if mm else ('lea' if w.mnemonic == 'lea' else 'reg')))
        nins = k - st
        key = (src, 'n=%s' % ('<=4' if nins <= 4 else '<=8' if nins <= 8 else '<=12' if nins <= 12 else '>12'), 'rdx=' + a.get('rdx', '-'), 'rdi=' + a.get('rdi', '-'))
        var[key] += 1
        c['f5var'] = '|'.join(key[1:]) + '|ctx=' + src
    OUT['f5_variants'] = var; OUT['f5_bare'] = bare

    # ============================================================ F3 sub-families (what each anchor encodes) [R for imports / counts, I for naming]
    def arg_src(f, a):
        k = f.byaddr[a]; out = {}
        for w in reversed(f.ins[max(0, k - 30):k]):
            if w.mnemonic in ('call', 'jmp'): break
            R_, W_ = regs_rw(w)
            for r in ('rdi', 'rsi', 'rdx', 'rcx', 'r8', 'r9'):
                if r in W_ and r not in out and w.mnemonic in ('mov', 'lea', 'xor', 'movabs', 'movzx', 'movsxd', 'add', 'sub', 'or', 'shl'):
                    out[r] = (w.mnemonic, w.op_str)
        return out
    def imm_of(x):
        if x is None: return None
        m = re.match(r'[a-z0-9]+, (0x[0-9a-f]+|\d+)$', x[1])
        if x[0] == 'xor': return 0
        return int(m.group(1), 0) if (x[0] == 'mov' and m) else None
    f3sub = collections.Counter()
    for c in COPIES:
        if c['family'] != 'F3': continue
        f = c['f']; kind = c['kind']
        if kind.startswith('F3a'): sub = 'F3-UD-payload (SH user-data range + packet-payload patch)'
        elif kind.startswith('F3b'):
            a = c['anchor']; nm = SITE_AT[a]['imp']; ar = arg_src(f, a)
            if nm == 'CbSetShRegistersDirect': sub = 'F3-SHPAIRS (SH register pair list from the bound shader object)'
            else:
                cnt = imm_of(ar.get('rcx')); reg = imm_of(ar.get('rsi'))
                sub = 'F3-UD-range const count=%s' % cnt if cnt is not None else 'F3-UD-range computed count (shadow range)'
                if reg in (0x82, 0x102, 0x242): sub += ' fixedreg=0x%x' % reg
        else:
            imps = set(c['notes'].split(','))
            if 'DcbDrawIndirect' in imps or 'DcbDrawIndexIndirect' in imps: sub = 'F3-DRAW-indirect (base args + indirect draw)'
            elif 'DcbDrawIndexAuto' in imps: sub = 'F3-DRAW-auto (instances + draw auto)'
            elif 'DcbDrawIndex' in imps or 'DcbSetIndexBuffer' in imps: sub = 'F3-DRAW-indexed (index buffer/count + draw)'
            elif 'DcbDispatchIndirect' in imps: sub = 'F3-DISPATCH-indirect'
            elif 'DcbSetUcRegisterDirect' in imps: sub = 'F3-UC-register (single UC reg)'
            else: sub = 'F3-DRAW-other'
        c['f3sub'] = sub; f3sub[sub] += 1
    OUT['f3_sub'] = f3sub

    # ============================================================ ProcessDeferredRendererOperations typed-op table (from disasm, see report)
    PDO = 0x227E0
    def pdo_op(a):   # [R] ranges verified by CFG walk from the jump-table targets + docs/history/ps5-command-span-admission.md
        if 0x22F1F <= a <= 0x23740 or a in (0x23FDF, 0x31959): return 'common:range-record sync (flags bits 0-11)'
        if 0x27000 <= a < 0x29000: return 'op5 (23C01): conditional draw / logical clear, copy 28214..28F9x'
        if 0x2B000 <= a < 0x2C800: return 'op3 (23AE4): conditional draw, copy 2B255..2C481'
        if 0x2E000 <= a < 0x30000: return 'op6 (23F08): conditional draw + DmaData zero-fill, copy 2E3C6..2F9AC'
        if 0x38000 <= a < 0x39000: return 'op4 (2374A): depth/stencil metadata compute 381BB..38443'
        if 0x40800 <= a < 0x41000: return 'op2 (23A54): DCC retile compute 408F8..4098A'
        if 0x45000 <= a < 0x46000: return 'op6 (23F08): SetNop of the CondExec pair (2E3C6/2F859)'
        return 'unassigned'
    pdo_sites = collections.Counter(pdo_op(r['site']) for r in SITES if r['func'] == PDO)
    OUT['pdo'] = pdo_sites

    # ============================================================ site -> family / kind / domain
    def domain(fn, nm):
        if re.search(r'Psr', nm or ''): return 'rt-builder'
        if re.search(r'Toolkit|toolkit', nm or '') or fn == 0x1340: return 'toolkit-program'
        return 'engine'
    def new_family(r):
        n = r['imp']; k = kind_of(n)
        if r['site'] in ldset or (r['func'] in lfuncs and (k == 'encoder:segment/condexec' or n == 'CbNopGetSize')): return 'F6'
        if r['func'] == PDO: return 'F9-PDO'
        if r['func_name'] and re.search(r'Toolkit|DispatchToolkit', r['func_name'] or '') and k.startswith('encoder:'): return 'F10-toolkit-use'
        return {'videoout': 'F13-videoout', 'size getter': 'F12-sizegetter', 'sync/label': 'F7-sync-label', 'encoder:register write': 'F8-regwrite',
                'encoder:draw/dispatch': 'F11-draw-dispatch', 'encoder:segment/condexec': 'F6' if r['site'] in ldset else 'F14-segment-submit',
                'resource creation': 'F15-resource-creation', 'device init': 'F16-device-init', 'submission': 'F14-segment-submit'}.get(k, 'F17-other')
    lfuncs = {SITE_AT[x]['func'] for x in ldset if x in SITE_AT}
    site_rows = []
    for r in SITES:
        s = r['site']
        if s in owner:
            c = owner[s]; fam = c['family']; sub = c.get('f3sub', '')
        elif r['func'] in S.REF_BODIES and s not in owner:
            fam = 'REF'; sub = S.REF_BODIES[r['func']]
        else:
            fam = new_family(r); sub = ''
            if fam == 'F9-PDO': sub = pdo_op(s)
        site_rows.append(dict(site=s, imp=r['imp'], kind=kind_of(r['imp']), family=fam, sub=sub, func=r['func'], fname=r['func_name'], domain=domain(r['func'], r['func_name']),
                              copy=(owner[s]['id'] if s in owner else '')))
    OUT['site_rows'] = site_rows

    # ============================================================ function table
    ctxscan = {}
    try:
        for l in open(os.path.join(CTXMAP, 'ctxscan.jsonl')):
            d = json.loads(l); ctxscan[d['f']] = d
    except Exception: pass
    rmap = {}
    try:
        for d in csv.DictReader(open(RMAP, encoding='utf8'), delimiter='\t'): rmap[int(d['func'], 16)] = d
    except Exception: pass
    F = collections.OrderedDict()
    def ent(fs):
        if fs not in F: F[fs] = dict(addr=fs, name=fname(fs), fam=collections.Counter(), sites=collections.Counter(), kinds=collections.Counter(), size=0)
        return F[fs]
    for c in COPIES: ent(c['func'])['fam'][c['family']] += 1
    for sr in site_rows:
        e = ent(sr['func']); e['sites'][sr['imp']] += 1; e['kinds'][sr['kind']] += 1; e['fam'][('s:' + sr['family'])] += 1
    for fs, e in F.items():
        k = func_range_of(fs); e['size'] = (k[1] - k[0]) if k else 0
    # callers from wk-ctxmap/edges.tsv (direct call/jmp edges, all functions)
    callers = collections.defaultdict(lambda: collections.Counter())
    try:
        with open(os.path.join(CTXMAP, 'edges.tsv')) as fe:
            for l in fe:
                a, b, k = l.rstrip('\r\n').split('\t')
                bi = int(b, 16)
                if bi in F: callers[bi][int(a, 16)] += 1
        have_edges = True
    except Exception: have_edges = False
    # data (function-pointer) references: 8-byte aligned qwords in non-executable PT_LOAD segments equal to a function start
    targets = set(F); dref = collections.Counter()
    for v, fsz, off, ms, fl in E.segs:
        if fl & 1: continue
        E.f.seek(off); buf = E.f.read(fsz & ~7)
        mv = memoryview(buf).cast('Q')
        for q in mv:
            if q in targets: dref[q] += 1
    OUT['dref'] = dref
    KCLASS = {'videoout': 'PRES'}
    for fs, e in F.items():
        nm = e['name'] or ''; kinds = e['kinds']; fam = e['fam']
        cs = ctxscan.get(fs)
        hascopy = any(fam[x] for x in ('F1', 'F1b', 'F2', 'F4', 'F5'))
        total = sum(kinds.values())
        ev = []
        if total and kinds['videoout'] == total: cls = 'PRES'; ev.append('only VideoOut imports')
        elif re.match(r'LoadEffectStage', nm): cls = 'CORE-direct'; ev.append('effect/material program load calls console CreateShader directly; no ctx use')
        elif hascopy or (cs and (cs.get('strong') or cs.get('tls'))):
            cls = 'R-ctx'; ev.append('uses renderer ctx: ' + ('F-copies %s' % ','.join('%s:%d' % (x, fam[x]) for x in ('F1', 'F1b', 'F2', 'F4', 'F5') if fam[x]) if hascopy else '') + (' ctxscan(strong=%s,tls=%d)' % (cs['strong'], len(cs['tls'])) if cs else ''))
        elif total and (kinds['resource creation'] + kinds['device init'] + kinds['size getter'] == total): cls = 'R-init'; ev.append('only creation/device-init/size-getter imports')
        elif total: cls = 'R-cb'; ev.append('encodes into a caller-supplied command buffer (no ctx access found)')
        else: cls = 'unclassified'
        e['cls'] = cls; e['ev'] = '; '.join(x for x in ev if x)
        e['rmap'] = ('%s/%s' % (rmap[fs]['module'], rmap[fs]['layer'])) if fs in rmap else ''
    # caller classes
    for fs, e in F.items():
        cc = collections.Counter(); ex = []
        for cf, n in callers.get(fs, {}).items():
            if cf in F and cf != fs: cc['in-set:' + F[cf]['cls']] += 1
            elif cf == fs: cc['self'] += 1
            elif cf in ctxscan: cc['outside-set:ctx-user'] += 1; ex.append(cf)
            else: cc['outside-set:no-ctx'] += 1; ex.append(cf)
        if dref.get(fs): cc['data-ptr(vtable/table)'] = dref[fs]
        e['callers'] = cc; e['callers_ex'] = ex
    OUT['F'] = F
    # ============================================================ dump TSVs
    with open(os.path.join(HERE, 'sites.tsv'), 'w', newline='') as fo:
        w = csv.writer(fo, delimiter='\t', lineterminator='\n')
        w.writerow(['site', 'import', 'kind', 'family', 'sub', 'func', 'func_name', 'fn_class', 'domain', 'copy'])
        for sr in sorted(site_rows, key=lambda x: x['site']):
            w.writerow(['%08X' % sr['site'], sr['imp'], sr['kind'], sr['family'], sr['sub'], '%08X' % sr['func'], sr['fname'], F[sr['func']]['cls'], sr['domain'], sr['copy']])
    with open(os.path.join(HERE, 'functions.tsv'), 'w', newline='') as fo:
        w = csv.writer(fo, delimiter='\t', lineterminator='\n')
        w.writerow(['func', 'name', 'bytes', 'class', 'evidence', 'rmap', 'F1', 'F1b', 'F2', 'F3', 'F4', 'F5', 'import_sites', 'site_families', 'callers_total', 'callers_in_set', 'callers_outside_ctx_user', 'callers_outside_no_ctx', 'data_refs', 'boundary_entry', 'outside_callers_sample'])
        for fs, e in sorted(F.items()):
            cc = e['callers']; insrc = sum(v for k, v in cc.items() if k.startswith('in-set')); octx = cc['outside-set:ctx-user']; onc = cc['outside-set:no-ctx']
            sf = collections.Counter({k[2:]: v for k, v in e['fam'].items() if isinstance(k, str) and k.startswith('s:')})
            be = 'yes' if (octx + onc + cc['data-ptr(vtable/table)']) else ('no' if (insrc or cc['self']) else 'no-callers-found')
            w.writerow(['%08X' % fs, e['name'], e['size'], e['cls'], e['ev'], e['rmap'], *[e['fam'][x] for x in ('F1', 'F1b', 'F2', 'F3', 'F4', 'F5')], sum(e['sites'].values()),
                        ' '.join('%s=%d' % kv for kv in sf.most_common()), sum(v for k, v in cc.items() if k != 'data-ptr(vtable/table)' and k != 'self'), insrc, octx, onc, cc['data-ptr(vtable/table)'], be,
                        ' '.join('%08X' % x for x in e['callers_ex'][:6])])
    # ============================================================ self-check (new)
    placed = collections.Counter(); unplaced = []
    for sr in site_rows:
        c = F[sr['func']]['cls']
        if c == 'unclassified': unplaced.append(sr)
        else: placed[c] += 1
    print('=== census2 self-check ===')
    print('import sites %d ; in listed functions %d ; unplaced %d' % (len(site_rows), sum(placed.values()), len(unplaced)))
    print('sites by function class:', dict(placed))
    print('functions listed: %d' % len(F), dict(collections.Counter(e['cls'] for e in F.values())))
    print('sites by new family:', dict(collections.Counter(s['family'] for s in site_rows)))
    print('sites by kind:', dict(collections.Counter(s['kind'] for s in site_rows)))
    print('F2 flush entries (defer-count loads): %d, tails %s' % (len(f2), dict(collections.Counter((x['tail'][1] if x['tail'] else 'none') for x in f2))))
    print('F3 sub-families:', dict(f3sub))
    print('PDO sites by op:', dict(pdo_sites))
    print('F5 variants (n=%d):' % sum(var.values()), var.most_common(12)); print('F5 bare:', len(bare))
    print('boundary entries (callers outside set / data refs):', sum(1 for e in F.values() if e['callers']['outside-set:ctx-user'] + e['callers']['outside-set:no-ctx'] + e['callers']['data-ptr(vtable/table)']), 'edges file used:', have_edges)
    # rewrite copies.tsv: copies (with sub-family / f5 variant) + site rows of the new families
    cols = ['id', 'family', 'func', 'func_name', 'entry', 'exits', 'bytes', 'runs', 'sites', 'regs_at_entry', 'clobbers', 'quality', 'variant', 'patched', 'in_ref_body', 'notes']
    old = list(csv.DictReader(open(os.path.join(HERE, 'copies.tsv')), delimiter='\t'))
    byid = {c['id']: c for c in COPIES}
    with open(os.path.join(HERE, 'copies.tsv'), 'w', newline='') as fo:
        w = csv.writer(fo, delimiter='\t', lineterminator='\n')
        w.writerow(cols + ['subfamily', 'fn_class', 'owner'])
        for r in old:
            c = byid.get(r['id'], {})
            sub = c.get('f3sub', '') or c.get('f5var', '')
            w.writerow([r[k] for k in cols] + [sub, F[int(r['func'], 16)]['cls'], 'renderer function %s (replaced with its entry point)' % r['func']])
        n = 0
        for sr in sorted(site_rows, key=lambda x: x['site']):
            if sr['copy'] or sr['family'] == 'REF' and False: continue
            n += 1
            fam = sr['family']
            w.writerow(['S-%04d' % n, fam, '%08X' % sr['func'], sr['fname'], '%08X' % sr['site'], '', '', '', '%s@%08X' % (sr['imp'], sr['site']), '', '', 'single import site', sr['kind'], '', '', 'domain=%s' % sr['domain'], sr['sub'], F[sr['func']]['cls'], 'renderer function %08X' % sr['func']])

    # ============================================================ RT-builder engine producers (walk callers up through Psr-named functions)
    rt = [fs for fs, e in F.items() if re.search(r'Psr', e['name'] or '')]
    rtroots = collections.defaultdict(set)
    for fs in rt:
        seen = {fs}; q = [fs]
        while q:
            x = q.pop()
            for cf in callers.get(x, {}):
                if cf in seen: continue
                seen.add(cf)
                if re.search(r'Psr', fname(cf) or ''): q.append(cf)
                else: rtroots[fs].add(cf)
    allroots = collections.Counter(cf for v in rtroots.values() for cf in v)
    OUT['rt_roots'] = allroots
    # ============================================================ functions.md
    cnt = collections.Counter(e['cls'] for e in F.values()); scnt = collections.Counter()
    for e in F.values(): scnt[e['cls']] += sum(e['sites'].values())
    L = ['# Functions that contain a console import site or an inlined copy', '',
         'Generated by `scan.py` + `ext2.py` (read-only, `py -3.12 -I scan.py`). One row per function; full machine table: `functions.tsv`; per-site table: `sites.tsv`.',
         'Tags: **[R]** read from code, **[I]** inferred. Callers come from `target/wk-ctxmap/edges.tsv` (direct call/jmp edges, whole text) plus a scan of non-executable segments for 8-byte function pointers (`data` = vtable/table reference; indirect closure is NOT computed).', '',
         '## Classification rule [R evidence, I naming]', '',
         '- **R-ctx** renderer function that uses the context: has an F1/F1b/F2/F4/F5 copy (they all dereference `[fs:0]-0x28` fields) or is in `wk-ctxmap/ctxscan.jsonl` (TLS read of `[fs:0]-0x28` or field access >= `ctx+0x12000`).',
         '- **R-cb** renderer function that encodes into a command buffer handed to it (no context access found): PSR ray-tracing builders, toolkit dispatch helpers, `AcbIf_*`/`DcbIf_*` interface wrappers, local-DCB (F6) closers.',
         '- **R-init** renderer resource/device creation or packet-size caching (no encoding): toolkit bank init, device-state init, interpolant/prim-state builders, `Cache*PacketSizes`.',
         '- **PRES** VideoOut/display functions (only `sceVideoOut*` imports). Not renderer encoding; presentation owner.',
         '- **CORE-direct** game-core-side function that calls a console import directly (effect/material program load calling `CreateShader`); no context use. It is placed (listed) but is a boundary violation: the call must go through the native renderer resource-creation entry [I: by name and absence of ctx access].',
         '- A function is **never** classed game core by the tool when it touches the context: touching it is the definition of renderer code in `renderer-context.md`. Game-core callers are the *outside-set* callers (columns `out-ctx`, `out-noctx`): `out-ctx` = outside the listed set but itself a ctx user (renderer code without a console import, e.g. phase jobs), `out-noctx` = no ctx access found (game-core candidate or ctx-less utility) [I].', '',
         '## Totals', '', '| class | functions | import sites |', '|---|---|---|']
    for c in ('R-ctx', 'R-cb', 'R-init', 'PRES', 'CORE-direct', 'unclassified'): L.append('| %s | %d | %d |' % (c, cnt[c], scnt[c]))
    L += ['| **all** | %d | %d |' % (len(F), sum(scnt.values())), '', 'Unplaced import sites: **%d**.' % len(unplaced), '']
    def row(fs, e):
        cc = e['callers']; insr = sum(v for k, v in cc.items() if k.startswith('in-set'))
        cp = ' '.join('%s%d' % (x, e['fam'][x]) for x in ('F1', 'F1b', 'F2', 'F3', 'F4', 'F5') if e['fam'][x])
        sf = collections.Counter({k[2:]: v for k, v in e['fam'].items() if isinstance(k, str) and k.startswith('s:')})
        sfs = ','.join('%s:%d' % (k.split('-')[0], v) for k, v in sf.most_common())
        return '| %08X | %s | %d | %s | %d %s | %d/%d/%d/%d/%d |' % (fs, e['name'], e['size'], cp, sum(e['sites'].values()), sfs, sum(v for k, v in cc.items() if k not in ('data-ptr(vtable/table)', 'self')), insr, cc['outside-set:ctx-user'], cc['outside-set:no-ctx'], cc['data-ptr(vtable/table)'])
    for c, title in (('R-ctx', 'R-ctx: renderer functions using the context'), ('R-cb', 'R-cb: renderer encoders on a supplied command buffer'), ('R-init', 'R-init'), ('PRES', 'PRES'), ('CORE-direct', 'CORE-direct (game-core side, direct console call)')):
        L += ['## ' + title, '', '`site families` = F1..F17 codes (see families.md); callers = total/in-set/out-ctx/out-noctx/data-ptr.', '', '| func | name | bytes | copies (F1 F1b F2 F3 F4 F5) | sites by family | callers t/in/oc/on/d |', '|---|---|---|---|---|---|']
        for fs, e in sorted(F.items()):
            if e['cls'] == c: L.append(row(fs, e))
        L.append('')
    L += ['## Engine producers of the RT-builder (PSR) group [R: caller walk up through `Psr`-named functions]', '']
    if not allroots:
        L.append('No direct caller outside `Psr`-named functions was found for any of the %d listed PSR functions: the chain ends at functions with no direct caller edge (reached through vtable/function-pointer tables or an indirect call) [R: edges.tsv + data scan; indirect closure not computed]. Top-of-chain functions (no direct caller edge) with data-pointer references:' % len(rt)); L.append('')
        for fs in sorted(rt):
            if not callers.get(fs): L.append('- %08X %s (data-ptr refs: %d)' % (fs, fname(fs), dref.get(fs, 0)))
        L.append(''); L.append('Direct callers outside the listed set (names show the wider PSR group that is not in the 483):')
        for fs in sorted(rt):
            ex_ = [cf for cf in callers.get(fs, {}) if cf not in F]
            if ex_: L.append('- %08X %s <- %s' % (fs, fname(fs), ', '.join('%08X %s' % (x, fname(x)) for x in ex_[:5])))
    for cf, n in allroots.most_common(40): L.append('- %08X %s (reaches %d PSR functions; ctx-user=%s)' % (cf, fname(cf), n, cf in ctxscan))
    open(os.path.join(HERE, 'functions.md'), 'w', encoding='utf8').write('\n'.join(L) + '\n')
    print('RT-builder PSR functions: %d, roots outside PSR: %d' % (len(rt), len(allroots)))
    OUT['placed'] = placed; OUT['unplaced'] = unplaced
    return OUT
