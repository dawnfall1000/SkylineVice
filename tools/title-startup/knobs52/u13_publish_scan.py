"""r52-u13: classify published-state globals of the overlay knob table as written by the stock settings apply
(03F71250..03F74800 range) and/or read elsewhere. Static ELF scan only (RIP-relative refs)."""
import sys, csv, json, collections
sys.path.insert(0, '.')
from xr import code_xrefs, rela_targets
from elf import dis, rd
APPLY_LO, APPLY_HI = 0x03F71000, 0x03F74800
TSV = sys.argv[1]; OUT = sys.argv[2]
rows = list(csv.DictReader(open(TSV, encoding='utf-8', newline=''), delimiter='\t'))
targets = {}
for r in rows:
    for t in filter(None, r['published_state_elf_va'].split(';')):
        targets.setdefault(int(t, 16), []).append(r['key'])
xr = code_xrefs(list(targets))
def kind(site):
    va = int(site, 16)
    ins = dis(va, 15)
    if not ins: return '?'
    i = ins[0]
    m = i.mnemonic
    if m in ('lea',): return 'addr'
    if m.startswith('mov') or m in ('and', 'or', 'add', 'sub', 'xor', 'inc', 'dec', 'cmp', 'test'):
        ops = i.op_str.split(',')
        mem0 = '[' in ops[0]
        if m in ('cmp', 'test'): return 'read'
        if mem0: return 'write' if m.startswith('mov') else 'rmw'
        return 'read'
    return 'other'
out = []
for t, keys in sorted(targets.items()):
    sites = xr[t]
    cls = collections.Counter(); inap = 0; outap = 0; samp = []
    for s, txt in sites:
        k = kind(s); cls[k] += 1
        if APPLY_LO <= int(s, 16) < APPLY_HI: inap += 1
        else: outap += 1
    wr = [s for s, _ in sites if kind(s) in ('write', 'rmw')]
    wr_in = [s for s in wr if APPLY_LO <= int(s, 16) < APPLY_HI]
    rd_out = [s for s, _ in sites if kind(s) in ('read', 'addr') and not (APPLY_LO <= int(s, 16) < APPLY_HI)]
    out.append(dict(va=hex(t), keys=keys, n_sites=len(sites), kinds=dict(cls), writes_in_apply=wr_in[:6], writes_other=[s for s in wr if s not in wr_in][:6], readers_outside_apply=rd_out[:8], n_readers_outside=len(rd_out)))
json.dump(out, open(OUT, 'w'), indent=1)
for o in out: print(o['va'], ','.join(o['keys'])[:50], o['kinds'], 'wApply', len(o['writes_in_apply']), 'wOther', len(o['writes_other']), 'rOut', o['n_readers_outside'])
