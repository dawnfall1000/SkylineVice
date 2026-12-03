"""Reports for indirect_refine.py (analysis only).

    py -3 tools/title-startup/indirect_refine_report.py [--census-dir target/census]

Reads indirect-candidates.tsv (with the refined_* columns), writes
  - the 'Refined receiver types' section of indirect-candidates.md
  - indirect-refined-groups.tsv   (top groups: before/after, residual buckets, witness sites)
  - indirect-witness-refined.cdb  (byte-gated one-shot witnesses for groups that stay open)
  - indirect-candidate-reach-{direct,cha,refined,refined-medium}.tsv + ranked newly reachable producers
"""
import argparse
import csv
import json
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import indirect_candidates as ic
import indirect_refine as ir

csv.field_size_limit(1 << 30)
MARK = '## Refined receiver types'
TOPN = 40


def tsv_out(path, cols, rows):
    with open(path, 'w', encoding='utf8', newline='') as fh:
        w = csv.writer(fh, delimiter='\t', lineterminator='\n')
        w.writerow(cols)
        for r in rows:
            w.writerow([r.get(c, '') for c in cols])


def bkey(r):
    return 'hint-low' if r['refined_method'] == 'hint-low' else r['refined_note'].split(':')[0]


def groups(tsv):
    grp = defaultdict(list)
    for r in tsv:
        if int(r['n_candidates']) > 4:
            grp[(r['method'], r['slot'], r['candidates'])].append(r)
    return sorted(grp.values(), key=lambda g: (-int(g[0]['n_producers']), -len(g), g[0]['site']))


def witness_line(P, site, gid):
    f = int(P.sites[site]['func'], 16)
    at = int(site, 16)
    k = P.index(f, at)
    i = P.insns(f)[k]
    raw = P.read(at, i.size)
    gate = ' & '.join('(by((@$exentry-0xFD72000)+0x%X) == 0x%02X)' % (at + 0x10000 + n, b) for n, b in enumerate(raw))
    o = i.ops[0]
    if o[0] == 'r':
        tgt, recv = '@' + o[1], '@rdi'
    elif o[0] == 'a':
        tgt, recv = 'poi((@$exentry-0xFD72000)+0x%X)' % (o[1] + 0x10000), '@rdi'
    else:
        _, b, idx, sc, disp, sz = o
        if idx is not None or b is None:
            return '$$ %s: indexed memory operand; read the operand manually at %08X' % (site, at)
        tgt, recv = 'poi(@%s%+#x)' % (b, disp), '@' + b
        tgt = tgt.replace('+-', '-').replace('+0x-', '-0x')
    d = P.sites[site]
    voff = d.get('voff', 0)
    body = ('.echo REFINED_%s_%s_TARGET; ? %s; .echo REFINED_%s_%s_RECV_rdi; ? @rdi; '
            '.if ($vvalid(@rdi+0x%X,0x8)) { .echo REFINED_%s_%s_VPTR; ? poi(@rdi+0x%X) } .else { .echo unreadable-vptr }; gc'
            % (gid, site, tgt, gid, site, voff, gid, site, voff))
    return ('.if (%s) { bp /1 (@$exentry-0xFD72000)+0x%X "%s" } .else { .echo REFINED_%s_STOCK_BYTES_CHANGED }'
            % (gate, at + 0x10000, body.replace('"', '\\"'), site))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--census-dir', type=Path, default=ic.REPO / 'target/census')
    a = ap.parse_args()
    cd = a.census_dir
    tsv = list(csv.DictReader(open(cd / 'indirect-candidates.tsv', encoding='utf8'), delimiter='\t'))
    if 'refined_method' not in tsv[0]:
        sys.exit('run indirect_refine.py first')
    P = ir.Prog(cd / 'cha')
    byid = {r['site']: r for r in tsv}
    tot = Counter()
    for r in tsv:
        if int(r['n_candidates']) > 4 or int(r['n_raw']) == 0:
            tot[(r['refined_method'], r['refined_conf'])] += 1

    # ---------------------------------------------------------------- classes after refinement
    def cls(r):
        m = r['refined_method']
        n = int(r['refined_n'])
        if m.startswith('dropped'):
            return 'dropped (' + m[8:] + ')'
        if m == 'pruned-no-producer':
            return 'pruned (refined set reaches no producer)'
        if m == 'open':
            return 'open (unresolved)'
        if m == 'hint-low':
            return 'hint only (low confidence, unproven)'
        if m == 'observed':
            return 'observed in earlier boot'
        return 'narrowed to %s' % ('1' if n == 1 else '2-4' if n <= 4 else '5-16' if n <= 16 else '>16')
    c_before = Counter()
    c_after = Counter()
    for r in tsv:
        n = int(r['n_candidates'])
        if n > 4 or int(r['n_raw']) == 0:
            c_before['open/unmodelled'] += 1
            c_after[cls(r)] += 1

    # ---------------------------------------------------------------- group table
    grp = groups(tsv)
    top = grp[:TOPN]
    gcols = ['gid', 'slot', 'orig_method', 'orig_n_cand', 'orig_producers', 'sites', 'narrowed_sites', 'narrowed_methods',
             'narrowed_union_n', 'max_refined_n', 'conf', 'residual_open', 'residual_buckets', 'witness_sites']
    grows = []
    wlines = []
    for gi, g in enumerate(top):
        gid = 'G%02d' % gi
        nar = [r for r in g if r['refined_method'] not in ('open', 'hint-low')]
        res = [r for r in g if r['refined_method'] in ('open', 'hint-low')]
        un = set()
        for r in nar:
            un |= {x for x in r['refined_candidates'].split(';') if x and not x.startswith('+')}
        bk = Counter(bkey(r) for r in res)
        fn_seen, ws = set(), []
        for r in sorted(res or nar, key=lambda r: -int(r['n_producers'])):
            if r['function'] in fn_seen:
                continue
            if True:
                fn_seen.add(r['function'])
                ws.append(r['site'])
            if len(ws) >= 3:
                break
        grows.append(dict(gid=gid, slot=g[0]['slot'], orig_method=g[0]['method'], orig_n_cand=g[0]['n_candidates'],
                          orig_producers=g[0]['n_producers'], sites=len(g), narrowed_sites=len(nar),
                          narrowed_methods=','.join('%s:%d' % kv for kv in Counter(r['refined_method'] for r in nar).most_common(4)),
                          narrowed_union_n=len(un), max_refined_n=max([int(r['refined_n']) for r in nar] or [0]),
                          conf=','.join('%s:%d' % kv for kv in Counter(r['refined_conf'] for r in nar).most_common(3)),
                          residual_open=len(res), residual_buckets=','.join('%s:%d' % kv for kv in bk.most_common(4)),
                          witness_sites=';'.join(ws)))
        for s in ws:
            wlines.append((gid, s, g[0]['slot'], witness_line(P, s, gid)))
    tsv_out(cd / 'indirect-refined-groups.tsv', gcols, grows)

    # extra witnesses: one per residual bucket of the non-top open sites (the unmodelled classes)
    extra = []
    seen_f = {w[1] for w in wlines}
    bkt = defaultdict(list)
    for r in tsv:
        if r['refined_method'] in ('open', 'hint-low'):
            bkt[bkey(r)].append(r)
    for b, lst in sorted(bkt.items()):
        cnt = Counter(r['function'] for r in lst)
        for fn, _ in cnt.most_common(40):
            r = next(x for x in lst if x['function'] == fn)
            if r['site'] in seen_f:
                continue
            extra.append((b, r['site'], r['slot'], witness_line(P, r['site'], 'B_' + b)))
            seen_f.add(r['site'])
            if sum(1 for e in extra if e[0] == b) >= 6:
                break
    hdr = ['$$ SkylineVice refined indirect-call witnesses (survey boot). Include after retail.exe is loaded.',
           '$$ CDB: $$< D:/SkylineVice/target/census/indirect-witness-refined.cdb',
           '$$ One-shot (bp /1), byte-gated like indirect-witness.cdb. PE address = ELF VA + 0x10000. Each hit prints:',
           '$$   REFINED_<grp>_<site>_TARGET  the call target (PE VA; subtract the image delta, ELF VA = PE VA - 0x10000)',
           '$$   ..._RECV_rdi / ..._VPTR      this pointer (rdi) and *(rdi+voff) = vptr -> class; map vptr to a run in cha/vtables.json',
           '$$ G<nn> = group in indirect-refined-groups.tsv; B_<bucket> = residual bucket of indirect-candidates.tsv.',
           '.expr /s masm', '.echo REFINED_INDIRECT_WITNESSES_BEGIN']
    body = []
    for gid, s, slot, ln in wlines:
        body.append('$$ %s %s %s' % (gid, s, slot))
        body.append(ln)
    body.append('$$ ---- residual buckets (sites outside the top groups)')
    for b, s, slot, ln in extra:
        body.append('$$ B_%s %s %s' % (b, s, slot))
        body.append(ln)
    # global singletons: one hit reads the global itself, which types every site that loads it
    gl = defaultdict(list)
    for r in tsv:
        d = P.sites[r['site']]
        if r['refined_method'] in ('open', 'hint-low') and d.get('recv_global') and int(d['recv_global'], 16):
            gl[int(d['recv_global'], 16)].append(r)
    grows2 = []
    body.append('$$ ---- global singleton receivers: one hit prints *G (object) and **G (vptr); resolves every site loading G')
    for g, lst in sorted(gl.items(), key=lambda kv: -len(kv[1]))[:30]:
        rep = max(lst, key=lambda r: int(r['n_producers']))
        gid = 'GL_%X' % g
        wr = len(P.gw.get(g, []))
        grows2.append(dict(global_va='%X' % g, open_sites=len(lst), slots=','.join(sorted({r['slot'] for r in lst})[:6]),
                           title_writers=wr, rep_site=rep['site'], functions=len({r['function'] for r in lst})))
        ln = witness_line(P, rep['site'], gid)
        gpe = '(@$exentry-0xFD72000)+0x%X' % (g + 0x10000)
        extra_cmd = ('.echo REFINED_%s_VALUE; ? poi(%s); .if ($vvalid(poi(%s),0x8)) { .echo REFINED_%s_OBJ_VPTR; ? poi(poi(%s)) }'
                     % (gid, gpe, gpe, gid, gpe))
        ln = ln.replace('; gc"', '; ' + extra_cmd + '; gc"')
        body.append('$$ %s %s writers_in_title=%d sites=%d' % (gid, rep['site'], wr, len(lst)))
        body.append(ln)
    tsv_out(cd / 'indirect-refined-globals.tsv', ['global_va', 'open_sites', 'slots', 'title_writers', 'rep_site', 'functions'],
            grows2)
    body.append('.echo REFINED_INDIRECT_WITNESSES_END')
    (cd / 'indirect-witness-refined.cdb').write_text('\n'.join(hdr + body) + '\n', encoding='utf8')

    # ---------------------------------------------------------------- reach
    rows = list(csv.DictReader(open(cd / 'census.tsv', encoding='utf8', newline=''), delimiter='\t'))
    cpath = cd / 'indirect-candidates.tsv'
    runs = {}
    for name, kw in (('cha', None), ('refined', None), ('refined-medium', 'medium')):
        runs[name] = None
    res_all, nroots, n0, n_ref = ic.reach_report(cd, cd / 'cha', cpath, rows)
    res_med, _, _, n_med = ic.reach_report(cd, cd / 'cha', cpath, rows, min_conf='medium')
    # original CHA only: load candidates from the original columns
    orig = Path(cd / 'indirect-candidates.orig.tmp.tsv')
    with open(cpath, encoding='utf8', newline='') as fh, open(orig, 'w', encoding='utf8', newline='') as oh:
        rd = csv.DictReader(fh, delimiter='\t')
        w = csv.DictWriter(oh, fieldnames=[c for c in rd.fieldnames if not c.startswith('refined_')], delimiter='\t',
                           lineterminator='\n', extrasaction='ignore')
        w.writeheader()
        w.writerows(rd)
    res_cha, _, _, n_cha = ic.reach_report(cd, cd / 'cha', orig, rows)
    orig.unlink()
    cha_set = {r['producer_va'] for r in res_cha}
    med_set = {r['producer_va'] for r in res_med}
    cols = 'producer_va function shard kind coverage hops direct_hops first_candidate_site'.split()
    tsv_out(cd / 'indirect-candidate-reach-cha.tsv', cols, res_cha)
    cov_rank = {'uncovered': 0, 'guarded': 1, 'native': 2}
    ranked = sorted(res_all, key=lambda r: (cov_rank.get(r['coverage'], 3), 0 if r['producer_va'] in med_set else 1,
                                            int(r['hops']), r['producer_va']))
    for r in ranked:
        r['conf'] = 'medium+' if r['producer_va'] in med_set else 'low-only'
        r['new_vs_cha'] = 'no' if r['producer_va'] in cha_set else 'yes'
    tsv_out(cd / 'indirect-candidate-reach.tsv', cols + ['conf', 'new_vs_cha'], ranked)
    tsv_out(cd / 'indirect-candidate-reach-medium.tsv', cols, res_med)

    # ---------------------------------------------------------------- attribution: producers now behind a narrow site
    facts, _rows, prod, Pm, _out = ic.build(cd, cd / 'cha')
    pva = sorted(prod)
    rank_c = {'high': 0, 'medium': 1}
    attr = defaultdict(list)
    for r in tsv:
        if r['refined_method'] in ('open', 'hint-low') or r['refined_method'].startswith(('dropped', 'pruned')):
            continue
        nc0 = int(r['n_candidates'])
        if not (nc0 > 16 or int(r['n_raw']) == 0 or r['refined_method'] == 'observed'):
            continue
        cs = [int(x, 16) for x in r['refined_candidates'].split(';') if x and not x.startswith('+')]
        if not cs or len(cs) > 16:
            continue
        mask = 0
        for c in cs:
            mask |= Pm.get(c, 0)
        for bi in range(len(pva)):
            if mask >> bi & 1:
                attr[pva[bi]].append(r)
    arows = []
    for pv, lst in attr.items():
        pr = prod[pv]
        best = min(lst, key=lambda r: (rank_c.get(r['refined_conf'], 2), int(r['refined_n'])))
        arows.append(dict(producer_va=ic.hx(pv), coverage=pr['coverage'], shard=pr['shard'], kind=pr['kind'][:50],
                          function=ic.hx(facts.func_of(pv) or 0), sites=len(lst), best_conf=best['refined_conf'],
                          best_method=best['refined_method'], best_n=best['refined_n'], best_site=best['site'],
                          
                          example_sites=';'.join(sorted({x['site'] for x in lst})[:5])))
    arows.sort(key=lambda r: (cov_rank.get(r['coverage'], 3), rank_c.get(r['best_conf'], 2), int(r['best_n']), -r['sites'],
                              r['producer_va']))
    acols = ['producer_va', 'coverage', 'shard', 'kind', 'function', 'sites', 'best_conf', 'best_method', 'best_n',
             'best_site', 'example_sites']
    tsv_out(cd / 'indirect-refined-attribution.tsv', acols, arows)

    # ---------------------------------------------------------------- md
    md_path = cd / 'indirect-candidates.md'
    md = md_path.read_text(encoding='utf8') if md_path.exists() else ''
    if MARK in md:
        md = md[:md.index(MARK)]
    L = [MARK + ' (indirect_refine.py: backward value-origin analysis over the ELF; adds refined_* columns)', '',
         'Open + unmodelled sites: %d. After refinement:' % sum(c_before.values()), '', '| class | sites |', '|---|---|']
    for k, v in sorted(c_after.items(), key=lambda kv: -kv[1]):
        L.append('| %s | %d |' % (k, v))
    L += ['', '| refined method | confidence | sites |', '|---|---|---|']
    for (m, c), v in sorted(tot.items(), key=lambda kv: -kv[1]):
        L.append('| %s | %s | %d |' % (m, c, v))
    L += ['', 'Reach from the 229 census roots (direct-call walk %d funcs): CHA candidates add %d producers, refined adds %d '
          '(%d at medium+ confidence). See indirect-candidate-reach.tsv (ranked) and handoff-indirect-2.md.'
          % (n0, len(res_cha), len(res_all), len(res_med)), '',
          '## Top %d groups before / after' % TOPN, '', '| gid | slot | orig n | orig producers | sites | narrowed | residual open | '
          'narrowing | residual buckets |', '|---|---|---|---|---|---|---|---|---|']
    for r in grows:
        L.append('| %s | %s | %s | %s | %d | %d | %d | %s | %s |' % (r['gid'], r['slot'], r['orig_n_cand'], r['orig_producers'],
                 r['sites'], r['narrowed_sites'], r['residual_open'], r['narrowed_methods'], r['residual_buckets']))
    L.append('')
    md_path.write_text(md.rstrip('\n') + '\n\n' + '\n'.join(L) + '\n', encoding='utf8')
    print(json.dumps(dict(attributed=len(arows), attributed_uncovered=sum(1 for r in arows if r['coverage'] == 'uncovered'),
                          after=c_after, reach_cha=len(res_cha), reach_refined=len(res_all), reach_medium=len(res_med),
                          n0=n0, n_ref=n_ref, witnesses=len(wlines) + len(extra))))


if __name__ == '__main__':
    main()
