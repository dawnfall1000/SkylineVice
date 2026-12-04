"""Closure of a root over direct calls + resolved indirect candidates, with console / import reach.

py -3 tools/census/p3_closure.py --facts <cha-dir> --indirect-candidates-dir <dir holding indirect_candidates.py>
      --boundary <static_boundary.json> --imports <allimports.tsv> --root 050DB320 [--family 'A3D8728-A3DA828'] --out <dir>

Facts come from tools/ida/ps5_indirect_cha.py run over every indirect site (see handoff-r54-p3.md).
Writes <out>/closure.tsv (function, hops, via), <out>/sites.tsv (every indirect site in the closure with kind,
candidate set, method, confidence, receiver class), <out>/reach.tsv (console / import reach per root-closure
function). Read-only, no IDA.
"""
import argparse
import csv
import json
import re
import sys
from collections import defaultdict, deque
from pathlib import Path


def hx(v):
    return '%08X' % v


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--facts', type=Path, required=True)
    ap.add_argument('--indirect-candidates-dir', type=Path, required=True)
    ap.add_argument('--boundary', type=Path, required=True)
    ap.add_argument('--imports', type=Path, required=True)
    ap.add_argument('--root', action='append', required=True)
    ap.add_argument('--vtable-family', action='append', default=[],
                    help='LO-HI hex vtable address range whose classes are the only receivers for an unresolved vslot '
                         'whose receiver is the TLS allocator (SLOT=idx restricts nothing; see handoff)')
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--max-hops', type=int, default=200)
    ap.add_argument('--addr-refs', type=Path, default=None, help='fnrefs.tsv: function, address-taken function, site; extends the closure with callback registrations')
    ap.add_argument('--follow', default='high,medium', help='confidence levels whose candidates extend the closure')
    a = ap.parse_args()
    sys.path.insert(0, str(a.indirect_candidates_dir))
    import indirect_candidates as IC
    facts = IC.Facts(a.facts)
    bnd = json.loads(a.boundary.read_text())
    sinks = {int(k, 16): v for k, v in bnd['sinks'].items()}
    reg = bnd['registry']
    # import stub names: allimports.tsv lists every call/jmp through a slot_<name>_<addr> operand
    imp_by_func = defaultdict(set)
    for r in csv.DictReader(open(a.imports, encoding='utf8'), delimiter='\t'):
        m = re.search(r'slot_(.+)_[0-9a-f]+', r['slot'])
        imp_by_func[int(r['function'], 16)].add(m.group(1) if m else r['slot'])
    sites_by_func = defaultdict(list)
    for sid, d in facts.sites.items():
        f = d.get('func')
        if f:
            sites_by_func[int(f, 16)].append(sid)
    fam = []
    for rng in a.vtable_family:
        lo, hi = (int(x, 16) for x in rng.split('-'))
        fam += [i for i, v in enumerate(facts.vts) if lo <= v['start'] <= hi]

    def cands(d):
        lab, raw, method, conf = IC.candidates_for(facts, d)
        if d.get('kind') == 'vslot' and method in ('cha-ctor-vtables', 'this-class') and fam and d.get('recv_class') in ('other', 'field', 'global'):
            idx = d['slot'] // 8
            c = sorted({facts.vts[i]['slots'][idx] for i in fam if idx < len(facts.vts[i]['slots'])})
            return lab, c, 'family-vtables', 'medium'
        return lab, raw, method, conf

    follow = set(a.follow.split(','))
    addr = defaultdict(list)
    if a.addr_refs:
        for line in open(a.addr_refs):
            f, t, site = (int(x, 16) for x in line.split())
            addr[f].append((t, site))
    seen = {}
    q = deque()
    for r in a.root:
        v = int(r, 16)
        seen[v] = (0, 'root')
        q.append(v)
    site_rows = []
    while q:
        f = q.popleft()
        h = seen[f][0]
        if h >= a.max_hops:
            continue
        for t in sorted(facts.out_e.get(f, ())):
            if t not in seen:
                seen[t] = (h + 1, 'call from %s' % hx(f))
                q.append(t)
        for t, site in addr.get(f, ()):
            if t not in seen:
                seen[t] = (h + 1, 'address-taken at %s in %s' % (hx(site), hx(f)))
                q.append(t)
        for sid in sorted(sites_by_func.get(f, ())):
            d = facts.sites[sid]
            lab, raw, method, conf = cands(d)
            site_rows.append((sid, f, d.get('mn'), d.get('kind'), lab, raw, method, conf, d.get('recv_class', '')))
            for t in raw:
                if t in facts.fname and t not in seen and conf in follow:
                    seen[t] = (h + 1, 'indirect %s (%s,%s)' % (sid, method, conf))
                    q.append(t)
    a.out.mkdir(parents=True, exist_ok=True)
    with open(a.out / 'closure.tsv', 'w', encoding='utf8', newline='\n') as fh:
        fh.write('function\tname\thops\tvia\timports\tsink\n')
        for f, (h, via) in sorted(seen.items(), key=lambda kv: (kv[1][0], kv[0])):
            fh.write('%s\t%s\t%d\t%s\t%s\t%s\n' % (hx(f), facts.fname.get(f, ''), h, via, ','.join(sorted(imp_by_func.get(f, ()))),
                                                   sinks[f][0] if f in sinks else ''))
    with open(a.out / 'sites.tsv', 'w', encoding='utf8', newline='\n') as fh:
        fh.write('site\tfunction\tmn\tkind\tslot\tmethod\tconfidence\trecv\tncand\tcandidates\n')
        for sid, f, mn, kind, lab, raw, method, conf, rc in site_rows:
            fh.write('%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%d\t%s\n' % (sid, hx(f), mn, kind, lab, method, conf, rc, len(raw),
                                                                  ','.join(hx(x) for x in raw[:12])))
    print('closure functions', len(seen), 'indirect sites', len(site_rows))
    print('sinks reached', sorted(hx(f) + ':' + sinks[f][0] for f in seen if f in sinks))
    imps = defaultdict(list)
    for f in seen:
        for n in imp_by_func.get(f, ()):
            imps[n].append(hx(f))
    for n in sorted(imps):
        print('import', n[:90], len(imps[n]), imps[n][:3])


if __name__ == '__main__':
    main()
