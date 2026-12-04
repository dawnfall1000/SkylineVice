exec(open(r"D:/SkylineVice/target/wk-r37-d1/classify.py").read().split("\n# MAIN\n")[0])
import sys
OLD_CALL = json.load(open(D + 'calltargets.json'))
TREE = json.load(open(D + 'treepaths.json'))
ANC = json.load(open(D + 'anc_full.json'))
FNHOOK = json.load(open(D + 'fnhook.json'))

PRIM = {
    '01BC9780': 'skylinevice_prim_textureview(+_late)', '0135DB40': 'skylinevice_prim_rawview_entry/_late (+typedgrid)',
    '0386BC10': 'skylinevice_prim_keyedtarget_entry', '0386A690': 'skylinevice_prim_keyedtarget_entry',
    '01BC6540': 'skylinevice_prim_texfamily (root)', '01BCA490': 'skylinevice_prim_texfamily (sampled view)',
    '01BCA250': 'skylinevice_prim_texfamily (depth view)', '01BC7E10': 'skylinevice_prim_texfamily (color backing)',
    '01BC71C0': 'skylinevice_prim_texfamily (aux color view)', '025D58D0': 'skylinevice_prim_typedgrid_entry',
    '014CCAA0': 'skylinevice_prim_typedgrid_entry',
}
INNER = {
    '014C9990': ('skylinevice_prim_misc_bind_structured_factory @014C9BB4',
                 'the console step of 014C9990, call 014C9BB4 -> 014CA270 (structured backing/view), is a jmp to the installed structured-factory owner (exits 014C9BB9 native, 014CA270 stock replay only for refused shapes); its 01BCB3A0 state-block call 014C9CA1 is texfamily-owned'),
    '02C1F370': ('skylinevice_stage3_seeded_uniform @02C1F3B7 + skylinevice_prim_misc_bind_read_view @02C1F6AE',
                 'upload 02C1F370 is lowered at 02C1F3B7 (seeded-uniform owner) and its view bind at 02C1F6AE (bind_read_view owner); 01BCB3A0 at 02C1F3F5 is texfamily-owned'),
    '02F38DC0': ('skylinevice_prepare_row180_{generic,graph,named}_scope @02F38E5A',
                 'ConstructRetailNamedRecordRegistryShell publication at 02F38E5A is a jmp to the installed row-180 scope owner; the shell has no INT41 (r26-s1 02F38D1A closed: s4 owns completion spans)'),
    '01BC9700': ('skylinevice_prim_textureview (via 01BC9780)',
                 '01BC9700 is a CPU wrapper whose only console step is 01BC975D -> 01BC9780 ConstructTextureViewOfExistingBacking, owned by the textureview primitive'),
    '01BCBCD0': ('skylinevice_prim_texfamily (WHICH_TEXTURE_BACKING, hooked at 01BCBCD8)',
                 'texture backing constructor 01BCBCD0 is hooked at entry+8 by the texfamily owner; its 01BCB3A0/01BCADB0/01BCBAB0 callees are texfamily/rawview-owned'),
    '0386E900': ('per-callsite arms 0386E98C..0386EB9B',
                 'every console step of 0386E900 (01BC6540, 01BC9780, 025D58D0 x5, 0135DB40 x5, 0386BC10) is a primitive-owner entry or a patched per-callsite arm'),
    '025D3360': ('typedgrid arms 025D3426/58/83 + rawview primitive',
                 '025D58D0 calls of 025D3360 are patched typedgrid arms (r34-b: "row 180 G5 root 0x025d3426/58/83 ... bytes 0x200"); raw views go through the rawview primitive'),
    '0386AB80': ('skylinevice_prim_keyedtarget_entry (arm 0386AC3D)',
                 'console step of 0386AB80 is 0386AC3D -> 0386A690, a patched arm into the keyedtarget owner'),
    '01BC8CF0': ('textureview/texfamily primitives',
                 '01BC8CF0 console steps are 01BC9780 (textureview) and 01BCA490 x8 (texfamily sampled views) only'),
    '02996430': ('typedgrid/rawview arms 029964A1..02996669 + skylinevice_row180_effect_declare',
                 'classifier 02996430: every 025D58D0/0135DB40/014CCAA0 call is a patched typedgrid/rawview arm; 03948FC0 effect declare is native'),
    '02C22BF0': ('skylinevice_row180_ph_g2 @02C22ED4/02C22F04',
                 'console steps of C21 02C22BF0 (02C22ED4 -> 02C228A0, 02C22F04 -> 02C1FF10) are patched ph_g2 arms'),
}
TRANSIENT = ('stock tag-2 transient planner node (CPU bookkeeping): 040D4180 InitTransientTextureBackingNode fills a heap backing '
             'and registry entry consumed only by the row-252 placement drain 0852FE10, whose slot body (pool 0E3D1F00, '
             'legacy table 0E7BBC58, deferred views 0E3D1F08/10/18) is natively replaced by startup_row252_placement.rs; '
             'texfamily replays tag-2 arms stock by design; r34-b: row 180 complete, 189 mode-1 frames presented')
ROLL = ('unreachable on row 180: path enters 01963F50 from 019654B0@01965527 with rdi = a local 0x730-byte stack copy '
        '(rbp-0x750) of [0DCCA190]+0x10; every r14 use (rollover 01964ED6 -> 011F7180 and its deferred drain/program bank, camera binding 01964DF3) '
        'is dominated by the gate 01964807..01964822, which requires the TLS renderer-ctx owner [tls+0x1320] == rbx (that fresh local copy) '
        'and ctx r14 = [tls+0x1318] != 0; nothing publishes the copy address to TLS, so the gate is false (agrees with the row-180 drain walk, '
        'IDA 021D14A0 DrainRetailStreamingCompletions). 0196D630 entry is a UD2 in the r21 stage and r34-b row 180 completed without it')


def full_path(x):
    for _, _, p in TREE.get(norm(x['site_elf']), []):
        if p:
            return p.split(';')
    return x['path']


def decide(x):
    p = full_path(x)
    x['fullpath'] = p
    if x['site']:
        return None
    if '01964ED6' in p or '01964DF3' in p:
        return ('closed', 'unreachable', 'none (static-infeasible gate 01964822)', ROLL)
    for e in p[:-1]:
        d = ANC.get(e)
        if not d:
            continue
        tgt = OLD_CALL.get(e)
        exits = d.get('exits', [])
        if d.get('bridges') and tgt and tgt not in exits and not d.get('unbounded'):
            return ('closed', 'unreachable', f'{"/".join(d["bridges"])} at {e}',
                    f'path ancestor {e} (stock call -> {tgt}) is a jmp to an installed thunk in the r21 stage '
                    f'(bridges {", ".join(d["bridges"])}; exits {", ".join(exits)}); the stock callee {tgt} is not an exit, '
                    f'so this leaf is not reached through row-180 path {";".join(p)}')
    if x['later_closed']:
        l = x['later_closed'][0]
        return ('closed', (l.get('kind') or 'closed'), (l.get('owner') or '')[:80],
                f'superseded: same site closed in {l["_file"]} ({(l.get("kind") or "")}; {(l.get("note") or l.get("condition") or "")[:160]})')
    if x['sinkd'] and x['sink'] in PRIM:
        d = x['sinkd']
        return ('closed', 'native', PRIM[x['sink']],
                f'primitive owner: sink {x["sink"]} entry is patched in the r21 stage ({d["old"]}->{d["new"]}, bridges '
                f'{", ".join(d["bridges"])}); the owner serves every caller and replays stock only for refused shapes '
                f'(exit {", ".join(d["exits"])}); r34-witness-b: row 180 completed with no trap/refusal at this primitive')
    if x['sink'] in INNER:
        o, why = INNER[x['sink']]
        return ('closed', 'native', o, why + '; r34-witness-b: row 180 completed with no trap')
    if x['sink'] in ('040D4180', '08543290'):
        return ('closed', 'stock-safe', 'stock (kept); consumer startup_row252_placement.rs', TRANSIENT)
    fh = FNHOOK.get(x['site_elf'])
    if fh:
        return ('closed', 'native', f'{"/".join(fh["bridges"])} at containing fn {fh["fn"]}',
                f'inline pool/table access inside {fh["fn"]}, whose entry is a jmp to the installed owner ({", ".join(fh["bridges"])}); '
                f'the stock body (exit {", ".join(fh["exits"])}) runs only as the owner\'s stock replay for refused shapes; '
                f'r34-witness-b: row 180 completed')
    return None


# MAIN
if __name__ == "__main__":
    dec = {}
    for x in R:
        dec[x['site_elf']] = decide(x)
    print(C((v[0], v[1]) if v else None for v in dec.values()))
    for x in R:
        if not dec[x['site_elf']]:
            print(x['site_elf'], x['r']['function'][:30], x['sink'], x['r']['condition'][:40], '|', ';'.join(x['fullpath'])[:140])
