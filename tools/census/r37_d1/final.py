"""r37-d1: emit census/r37-gates-d1.tsv (one row per open g3 input row, same merge key)."""
exec(open(r"D:/SkylineVice/target/wk-r37-d1/decide2.py").read().split("\n# MAIN\n")[0])
PATHFN = json.load(open(D + 'pathfn.json'))
OUT = r'D:/SkylineVice/target/census/r37-gates-d1.tsv'
R34 = 'r34-witness-b (189 frames, row 180 complete, stop at row 181 vertex owner)'

INNER['03868800'] = ('skylinevice_prepare_deferred_lighting_targets @03868434 + texfamily primitives',
                     '03868800 -> 03868620 attachment planner: its console steps are 01BC7E10 (texfamily color backing), 01BC6FD0 -> 01BC71C0 and 01BC6E60 -> 01BC7E10 (texfamily); 03868823 is the c26 scene-flag reader guard; r34-b logged "deferred-lighting child images 31/1c/3d"')

INNER['03864800'] = ('primitive owners (texfamily 01BCA490, textureview 01BC9780 x7, 03868800 planner, 08543290 transient)',
                     'C26 slice planner 03864800 runs stock (the c26 planner cut at 03864662 is not armed in the r21 stage); its console steps are 01BCA490 '
                     '(texfamily), 01BC9780 x7 (textureview), 03868800 (attachment planner whose steps are texfamily) and 08543290/0386A650 (tag-2 transient / '
                     'keyed planner bookkeeping, consumed natively at row 252); r34-b logged the postfx LUT volume and row 180 complete')

WEATHER = ('witness', 'guarded', 'startup_row180_weathering3.rs skylinevice_row180_weathering3_reader (focused stop)',
           'r21 stage: site is a jmp to the weathering3 reader thunk (STOCK unless the effect cell holds the native weathering effect, else a typed stop '
           '"row 180 weathering3: reader at ELF <site> reached the native weathering effect (unported native recorder)"). r34-b published the native '
           'effect ("row 180 weathering3: effect ... published, selectors [00..03]") and logged no reader line in 189 frames, so no weathering '
           'reader ran before the row-181 stop. WITNESS: first "weathering3: reader at ELF" line (site + frame) after rows 181-189 complete; '
           'if it appears, the native weathering compute/draw recorder (0633B760 frame driver, 0369E590 caller) is the next cut')
HAND = {
    '0633BFE2': WEATHER, '0633C3E5': WEATHER, '0633C8E8': WEATHER, '0633D99A': WEATHER, '0633AF55': WEATHER,
    '0315DCFC': WEATHER, '0134F1F6': WEATHER, '0134F3F4': WEATHER,
    '0633D9AE': ('witness', 'guarded', 'behind 0633D99A weathering3 reader',
                 'bank 0B3F4FA0 reader runs only after 0633D99A, whose weathering3 reader stops with a typed message when the native effect is reached; '
                 'r34-b: no reader line in 189 frames. WITNESS: same as 0633D99A (first "weathering3: reader at ELF 0x633d99a")'),
    '064D7DDD': ('witness', 'guarded', 'startup_color_picker.rs skylinevice_color_picker_admit @02F31FDF + ph_g4 keyed 0386B3CB',
                 'r34-b: 02F31FDF admit passed (row 180 complete; "ColorPicker (key 0x26b43b10, caller ELF 0x2f31f94)" registered) but the 560x16 sRGB '
                 'target at 0386B3CB was refused by our owner: "row 180 G4 keyed 0x0386b3cb left stock: unexpected G4 attachment shape '
                 '[30,02,10,00,01,00,01,1d,00,00,01,00,00,00]" (deliberate: SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET unset because the ColorPicker '
                 'raster + CS_Reduction recorder 02F320F0/01317B80/013175E0 has no verified native pipeline). The stock backing has no native owner, so '
                 'its frame-time readers refuse. WITNESS: first ColorPicker reader/recorder refusal after row 181 (site, effect key 0x26b43b10); '
                 'next cut = native ColorPicker raster + CS_Reduction recorder, then arm the 0386B3CB target'),
    '08516025': ('closed', 'unreachable', 'skylinevice_prepare_startup_weathering at 064D2B11 (site itself a guarded UD2)',
                 'row-180 path 064E8D28;064D2B11;0394920A;0851E48D;0851FC70;085157B7;08516025: ancestor 064D2B11 (stock call -> 03948FC0) is a jmp to the '
                 'weathering declaration thunk (exits 064D2B16/064D2CD0 only), so 08515FC0 is not reached from row 180; the site keeps its UD2 '
                 '(sceAgcCreateInterpolantMapping) for other roots (g11)'),
    '0851604F': ('closed', 'unreachable', 'skylinevice_prepare_startup_weathering at 064D2B11 (site itself a guarded UD2)',
                 'as 08516025 (sceAgcCreatePrimState); not reached from row 180 because 064D2B11 never calls 03948FC0 in the r21 stage'),
    '064D7DE2': ('closed', 'native', 'startup_row180_ph_g4.rs keyed roots + texfamily (aux 0386B53C -> 01BCA490)',
                 '0386B4A0 G4 targets: keyed roots are ph_g4 cuts; the formerly unmatched aux 0386B53C is a call to 01BCA490, now the texfamily sampled-view '
                 'primitive entry (patched); r34-b row 180 complete. The ColorPicker 0386B3CB refusal is tracked on 064D7DDD'),
    '064D7EE7': ('closed', 'native', 'skylinevice_prepare_row180_named_scope @02F38E5A',
                 'named shells 02F36922/02F3695B call 02F38DC0, whose publication is lowered at 02F38E5A by the row-180 scope owner (leaf rows closed native); '
                 'r34-b row 180 complete'),
    '064D7EF1': ('closed', 'native', 'keyedtarget arm 0386AC3D + typedgrid/rawview',
                 '02523CB0 raw views: 02523CE1 -> 0386AB80 (keyedtarget arm) and 02523D6A -> 025D3360 (typedgrid arms + rawview primitive); all leaves closed; '
                 'r34-b row 180 complete'),
    '064D7EF6': ('closed', 'native', 'skylinevice_row180_ph_g2 + seeded_uniform/bind_read_view',
                 'EntityMask 02F33D80: 02F3401F -> 02C22BF0 (ph_g2 arms 02C22ED4/02C22F04) and seed 02C1FF9F -> 02C1F370 (seeded-uniform 02C1F3B7, '
                 'bind_read_view 02C1F6AE); all leaves closed; r34-b row 180 complete'),
    '064D7F0A': ('closed', 'native', 'skylinevice_row180_intern_alt (0252DC90) + CPU state interns',
                 'C21 02F33C10 only interns CPU depth/raster states (02F34430 -> 02F34470, 02F35720 -> 02F35760, stock CPU) and tail-jumps to 02531900, whose six '
                 '0252DC90 render-config alternates are the native intern_alt owner with patched readers (025319AA..02531CC5); the variant selection ran without '
                 'a trap in r34-b (row 180 complete)'),
    '064D8997': ('closed', 'native', 'startup_row180_tailB.rs + startup_row180_c28rec.rs + structured-factory owner',
                 'C28 03507B50: r34-b "billboard_nobump: 32 selectors resolved (26 present)" (native flag set, parameter-block builder 03949320 skipped); '
                 '064DA1D0 -> 014C9990 is lowered at 014C9BB4 (the stock 014C9CC9 INT41 fallback did not fire: row 180 complete)'),
    '00C82637': ('closed', 'unreachable', 'startup_row180_tailB.rs (03508477 skip to 035088DE)',
                 'pool use in 00C81BD0 is reached only through the parameter-block builder 03949320 called at 03508477; tailB replaces that call and jumps to '
                 '035088DE while its native flag is set; r34-b logged "billboard_nobump: 32 selectors resolved", i.e. the builder was skipped'),
    '00AC48AA': ('closed', 'stock-safe', 'stock (kept)',
                 'aggregate descriptor-table geometry read (0E3BEC80/90/94/A0) in 00AC46D0 via C28 tail 0350955A -> 02273EA0; a null or foreign table would AV at '
                 '00AC48CB; r34-b row 180 completed with no AV, so the read is either not taken or reads the stock table. Observed only, not a native lowering'),
    '00C890C3': ('closed', 'stock-safe', 'skylinevice_retire_startup_ped_samplers at 04189FA2, stock destructor',
                 'descriptor-word pool-membership test in 00C88D30, reached from the receiver destructor 063DB5F0 after the native ped-sampler retire at 04189FA2 '
                 '("the stock caller still destroys all CPU contents"); native receivers never hold pool words (null skip at 00C890BD); r34-b: '
                 '"ped samplers for receiver ..." and row 180 complete without INT41'),
    '00C891E0': ('closed', 'stock-safe', 'skylinevice_retire_startup_ped_samplers at 04189FA2, stock destructor',
                 'as 00C890C3 (aggregate-table membership test)'),
    '0852E176': ('closed', 'stock-safe', 'stock (kept); consumer startup_row252_placement.rs',
                 'CPU publication of a deferred view into list 0E3D1F08 (01BCDF60 -> 0852E140); the only consumer, the row-252 drain 0852FE10, drains 0E3D1F08 '
                 'natively (startup_row252_placement.rs step 4); r34-b row 180 complete, mode-1 frames presented'),
}
for s in ('00C94B9F', '00C94DFF', '00C94F09'):
    HAND[s] = ('closed', 'native', 'skylinevice_prim_texfamily_free (retire cut 00C94B85, which=1)',
               'pool use in 00C94A80 (inlined shared backing destructor, menu-path skeleton walk) follows the texfamily retire cut at 00C94B85, which retires '
               'the native records/state block/backing before the stock body frees CPU memory; static only (not observed in r34-b)')


def decide_all(x):
    s = x['site_elf']
    if s in HAND:
        return HAND[s]
    d = decide(x)
    if d:
        return d
    p = x['fullpath']
    for e in p[1:]:
        pf = PATHFN.get(e)
        if pf and pf['hook'] and pf['hook'].get('bridges'):
            h = pf['hook']
            return ('closed', 'native', f'{"/".join(h["bridges"])} at {pf["fn"]} {pf["name"]}'.strip(),
                    f'reached only inside {pf["fn"]} {pf["name"]} (path element {e}), whose entry is a jmp to the installed primitive owner '
                    f'({", ".join(h["bridges"])}; stock body via exit {", ".join(h["exits"])} only for refused shapes); r34-b row 180 complete')
    return None


rows_out = []
stat = collections.Counter()
for x in R:
    r = x['r']
    d = decide_all(x)
    if d is None:
        raise SystemExit(f'undecided {x["site_elf"]}')
    status, kind, owner, why = d
    obs = 'static+observed' if ('r34' in why and 'static only' not in why) else 'static'
    if 'unreachable' == kind and 'r34' in why:
        obs = 'static+observed'
    stat[(status, kind)] += 1
    rows_out.append({
        'pkg': 'g3', 'root': r['root'], 'site_elf': r['site_elf'], 'function': r['function'], 'kind': kind, 'owner': owner,
        'condition': r['condition'], 'stock_evidence': r['stock_evidence'], 'observed_or_static': obs, 'fix_status': status,
        'note': f'r37-d1 re-judged vs restructure/r21 stage sha ecd58a32 + {R34}: ' + why, 'reached_on_menu': r['reached_on_menu'],
    })
cols = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note reached_on_menu'.split()
with open(OUT, 'w', newline='', encoding='utf-8') as f:
    w = csv.DictWriter(f, cols, delimiter='\t', lineterminator='\n')
    w.writeheader()
    w.writerows(rows_out)
print(len(rows_out), stat)
