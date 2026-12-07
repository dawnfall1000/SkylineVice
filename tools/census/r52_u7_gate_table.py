"""r52-u7: gate table for scheduler rows 181..220 (title-free, GPU-free).

Inputs (all produced offline, see target/handoff-r52-u7.md):
  <wd>/rows.tsv            true_row label caller registrar hash callback (r52_u7_sched_rows.py + offset fix)
  <wd>/deep/walk-<CB>.tsv  r36_c1_row181_walk.py at R36_DEPTH=40 (direct calls + tail jumps, jcc arms)
  <wd>/deep/reach.json     r52_u7_reach.py (unowned direct sinks per row)
  <wd>/regs.json           registrar call lists (dependency hashes)
  target/census/r24-gates-master.tsv   master gates joined by site (function extent)
Writes target/census/r52-gates-u7.tsv and <wd>/rows-summary.tsv.
Usage: py -3.12 -I tools/census/r52_u7_gate_table.py <wd> <out.tsv>
"""
import bisect, csv, json, struct, sys, collections
from pathlib import Path
import capstone as cs
from capstone import x86

wd = Path(sys.argv[1]); out = Path(sys.argv[2])
ELF = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
MASTER = Path('D:/SkylineVice/target/census/r24-gates-master.tsv')
data = ELF.read_bytes()
phoff = struct.unpack_from('<Q', data, 0x20)[0]
SEGS = []
for i in range(struct.unpack_from('<H', data, 0x38)[0]):
    t, f, off, va, pa, fsz, msz, al = struct.unpack_from('<IIQQQQQQ', data, phoff + 56 * i)
    if t == 1 and f & 1:
        SEGS.append((va, off, fsz))
md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64); md.detail = True


def rd(va, n):
    for sva, off, fsz in SEGS:
        if sva <= va < sva + fsz:
            return data[off + va - sva: off + va - sva + n]
    return b''


def extent(entry):
    seen = set(); work = [entry]; lo = hi = entry
    while work and len(seen) < 40000:
        ip = work.pop()
        while ip not in seen:
            ins = next(md.disasm(rd(ip, 16), ip, 1), None)
            if ins is None: break
            seen.add(ip); lo = min(lo, ip); hi = max(hi, ip + ins.size)
            mn = ins.mnemonic
            if mn in ('ret', 'retf', 'ud2', 'int3', 'hlt'): break
            op = ins.operands[0] if ins.operands else None
            if mn == 'jmp':
                if op.type == x86.X86_OP_IMM:
                    t = op.imm
                    if abs(t - entry) > 0x8000 and (t >= 0x8F67000 or rd(t, 1) == b'\x55' or t < entry): break
                    ip = t; continue
                break
            if mn.startswith('j') and op.type == x86.X86_OP_IMM:
                work.append(op.imm)
            ip += ins.size
    return lo, hi


rows = list(csv.DictReader(open(wd / 'rows.tsv'), delimiter='\t'))
reach = json.load(open(wd / 'deep/reach.json'))
regs = json.load(open(wd / 'regs.json'))
roles = json.load(open(wd / 'roles.json'))
GATES = {  # callback entry predicates read from the first instructions (ELF 8864ed04...)
    '04727E60': ('cmp byte [0BB4EB60+..],0 at entry; vcall [rax+0E0] on rdi=[[rcx+8]]', 'once-flag [rip+0x7e56d40]; indirect call [rax+0xE0] receiver [[0A04769B..]+8]'),
    '064EF4E0': ('GenericVehicle table build', 'entry takes lock via 00001050 (PLT mutex), no global gate'),
    '0764FA50': ('once-flag [rip+0x61d7729]; TLS [fs:0-0xAD0] byte and [fs:0-0x140] receiver', 'once-flag + TLS gated; vcall [r14]'),
    '07C35A70': ('once-flag [rip+0x4940984] then 040294B0, 07C34C00', 'once-flag'),
    '07BFD730': ('once-flag [rip+0x5c29d0c] then 03E95640, 07BFC300', 'once-flag'),
    '058BF4B0': ('once-flag [rip+0x6b20cb0]; allocates 0x1C0 via 0006B700', 'once-flag + allocation failure branch'),
    '0524F720': ('byte [rip+0x5d59dd6] gate; 0 -> returns via 08F66530 (PLT)', 'byte gate decides whether area UI map starts'),
    '05E8F290': ('byte [rip+0x52b4f1a] after 03C7B930', 'byte gate'),
    '0449D900': ('byte [rip+0x6b0fcc6] once-flag; locks 00001050', 'once-flag'),
}
vals = list(csv.DictReader(open('D:/SkylineVice/target/census/r25-witness-values-r49-witness.tsv', encoding='utf-8'), delimiter='\t'))
master = list(csv.DictReader(open(MASTER, encoding='utf-8'), delimiter='\t'))
HASH_ROW = {}
for row_, ad_, t_, h_, c_ in json.load(open(wd / 'allrows.json')):
    if h_ is not None: HASH_ROW[f'{h_:08X}'] = row_ if row_ >= 150 else f'{row_}?'   # earlier rows are registered by other functions (e.g. 109/110 by 04244E98)
HASH_ROW.update({'A599B5CB': 109, '36CC186C': 110})

exts = {}
for tr, v in reach.items():
    for f in v['reach']:
        if f not in exts:
            exts[f] = extent(int(f, 16))
starts = sorted((lo, hi, f) for f, (lo, hi) in exts.items())
los = [s[0] for s in starts]


def func_of(site):
    i = bisect.bisect_right(los, site) - 1
    while i >= 0 and starts[i][0] > site - 0x4000:
        if starts[i][0] <= site < starts[i][1]:
            return starts[i][2]
        i -= 1
    return None


def mva(s):
    s = s.strip().lower().removeprefix('0x')
    try:
        return int(s[:8], 16)
    except ValueError:
        return None


msite = collections.defaultdict(list)
for m in master:
    v = mva(m['site_elf'])
    if v is not None:
        msite[func_of(v)].append(m)

FIELDS = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split()
res = []
summary = []
bycb = {}
for r in rows:
    tr = int(r['true_row'])
    if not 181 <= tr <= 220: continue
    cb = r['callback']; h = r['hash'].upper()
    root = f'row {tr} {h} callback {cb}'
    v = reach[str(tr)] if str(tr) in reach else None
    deps = []
    for t, e in regs[r['registrar']]:
        if t == '03798070' and e:
            d = e[2:].upper().zfill(8); deps.append(f'{d}=row{HASH_ROW.get(d, "<150?")}')
    deps = sorted(set(deps))
    if cb == '01914620':
        res.append(['u7', root, f'{cb}', 'CompleteRetailMetadataStoreStreamingRecord', 'trivial-callback', 'stock', 'callback body is mov al,1; ret (no reads, no writes)',
                    'ELF 01914620: b0 01 c3', 'static', 'closed', f'registrar {r["registrar"]} append {r["hash"]}; deps {";".join(deps) or "none"}'])
        summary.append((tr, h, cb, 1, 0, 0, 0, deps)); continue
    fset = set(v['reach'])
    mrows = [m for f in fset for m in msite.get(f, [])]
    st = collections.Counter(m['fix_status'] for m in mrows)
    # keep a row's own master "open" rows (unique by site)
    open_sites = {}
    for m in mrows:
        if m['fix_status'] == 'open':
            open_sites.setdefault(m['site_elf'], m)
    w_ = list(csv.DictReader(open(wd / f'deep/walk-{cb}.tsv'), delimiter='\t'))
    sites_ = {x['site'] for x in w_ if x['row'] in ('call', 'tail', 'frontier')} | {x['function'] for x in w_ if x['row'] == 'fn'}
    hits_ = [x for x in vals if x['site_elf'] in sites_]
    obs_n = sum(1 for x in hits_ if x['status'] in ('observed', 'native'))
    obs = f'static+observed(r49 witness: {obs_n} observed/native of {len(hits_)} armed sites in closure)' if hits_ else 'static (no r49 witness site armed in closure; row execution not evidenced)'
    sinks = v['sinks']
    sinkfns = sorted({s['fn'] for s in sinks})
    summary.append((tr, h, cb, v['functions'], len(sinks), len(open_sites), len(v['indirect']), deps))
    ro = roles.get(str(tr), {})
    rolenote = f'body {ro.get("body")} {ro.get("body_name","")}; strings {ro.get("strings")}'
    status = 'open' if open_sites else ('witness' if (st.get('witness') or st.get('open') or v['sinks'] or v['indirect']) else 'closed')
    res.append(['u7', root, cb, f'row{tr}_callback', 'row-summary', 'engine', f'closure {v["functions"]} functions; {len(sinks)} unowned direct console sinks in {len(sinkfns)} functions; hooked call sites {v["hooked_sites"]}; indirect frontiers {len(v["indirect"])}; master rows in closure {dict(st)}',
                f'r36_c1_row181_walk depth 40 + r52_u7_reach', obs, status,
                f'{rolenote}; deps {";".join(deps) or "none"}; unresolved: {len(v["indirect"])} indirect call/jump sites (vcall/register targets)'])
    if cb in GATES:
        res.append(['u7', root, cb, f'row{tr}_callback', 'row-entry-gate', 'engine', GATES[cb][0], 'ELF first instructions', 'static', 'witness', GATES[cb][1]])
    for f in sinkfns:
        ss = [s for s in sinks if s['fn'] == f]
        ms = msite.get(f, [])
        sts = sorted({m['fix_status'] for m in ms})
        verdict = 'closed' if ms and all(m['fix_status'] == 'closed' for m in ms) else ('witness' if ms and 'open' not in sts else 'open')
        res.append(['u7', root, ss[0]['site'], f, 'direct-console-sink', 'master:' + ','.join(sorted({m['pkg'] for m in ms})) if ms else 'none',
                    f'{len(ss)} AGC/pool call sites; shortest path {"->".join(ss[0]["path"][:8])}{"..." if len(ss[0]["path"])>8 else ""}',
                    f'imports {",".join(sorted({s["target"] for s in ss}))}', 'static',
                    verdict if ms else 'open', f'master status set {sts}' if ms else 'no master row at this function: new gap'])
    for site, m in sorted(open_sites.items()):
        res.append(['u7', root, site, m['function'], m['kind'], m['owner'], m['condition'], m['stock_evidence'], 'static', 'open', f'master open row ({m["pkg"]}) inside closure: {m["note"][:160]}'])
with open(out, 'w', newline='', encoding='utf-8') as f:
    w = csv.writer(f, delimiter='\t', lineterminator='\n')
    w.writerow(FIELDS)
    for r in res: w.writerow(r)
with open(wd / 'rows-summary.tsv', 'w') as f:
    f.write('row\thash\tcallback\tclosure_fns\tunowned_sinks\tmaster_open_in_closure\tindirect\tdeps\n')
    for s in summary: f.write('\t'.join(str(x) if not isinstance(x, list) else ';'.join(x) for x in s) + '\n')
print(len(res), collections.Counter(r[9] for r in res))
