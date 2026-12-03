"""Static class-hierarchy candidates for the census' unresolved indirect call sites (no boot, no IDA needed).

Facts come from tools/ida/ps5_indirect_cha.py (run headless on a private IDB copy; copy its output dir to
target/census/cha/). Usage:

    py -3 tools/title-startup/indirect_candidates.py [--census-dir target/census] [--facts DIR]

Writes indirect-candidates.tsv / indirect-candidates.md in the census dir.  census_join.py imports
``load_candidates``/``reach_report`` from here (--indirect-candidates) to add the candidate edges to the walk and
list which producers become reachable.

Method per site (the 'method' column):
  const / static-slot      call of a constant, or a global/vtable slot whose value is fixed by ELF RELA data
  fnptr-table              call [idx*8+table]: entries of the relocated function-pointer run at the table
  local-ctor-store         vptr stored into the same receiver earlier in the function -> that vtable only
  static-object            receiver is a static object whose vptr is fixed by RELA data
  global-writer-ctor       receiver loaded from a global; vtables stored by the global's writers (+callees)
  this-class               receiver is this/arg; vtables containing the containing function as a slot
  cha-ctor-vtables         any vtable with a seen vptr store whose size covers the slot (low confidence)
  field-stores             function-pointer field [obj+disp]: every function address stored to that disp
  global-stores            global function pointer: every function address stored into the global
Candidates are then kept only if the direct-call graph (edges.tsv) reaches a census producer within DEPTH hops.
Not modelled (left open): receiver typed by a heap field, call-return pointers, loads through other loads.
"""
import argparse
import bisect
import csv
from collections import Counter, defaultdict, deque
import json
from pathlib import Path
import re

REPO = Path(__file__).resolve().parents[2]
csv.field_size_limit(1 << 30)
DEPTH = 8
HEXV = re.compile(r'(?<![0-9A-Fa-f])([0-9A-Fa-f]{8})(?![0-9A-Fa-f])')


def hx(v):
    return '%08X' % v


class Facts:
    def __init__(self, d):
        d = Path(d)
        self.vts = json.loads((d / 'vtables.json').read_text())
        self.sites = json.loads((d / 'sites.json').read_text())
        st = json.loads((d / 'stores.json').read_text())
        self.field = {int(k): v for k, v in st['field'].items()}
        self.gstore = {int(k): v for k, v in st['global'].items()}
        self.vptr = {int(k): v for k, v in st['vptr'].items()}
        self.fstart, self.fend, self.fname = [], {}, {}
        for line in (d / 'funcs.tsv').read_text().splitlines():
            a, b, n = (line.split('\t') + [''])[:3]
            a = int(a, 16)
            self.fstart.append(a)
            self.fend[a] = int(b, 16)
            self.fname[a] = n
        self.fstart.sort()
        self.out_e = defaultdict(set)
        self.in_e = defaultdict(set)
        for line in (d / 'edges.tsv').read_text().splitlines():
            a, b = line.split('\t')
            a, b = int(a, 16), int(b, 16)
            self.out_e[a].add(b)
            self.in_e[b].add(a)
        self.vt_by_start = sorted((v['start'], i) for i, v in enumerate(self.vts))
        self.vt_keys = [s for s, _ in self.vt_by_start]
        # slot index -> {target: n vtables}; pool A = vtables with a seen vptr store
        self.pool = defaultdict(Counter)
        self.pool_ref = defaultdict(Counter)
        self.contains = defaultdict(set)  # function -> vtable indices holding it
        for i, v in enumerate(self.vts):
            for j, t in enumerate(v['slots']):
                self.contains[t].add(i)
                if v['ctors']:
                    self.pool[j][t] += 1
                if v['ref']:
                    self.pool_ref[j][t] += 1

    def func_of(self, va):
        i = bisect.bisect_right(self.fstart, va) - 1
        if i >= 0 and va < self.fend[self.fstart[i]]:
            return self.fstart[i]
        return None

    def vt_at(self, addr):
        """(vtable index, slot offset) of the run holding addr"""
        i = bisect.bisect_right(self.vt_keys, addr) - 1
        if i >= 0:
            v = self.vts[self.vt_by_start[i][1]]
            if v['start'] <= addr < v['start'] + 8 * len(v['slots']):
                return self.vt_by_start[i][1], (addr - v['start']) // 8
        return None


def producers(census_dir, facts):
    rows = list(csv.DictReader(open(census_dir / 'census.tsv', encoding='utf8', newline=''), delimiter='\t'))
    out = {}
    for r in rows:
        m = HEXV.search(r['producer_va'])
        if m:
            va = int(m[1], 16)
            out.setdefault(va, r)
    return rows, out


def prop_masks(facts, prod_func_bits, depth):
    """P[f] = bitset of producers reachable from f within `depth` direct-call hops (f itself = hop 0)."""
    cur = dict(prod_func_bits)
    for _ in range(depth):
        new = dict(cur)
        for b, m in cur.items():
            for a in facts.in_e.get(b, ()):
                new[a] = new.get(a, 0) | m
        if len(new) == len(cur) and all(new[k] == cur[k] for k in cur):
            break
        cur = new
    return cur


def candidates_for(facts, d):
    """-> (slot_label, raw candidate list, method, confidence)"""
    k = d.get('kind')
    if k == 'const':
        return 'const', d.get('targets', []), 'const', 'high'
    if k == 'global-fnptr':
        g = int(d['global'], 16)
        if d.get('static'):
            return 'g@%X' % g, d['static'], 'static-slot', 'high'
        return 'g@%X' % g, [t for t in d.get('stored', [])], 'global-stores', 'medium'
    if k == 'fnptr-table':
        return 'tbl@' + d['table'], d.get('targets', []), 'fnptr-table', 'high' if d.get('targets') else 'low'
    if k == 'field-fnptr':
        s = d['slot']
        return 'fld+0x%X' % s, sorted({t for t, _ in facts.field.get(s, [])}), 'field-stores', 'low'
    if k == 'vslot':
        s = d['slot']
        lab = 'v+0x%X' % s
        if s < 0 or s % 8:
            return lab, [], 'bad-slot', 'none'
        idx = s // 8
        voff = d.get('voff', 0)
        if d.get('local_vptr_stores'):
            c = set()
            for vt in d['local_vptr_stores']:
                h = facts.vt_at(vt)
                if h and h[1] + idx < len(facts.vts[h[0]]['slots']):
                    c.add(facts.vts[h[0]]['slots'][h[1] + idx])
            if c:
                return lab, sorted(c), 'local-ctor-store', 'high'
        if d.get('static_vptr'):
            h = facts.vt_at(int(d['static_vptr'], 16))
            if h and h[1] + idx < len(facts.vts[h[0]]['slots']):
                return lab, [facts.vts[h[0]]['slots'][h[1] + idx]], 'static-object', 'high'
        rc = d.get('recv_class', '')
        if rc == 'global' and d.get('recv_writers'):
            fs = set(d['recv_writers'])
            for w in list(fs):
                fs |= facts.out_e.get(w, set())
            c = set()
            for w in fs:
                for _, vt, _, sd in facts.vptr.get(w, []):
                    if sd != voff:
                        continue
                    h = facts.vt_at(vt)
                    if h and h[1] + idx < len(facts.vts[h[0]]['slots']):
                        c.add(facts.vts[h[0]]['slots'][h[1] + idx])
            if c:
                return lab, sorted(c), 'global-writer-ctor', 'medium'
        if rc.startswith('this/arg') and d.get('func'):
            f = int(d['func'], 16)
            c = set()
            for vi in facts.contains.get(f, ()):
                sl = facts.vts[vi]['slots']
                if idx < len(sl):
                    c.add(sl[idx])
            if c:
                return lab, sorted(c), 'this-class', 'medium'
        c = facts.pool.get(idx) or facts.pool_ref.get(idx) or {}
        return lab, sorted(c), 'cha-ctor-vtables', 'low'
    if k == 'unk' and d.get('mn') == 'jmp':
        return 'jmp-reg', [], 'unmodelled:switch-jmp', 'none'  # intra-function jump table / tail jump
    return k or 'unk', [], 'unmodelled:' + str(k), 'none'


def build(census_dir, facts_dir, depth=DEPTH):
    facts = Facts(facts_dir)
    rows, prod = producers(census_dir, facts)
    bits = {}
    pbit = {}
    for i, va in enumerate(sorted(prod)):
        pbit[va] = i
        f = facts.func_of(va)
        if f is not None:
            bits[f] = bits.get(f, 0) | (1 << i)
    P = prop_masks(facts, bits, depth)
    out = []
    for sid, d in facts.sites.items():
        lab, raw, method, conf = candidates_for(facts, d)
        raw = sorted(set(raw))
        keep = [c for c in raw if P.get(c)]
        mask = 0
        for c in keep:
            mask |= P[c]
        n = len(keep)
        reach = 'yes' if keep else ('no' if raw else 'unknown')
        out.append({'site': sid, 'slot': lab, 'n_candidates': n, 'candidates': keep, 'reaches_sink': reach,
                    'confidence': conf, 'method': method, 'n_raw': len(raw), 'n_producers': bin(mask).count('1'),
                    'function': d.get('func', ''), 'recv': d.get('recv_class', d.get('kind', '')),
                    'producer_mask': mask})
    return facts, rows, prod, P, out


def write(census_dir, facts, prod, out, depth):
    cols = ['site', 'slot', 'n_candidates', 'candidates', 'reaches_sink', 'confidence', 'method', 'n_raw',
            'n_producers', 'function', 'recv']
    with open(census_dir / 'indirect-candidates.tsv', 'w', encoding='utf8', newline='') as fh:
        w = csv.writer(fh, delimiter='\t', lineterminator='\n')
        w.writerow(cols)
        for r in sorted(out, key=lambda r: r['site']):
            c = r['candidates']
            cs = ';'.join(hx(x) for x in c[:40]) + (';+%d' % (len(c) - 40) if len(c) > 40 else '')
            w.writerow([r['site'], r['slot'], r['n_candidates'], cs, r['reaches_sink'], r['confidence'],
                        r['method'], r['n_raw'], r['n_producers'], r['function'], r['recv']])
    exact = [r for r in out if r['n_candidates'] == 1]
    small = [r for r in out if 2 <= r['n_candidates'] <= 4]
    big = [r for r in out if r['n_candidates'] > 4]
    pruned = [r for r in out if r['n_candidates'] == 0 and r['n_raw'] > 0]
    unmod = [r for r in out if r['n_raw'] == 0]
    md = ['# Indirect-call candidates (static class-hierarchy analysis)', '',
          f'Sites: {len(out)}. Candidate kept only if a direct-call path of <= {depth} hops reaches one of '
          f'{len(prod)} census producers (the call graph has no indirect edges, so this prunes only candidates that '
          f'cannot reach a producer through direct calls; it is not proof of absence).', '',
          '| class | sites |', '|---|---|',
          f'| exact (1 target) | {len(exact)} |', f'| small (2-4) | {len(small)} |',
          f'| open (>4 targets reaching a producer) | {len(big)} |',
          f'| pruned (candidates exist, none reaches a producer) | {len(pruned)} |',
          f'| unmodelled (no candidates computed) | {len(unmod)} |', '',
          '"Still open" = open + unmodelled. Exact+small by confidence:', '', '| method | confidence | exact | small | open | pruned |',
          '|---|---|---|---|---|---|']
    by = defaultdict(Counter)
    for r in out:
        cls = 'exact' if r['n_candidates'] == 1 else 'small' if 2 <= r['n_candidates'] <= 4 else \
            'open' if r['n_candidates'] > 4 else 'pruned' if r['n_raw'] else 'open'
        by[(r['method'], r['confidence'])][cls] += 1
    for (m, c), cnt in sorted(by.items()):
        md.append(f"| {m} | {c} | {cnt['exact']} | {cnt['small']} | {cnt['open']} | {cnt['pruned']} |")
    md += ['', '## Top 20 open candidate sets by producers behind them (sites sharing a set are grouped)', '',
           '| example site | function | slot | receiver | n_cand | producers | sites | method |', '|---|---|---|---|---|---|---|---|']
    grp = defaultdict(list)
    for r in big:
        grp[(r['method'], r['slot'], tuple(r['candidates']))].append(r)
    top = sorted(grp.values(), key=lambda g: (-g[0]['n_producers'], -len(g), g[0]['site']))[:20]
    for g in top:
        r = g[0]
        fn = facts.fname.get(int(r['function'], 16), '') if r['function'] else ''
        md.append(f"| {r['site']} | {r['function']} {fn} | {r['slot']} | {r['recv']} | {r['n_candidates']} | "
                  f"{r['n_producers']} | {len(g)} | {r['method']} |")
    md += ['', f'Open sites by distinct candidate set: {len(grp)}. Open sites reaching >=1 producer: {len(big)}; '
           f'sites whose open set reaches > 100 producers: {sum(1 for r in big if r["n_producers"] > 100)}.', '']
    (census_dir / 'indirect-candidates.md').write_text('\n'.join(md) + '\n', encoding='utf8')
    return len(exact), len(small), len(big), len(pruned), len(unmod)


def load_candidates(path, min_conf='medium'):
    """-> {site_va: [candidate_va, ...]} (kept candidates only).

    If indirect_refine.py has added the refined_* columns, a refined set replaces the CHA set for every site it
    narrowed (refined_method != 'open'); ``min_conf`` ('high'|'medium'|'low') drops refined sets below that confidence
    (the original CHA set is then used instead)."""
    rank = {'none': 0, 'low': 1, 'medium': 2, 'high': 3}
    out = {}
    with open(path, encoding='utf8', newline='') as fh:
        for r in csv.DictReader(fh, delimiter='\t'):
            col = 'candidates'
            m = r.get('refined_method')
            if m and m not in ('open', 'hint-low') and (min_conf is None or
                                                       rank.get(r.get('refined_conf', 'none'), 0) >= rank[min_conf]
                                                       or m == r.get('method')):
                col = 'refined_candidates'
            cs = [int(x, 16) for x in r[col].split(';') if x and not x.startswith('+')]
            if cs:
                out[int(r['site'], 16)] = cs
    return out


def reach_report(census_dir, facts_dir, cand_path, rows, max_cands=16, depth=12, min_conf='medium'):
    """Producers reachable from the census roots only when candidate edges are added. Returns TSV rows."""
    facts = Facts(facts_dir)
    cands = load_candidates(cand_path, min_conf)
    roots = set()
    for r in rows:
        for m in HEXV.finditer(r.get('root', '')):
            f = facts.func_of(int(m[1], 16))
            if f is not None and int(m[1], 16) == f:
                roots.add(f)
    sites_of = defaultdict(list)
    for s, cs in cands.items():
        if len(cs) <= max_cands:
            f = facts.func_of(s)
            if f is not None:
                sites_of[f].append((s, cs))

    def bfs(use_cands):
        dist, via = {f: 0 for f in roots}, {}
        q = deque(roots)
        while q:
            a = q.popleft()
            if dist[a] >= depth:
                continue
            nxt = [(b, None) for b in facts.out_e.get(a, ())]
            if use_cands:
                nxt += [(b, s) for s, cs in sites_of.get(a, ()) for b in cs]
            for b, s in nxt:
                if b not in dist:
                    dist[b] = dist[a] + 1
                    if s is not None:
                        via[b] = (s, a)
                    elif b in via_parent:
                        pass
                    q.append(b)
        return dist, via

    via_parent = {}
    d0, _ = bfs(False)
    d1, via = bfs(True)
    res = []
    for r in rows:
        m = HEXV.search(r['producer_va'])
        if not m:
            continue
        pf = facts.func_of(int(m[1], 16))
        if pf is None:
            continue
        if pf in d1 and pf not in d0:
            site = via.get(pf)
            res.append({'producer_va': m[1].upper(), 'function': hx(pf), 'shard': r['shard'], 'kind': r['kind'][:60],
                        'coverage': r['coverage'], 'hops': d1[pf],
                        'first_candidate_site': hx(site[0]) if site else 'chain',
                        'direct_hops': d0.get(pf, '')})
    return res, len(roots), len(d0), len(d1)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--census-dir', type=Path, default=REPO / 'target/census')
    ap.add_argument('--facts', type=Path, default=None)
    ap.add_argument('--depth', type=int, default=DEPTH)
    a = ap.parse_args()
    facts_dir = a.facts or a.census_dir / 'cha'
    facts, rows, prod, P, out = build(a.census_dir, facts_dir, a.depth)
    print('exact/small/open/pruned/unmodelled =', write(a.census_dir, facts, prod, out, a.depth))


if __name__ == '__main__':
    main()
