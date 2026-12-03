"""R24 g7: classify the post-group lifecycle slice against the current-tip PE.

Inputs (all read-only):
  target/census/shard-postgroup.tsv           prior static walk (2175 producers)
  <newwalk>/static_producers.json             ps5_producer_census.py run over the 62 mode-8 inits
                                              registered by 037D30F0 that no shard had walked
  target/rendermap/menu-x1/report/*           stock menu run observations
  the staged tip PE (default: r23d retail.exe)
  prim/startup_prim_keyedtarget.rs            admitted return-word tables (exact admission check)
Output: target/census/r24-gates-g7.tsv.   GPU-free.  Usage: python -I r24_g7_gates.py [pe] [newwalk_json]
"""
import collections, csv, json, mmap, re, struct, sys

csv.field_size_limit(10 ** 9)
D = 'D:/SkylineVice/'
WT = 'D:/SkylineVice-wt/r24-g7/'
PE = sys.argv[1] if len(sys.argv) > 1 else D + 'target/ps5-boot-native-menu-r21-r23d/retail.exe'
NEW = sys.argv[2] if len(sys.argv) > 2 else D + 'target/census/r24-g7-newwalk-producers.json'
ef = open(D + '_decomp/ps5-retail/eboot.elf', 'rb')
elf = mmap.mmap(ef.fileno(), 0, access=mmap.ACCESS_READ)
pf = open(PE, 'rb')
pe = mmap.mmap(pf.fileno(), 0, access=mmap.ACCESS_READ)
_p = struct.unpack_from('<I', pe, 0x3c)[0]
_n = struct.unpack_from('<H', pe, _p + 6)[0]
_st = _p + 24 + struct.unpack_from('<H', pe, _p + 20)[0]
sec = [struct.unpack_from('<IIII', pe, _st + 40 * j + 8) for j in range(_n)]


def rpe(rva, k):
    for vs, va, sz, off in sec:
        if va <= rva and rva + k <= va + max(sz, vs):
            return pe[off + rva - va:off + rva - va + k]


def rel(va, k):
    return elf[va + 0x4000:va + 0x4000 + k]


def patched(va, k=5):
    a = rpe(va + 0x10000, k)
    return None if a is None else a != rel(va, k)


def hexs(v):
    try:
        return int(v.split()[0], 16)
    except Exception:
        return None


def load(path):
    return list(csv.DictReader(open(path, encoding='utf8'), delimiter='\t'))


def tables():
    src = open(WT + 'crates/skylinevice-arena-host/src/prim/startup_prim_keyedtarget.rs', encoding='utf8').read()
    out = {}
    for name in ('TEXTURE_RETURNS', 'BUFFER_RETURNS'):
        m = re.search(r'const ' + name + r': &\[u32\] = &\[(.*?)\];', src, re.S)
        if m is None:
            raise ValueError(f'missing keyedtarget table {name}')
        body = re.sub(r'//[^\n]*', '', m.group(1))
        out[name] = {int(x.replace('_', ''), 16) for x in re.findall(r'0x([0-9a-fA-F_]+)', body)}
    return out


SHARED_LEAF = {  # sink -> (label, owning sibling package)
    0x000227E0: ('ProcessDeferredRendererOperations', 'g5 (row 175)'),
    0x011F7180: ('RolloverRendererCommandContext', 'g1/g9 (frame commands)'),
    0x08515FC0: ('InternShaderStageCombination', 'g11'),
    0x00001340: ('InitAgcToolkitProgramBank', 'g11/g9'),
}


def classify_static(r, T):
    va = int(r['producer_va'], 16)
    k = max(1, len(r['stock_bytes']) // 2)
    hops = [h.split('@') for h in r['path'].split(';')]
    anc = [h[0] + '(entry)' for h in hops[:-1] if h[0].strip().isalnum() and patched(int(h[0], 16), 5)]
    anc += ['@' + h[1] for h in hops[1:] if len(h) > 1 and h[1].isalnum() and patched(int(h[1], 16), 5)]
    sink = hexs(r['sink'])
    sink_hook = bool(sink and not r['sink'].startswith('AGC') and patched(sink, 5))
    site = patched(va, k)
    # The return word follows the entire E8 rel32, not the last byte of it.
    # Restrict this lookup to original, verified direct calls to the factory.
    original_call = rel(va, 5)
    ret = (va + 5 if original_call[:1] == b'\xe8' and len(original_call) == 5
           and va + 5 + struct.unpack_from('<i', original_call, 1)[0] == sink else None)
    notes = r['notes'].lower()
    if r['coverage'] == 'guarded' or 'ud2' in notes or 'int41' in notes:
        return 'guarded', 'UD2/INT41 at the callsite (a guard is not a replacement)', 'open'
    if site:
        return 'native', 'callsite patched in tip PE', 'closed'
    if sink == 0x0386A690 and 0x040C3AA0 <= va <= 0x040C3EF8 and patched(0x040C3EF8, 5):
        return 'native', ('stock build then native realization at the 040C3EF8 exit cut '
                          '(startup_transient_a9_aa.rs, seven A9-AA records); entry hook replays stock by design'), 'closed'
    if sink in (0x0386A690, 0x0386BC10) and sink_hook and ret is not None:
        tab = T['TEXTURE_RETURNS'] if sink == 0x0386A690 else T['BUFFER_RETURNS']
        if ret in tab:
            return 'native', f'entry hook admits return word {ret:08X} (keyedtarget table)', 'closed'
        if anc:
            return 'uncovered', (f'return word {ret:08X} not in keyedtarget table; ancestor cut ' + ','.join(anc[:3]) +
                                 ' may claim it (admission unproven)'), 'open'
        return 'owner-refusal', (f'keyedtarget entry owner refuses return word {ret:08X} (not in admit table, no '
                                 'per-callsite owner, no cut ancestor): stock prologue replays, console half runs'), 'open'
    if sink_hook:
        return 'uncovered', 'primitive entry hook installed; per-caller admission not checked here', 'open'
    if anc:
        return 'uncovered', 'only a cut ancestor (' + ','.join(anc[:3]) + '); unconditional cover unproven', 'open'
    if r['coverage'] == 'native':
        return 'native', 'census coverage native (owner by sink/pool, no PE patch at site)', 'closed'
    return 'uncovered', 'no patch at site, ancestor hops or sink entry', 'open'


def main():
    T = tables()
    obs = {r['producer_va'] for r in load(D + 'target/rendermap/menu-x1/report/producer-first-hit.tsv')}
    hdr = ['pkg', 'root', 'site_elf', 'function', 'kind', 'owner', 'condition', 'stock_evidence',
           'observed_or_static', 'fix_status', 'note']
    out, cnt, seen = [], collections.Counter(), set()
    for r in load(D + 'target/census/shard-postgroup.tsv'):
        kind, cond, fix = classify_static(r, T)
        seen.add(r['producer_va'])
        out.append(['g7', r['root'][:50], r['producer_va'], r['sink'], kind, r['nearest_module'], cond,
                    'shard-postgroup path ' + r['path'][:160],
                    'observed-menu-x1' if r['producer_va'] in obs else 'static', fix, r['kind']])
    # walk over the 62 mode-8 inits registered by 037D30F0 that no shard had walked
    for p in json.load(open(NEW)):
        if p['site'] in seen:
            continue
        sink = int(p['sink'], 16)
        leaf = SHARED_LEAF.get(sink)
        roots = sorted({k.split(':')[0] for k in p['paths']})
        if patched(int(p['site'], 16), max(1, len(p['stock_bytes']) // 2)):
            kind, cond, fix = 'native', 'callsite patched in tip PE', 'closed'
        elif leaf:
            kind, cond, fix = 'uncovered', f'shared leaf {leaf[0]}; owner package {leaf[1]}', 'open'
        elif patched(sink, 5):
            kind, cond, fix = 'uncovered', 'sink entry hook installed; admission unchecked', 'open'
        else:
            kind, cond, fix = 'uncovered', 'no patch at site or sink entry', 'open'
        out.append(['g7', ','.join(roots)[:50], p['site'], f"{p['sink']} {p['sink_name']}", kind,
                    leaf[1] if leaf else '', cond, f"mode-8 init walk (r24-g7); via {p['function_name']}",
                    'static', fix, p['site_kind']])

    def pa(va):
        return 'patched' if patched(va, 5) else 'stock bytes'
    life = [
        ('0449C70B', 'outer return after group', 'stock-safe', 'startup_postgroup_map.rs (observe-only cut)', 'one-shot receipt, replays original', 'post-group-menu-path.md s1', 'static', 'closed'),
        ('041E4C7F', 'stage word [+0x12]=3', 'stock-safe', 'startup_postgroup_map.rs (observe-only)', '', 'handoff-postgroup-map', 'static', 'closed'),
        ('04498849', 'stage-3 enter 04498840 -> pump 0449A460', 'stock-safe', 'startup_postgroup_map.rs (observe-only)', 'CPU only; pump dword 0DCEC710 in {7,8} -> 0449BC20/0449BF50', 'handoff-postgroup-map', 'static', 'closed'),
        ('04498740', 'lifecycle handler states 0..6', 'stock-safe', 'none needed', 'CPU state machine', 'post-group-menu-path.md s1', 'static', 'closed'),
        ('01848C99', 'handshake arm byte 0AFAD5F4==1 && [[0DCECDE8]+0x1B3]==1', 'stock-safe', 'none needed', 'CPU wait on [0AFAD5F8]; stage-4 write at 01848D4E; polarity at first tick needs a witness', 'post-group-menu-path.md', 'static', 'open'),
        ('018497E7', 'stage-3 tick -> 06178690 raw-view cluster 02487D40', 'uncovered', 'none (primitive owner needed)', 'entered only if byte (r13>>0x30)!=0; inside [rsi+0x98] float !=0 and qword [rsi+0x248]==0', 'handoff-postgroup-map s3', 'static', 'open'),
        ('0184A1D1', 'stage-3 tick loop 04058CB0 over table 0BF1B3E0 (stride 0x88)', 'uncovered', 'none', 'count dword at table+4', 'handoff-postgroup-map s3', 'static', 'open'),
        ('0184A31A', 'tail jump 0411B0F0 VideoOut latency (sceVideoOutLatencyControl/Measure)', 'uncovered', 'boundary adapter, none installed', 'byte 0E3BEB40 and a1 != -1', 'handoff-postgroup-map s3', 'static', 'open'),
        ('0184DDFE', '0184DAF0 frame textures -> 01BCBCD0 (cfg nonnull)', 'owner-refusal', 'startup_prim_texfamily.rs 01BCBCD8 refuses nonnull cfg', 'borrowed streaming backing 0BF189E8/F0 or resolved [owner+0x48]; decode_frame_textures library owner exists, not wired', 'menu-x1 producer-first-hit 0184DDFE (observed in regular callback)', 'observed', 'open'),
        ('0184DE42', '0184DAF0 aux view -> 01BC71C0', 'owner-refusal', 'startup_prim_texfamily.rs / 01BC71C0 hook', 'needs root+alias provenance from 0184DDFE', 'menu-x1 producer-first-hit 0184DE42', 'observed', 'open'),
        ('08D55FDD', 'initial frame sceAudioOutOpen/Output/Close', 'uncovered', 'g13 audio package', 'audio adapter', 'handoff-postgroup-map s5', 'static', 'open'),
        ('08D57E20', 'AvPlayer output pair (state 0E7BB5B0 == 4, 0E7BB610 != 3)', 'uncovered', 'startup_postgroup_map.rs decode_av_output (not wired)', 'declines on zero extent or existing pair', 'handoff-postgroup-map', 'static', 'open'),
        ('044DAEDA', 'Audio update 044DAE50 sceAudioOut2PortGetState', 'uncovered', 'g13 audio package', 'AudioOut2 provider', 'menu-x1 producer-first-hit', 'observed', 'open'),
        ('037D30F0', 'registrar: 69 mode-8 init entries; 62 had never been walked by any shard', 'stock-safe', 'ps5_producer_census.py run (this package)', 'registration is CPU; the walk now covers all 69 (rows above carry root=<init fn>)', 'r24-g7 static_producers.json', 'static', 'closed'),
        ('08C01D50', 'dispatcher: inline call at 08C01F97 or job at 08C01E91 (job_flag)', 'stock-safe', 'none needed', 'CPU dispatcher; job_flag=1 entries run on worker 0228C3E0', 'post-group-menu-path.md s1', 'static', 'closed'),
    ]
    for site, fn, kind, owner, cond, ev, obsd, fix in life:
        out.append(['g7', 'lifecycle', site, fn, kind, owner, cond, ev + f' [PE {pa(int(site, 16))}]', obsd, fix, ''])
    for row in out:
        cnt[(row[4], row[9])] += 1
    with open(D + 'target/census/r24-gates-g7.tsv', 'w', encoding='utf8', newline='') as f:
        w = csv.writer(f, delimiter='\t')
        w.writerow(hdr)
        w.writerows(out)
    print(len(out), 'rows')
    for k2, v in sorted(cnt.items()):
        print(k2, v)


if __name__ == '__main__':
    main()
