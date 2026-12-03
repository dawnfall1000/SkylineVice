"""Join the ordered post-group walk with the census and a staged PE (target/handoff-postgroup-map.md).

    py -3.12 postgroup_map_ledger.py --order <dfs_order.tsv> --pe <staged retail.exe> \
        --baseline <baseline retail.exe> --out target/census/postgroup-map-ledger.tsv

ELF VAs; PE RVA = VA + 0x10000. `dfs_order.tsv` comes from tools/ida/ps5_postgroup_dfs.py (a static,
call-site-address-ordered depth-first walk; not an execution schedule). For every census producer in a
function the walk reached the ledger row records the order, the first path hops, the stage's byte state
at the call site / sink entry (installer cut or stock) and the owner that serves it. Rows are sorted by
walk order. `confidence` is `shallow` (<= 12 hops from a lifecycle root) or `deep` (spanning-tree path,
low confidence: another path may be the real one).
"""

import argparse
import bisect
import csv
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CENSUS = ROOT / 'target/census'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
CODE_BYTES = 0x8F692DC          # PT_LOAD 0 file size == PE .elf0 raw size
ELF_CODE_OFFSET = 0x4000
PE_CODE_OFFSET = 0x10000

# Branch conditions recovered from the ELF (decompiled / disassembled in the private IDA copy).
GATES = {
    0x018497E7: '06178690 entered only if byte (r13>>0x30) != 0 at 018497D1; inside, [rsi+0x98] float != 0 (061786C1) and qword [rsi+0x248] == 0 (061786CD) else return at 06178C05',
    0x0184A1D1: '04058CB0 loop over table 0BF1B3E0: dword [+4] count, [+8] base, stride 0x88; skipped when count == 0 (0184A1B4)',
    0x0184A31A: 'tail jmp 0411B0F0: returns at once unless byte 0E3BEB40 and a1 != -1; slot byte [0E3BE230+0x90*(a1&15)+4]: 1/4 TSC pacing (ReadTsc, sceKernelUsleep, spin), 2 VideoOut latency pair (INT 41 on non-zero return)',
    0x0184A424: '0113BB40 frame update, tail arm after 0113F9A0 at 0184A41B',
    0x0113C2BE: '184E110 -> 0184DAF0 at 0184E388/0184EE41: [owner+0x40] != 0 skips creation (0184DB1A); [owner+0x71]==1 fixed 512x1024 fmt 1D with borrowed 0BF189E8/F0 else owner geometry with [owner+0x48] resolved by 02C21360([owner+0x60]) (0184DD98)',
    0x0113C2C3: '02C96EA0 walks the Bink video vector; plane roots via 081A1290 -> 081A2498 (01BCBCD0) and 081A255F -> 03FB0000 -> 03FB04DA',
    0x0113C3DE: '0113BB40 (UI frame update) from the regular callback',
    0x0113C923: 'RunInitialFrameSetup: 0524F7B0 Scaleform manager render entry, 08D57C70 gated by 0E7BB610 != 3 and 0E7BB5B0 == 4',
    0x0113D118: '031B6BA0: byte 0AF92AD8 == 1 slideshow draw else 018E4600 ordered banks',
    0x0449A55B: 'game-state pump arm: dword 0DCEC710 in {7,8} (session load request) -> 0449BC20 modes 4/8',
    0x0449A568: 'game-state pump arm: dword 0DCEC710 in {7,8} -> 0449BF50 modes 0x10/0x20',
}

OBSERVED = {
    0x0113C969: 'ENGINE_REGULAR_SCENE_RETURN (survey4 seq 958)',
    0x0113D11D: 'ENGINE_ORDERED_UI_MOVIE chain via 031B6BA0 (survey4)',
    0x00512C29: 'ENGINE_ORDERED_UI_AFTER_VIEWPORT (survey4)',
    0x00513709: 'ENGINE_ORDERED_UI_RING_RETURN (survey4)',
}


def load_runs(pe, baseline):
    import numpy as np
    with Path(pe).open('rb') as a, Path(baseline).open('rb') as b:
        a.seek(PE_CODE_OFFSET)
        b.seek(PE_CODE_OFFSET)
        x = np.frombuffer(a.read(CODE_BYTES), dtype=np.uint8)
        y = np.frombuffer(b.read(CODE_BYTES), dtype=np.uint8)
    d = np.nonzero(x != y)[0]
    runs, start, prev = [], int(d[0]), int(d[0])
    for v in d[1:]:
        v = int(v)
        if v - prev > 8:
            runs.append((start, prev + 1))
            start = v
        prev = v
    runs.append((start, prev + 1))
    return runs


class Walk:
    def __init__(self, order_tsv):
        self.func_seq, self.parent, self.site, self.name, self.depth, self.root = {}, {}, {}, {}, {}, {}
        with open(order_tsv, encoding='utf-8') as f:
            for line in f:
                p = line.rstrip('\n').split('\t')
                if p[0] == 'seq' or p[0].startswith('#'):
                    continue
                fn = int(p[3], 16)
                if fn in self.func_seq:
                    continue
                self.func_seq[fn] = int(p[0])
                self.root[fn], self.depth[fn], self.name[fn] = p[1], int(p[2]), p[4]
                self.parent[fn], self.site[fn] = int(p[5], 16), int(p[6], 16)

    def chain(self, fn):
        c = [fn]
        while self.parent.get(c[-1]) and self.parent[c[-1]] in self.parent and len(c) < 80:
            c.append(self.parent[c[-1]])
        return c[::-1]


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--order', type=Path, required=True)
    ap.add_argument('--pe', type=Path, required=True)
    ap.add_argument('--baseline', type=Path, required=True)
    ap.add_argument('--funcs', type=Path, default=CENSUS / 'cha/funcs.tsv')
    ap.add_argument('--census', type=Path, default=CENSUS / 'census.tsv')
    ap.add_argument('--out', type=Path, required=True)
    args = ap.parse_args()

    funcs = sorted((int(p[0], 16), int(p[1], 16), p[2]) for p in
                   (line.split('\t') for line in args.funcs.read_text().splitlines()))
    starts = [f[0] for f in funcs]
    runs = load_runs(args.pe, args.baseline)
    rstart = [r[0] for r in runs]

    def patched(lo, hi):
        i = bisect.bisect_left(rstart, lo)
        return (i > 0 and runs[i - 1][1] > lo) or (i < len(runs) and runs[i][0] < hi)

    def func_of(ea):
        i = bisect.bisect_right(starts, ea) - 1
        return funcs[i] if i >= 0 and funcs[i][0] <= ea < funcs[i][1] else None

    walk = Walk(args.order)
    elf = ELF.open('rb')
    rows = []
    with args.census.open(encoding='utf-8', errors='replace', newline='') as f:
        for r in csv.DictReader(f, delimiter='\t'):
            try:
                site = int(r['producer_va'].replace('0x', ''), 16)
            except ValueError:
                continue
            fo = func_of(site)
            if fo is None or fo[0] not in walk.func_seq:
                continue
            fn = fo[0]
            elf.seek(ELF_CODE_OFFSET + site)
            raw = elf.read(5)
            target = None
            if raw[0] in (0xE8, 0xE9):
                target = (site + 5 + struct.unpack('<i', raw[1:])[0]) & 0xFFFFFFFF
            site_cut = patched(site, site + 5)
            sink_cut = target is not None and target < CODE_BYTES and patched(target, target + 16)
            chain = walk.chain(fn)
            above = [hex(walk.site[c]) for c in chain[1:] if walk.site.get(c) and patched(walk.site[c], walk.site[c] + 5)]
            if site_cut:
                state = 'cut-at-site'
            elif sink_cut:
                state = 'primitive-owned'
            elif above:
                state = 'cut-on-path'
            elif patched(fn, fn + 16):
                state = 'entry-cut'
            else:
                state = 'uncovered'
            gate = '; '.join(GATES[s] for s in (walk.site.get(c) for c in chain) if s in GATES)
            obs = '; '.join(OBSERVED[s] for s in (walk.site.get(c) for c in chain) if s in OBSERVED)
            rows.append({
                'seq': walk.func_seq[fn], 'segment': walk.root[fn], 'depth': walk.depth[fn],
                'confidence': 'shallow' if walk.depth[fn] <= 12 else 'deep',
                'producer_va': f'{site:08X}', 'function': f'{fn:08X}', 'function_name': walk.name[fn],
                'sink': r['sink'][:60], 'kind': r['kind'][:70], 'state_in_stage': state,
                'census_coverage': r['coverage'], 'owner_module': r['nearest_module'][:70],
                'engine_inputs': '; '.join(x for x in (r['format'], r['dims'], r['owner_cell']) if x and x != '-')[:120],
                'path': '>'.join(f'{c:08X}' for c in chain[:6]), 'gate': gate[:300], 'observed': obs,
            })
    rows.sort(key=lambda x: (x['seq'], x['producer_va']))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open('w', encoding='utf-8', newline='') as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]), delimiter='\t')
        w.writeheader()
        w.writerows(rows)
    from collections import Counter
    print(len(rows), 'rows;', dict(Counter(r['state_in_stage'] for r in rows)))
    print('shallow:', dict(Counter(r['state_in_stage'] for r in rows if r['confidence'] == 'shallow')))


if __name__ == '__main__':
    main()
