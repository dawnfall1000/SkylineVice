"""Mark which r54 uncovered renderer sites and entries execute in an AnyKyty stack-sampled run.

Input: <run>.calls.stack (count, app.exe RVA of a sampled return address or rip|1).
Output: per uncovered site its samples (return address within 8 bytes after the call),
and per uncovered entry (callee) whether its body was on a sampled stack.
Usage: py -3.12 -I live_uncovered.py <stack file> <out prefix>
"""
import bisect, collections, csv, sys
from pathlib import Path

REPO = Path('D:/SkylineVice')
PE_RVA_TO_ELF = 0x10000


def main(stack_path, out_prefix):
    samples = collections.Counter()
    rip = collections.Counter()
    for line in open(stack_path, encoding='utf-8'):
        p = line.split()
        if len(p) == 2:
            a = int(p[1], 16)
            samples[(a & ~1) - PE_RVA_TO_ELF] += int(p[0])
            if a & 1:
                rip[(a & ~1) - PE_RVA_TO_ELF] += int(p[0])
    addrs = sorted(samples)
    starts, ends, fnames = [], [], []
    for line in open(REPO / 'target/rmap/modules/dump/funcs.tsv', encoding='utf-8', errors='replace'):
        p = line.rstrip('\r\n').split('\t')
        if len(p) >= 5:
            starts.append(int(p[0], 16)); ends.append(int(p[1], 16)); fnames.append(p[4])
    names = {}
    for r in csv.DictReader(open(REPO / '_decomp-text/ps5-retail/names.tsv', encoding='utf-8'), delimiter='\t'):
        if r.get('kind') == 'function':
            names[int(r['va'], 16)] = r['name']
    func_samples = collections.Counter()
    func_rip = collections.Counter()
    for a, n in samples.items():
        i = bisect.bisect_right(starts, a) - 1
        if i >= 0 and a < ends[i]:
            func_samples[starts[i]] += n
            func_rip[starts[i]] += rip.get(a, 0)
    rows = list(csv.DictReader(open(REPO / 'docs/engine/boundary-coverage/r54wide-sites.tsv', encoding='utf-8'), delimiter='\t'))
    out, entries = [], collections.defaultdict(lambda: [0, 0, 0, 0])
    for r in rows:
        if r['census'] != 'UNCOVERED':
            continue
        site, callee = int(r['site'], 16), int(r['callee'], 16)
        lo = bisect.bisect_right(addrs, site)
        hits = sum(samples[a] for a in addrs[lo:bisect.bisect_right(addrs, site + 8)])
        body = func_samples.get(callee, 0)
        out.append((hits, body, r['caller'], r['site'], r['callee'], names.get(callee, ''), r['owner_candidate'], r['review']))
        e = entries[callee]
        e[0] += 1; e[1] += 1 if hits else 0; e[2] = body; e[3] = func_rip.get(callee, 0)
    out.sort(key=lambda x: (-x[0], -x[1]))
    with open(out_prefix + '-sites.tsv', 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(['site_samples', 'callee_body_samples', 'caller', 'site', 'callee', 'callee_name', 'owner_candidate', 'review'])
        w.writerows(out)
    er = sorted(((v[3], v[2], v[1], v[0], k) for k, v in entries.items()), reverse=True)
    with open(out_prefix + '-entries.tsv', 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(['executing_samples', 'stack_samples', 'live_sites', 'uncovered_sites', 'entry', 'name', 'evidence'])
        for r, b, live, total, k in er:
            ev = 'executing' if r else ('on-stack' if b or live else 'not-seen')
            w.writerow([r, b, live, total, f'{k:08X}', names.get(k, ''), ev])
    live_sites = sum(1 for o in out if o[0])
    executing = [x for x in er if x[0]]
    live_entries = [x for x in er if x[0] or x[1] or x[2]]
    print(f'samples {sum(samples.values())} over {len(samples)} addresses; uncovered sites {len(out)}: live {live_sites}; '
          f'entries {len(er)}: executing {len(executing)} ({sum(x[3] for x in executing)} sites), '
          f'executing or on a stack {len(live_entries)} ({sum(x[3] for x in live_entries)} sites)')


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
