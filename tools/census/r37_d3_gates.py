"""R37 d3: re-judge the open v3 row-189 stage rows (all stages except 03C5E130/03C589F0).

Offline and deterministic. Inputs: the merged gate census, the stock ELF, the stock menu x1 tables and
the r34-witness-b values. Output: census/r37-gates-d3.tsv (one row per input row, same
root/site_elf/function/condition key so the merge supersedes it).

Usage: py -3.12 -I tools/census/r37_d3_gates.py <target-dir> <eboot.elf> <out.tsv>
"""
import csv
import mmap
import re
import struct
import sys
from collections import Counter
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64

csv.field_size_limit(1 << 30)
target, elf_path, out_path = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])

STAGE_SKIP = ('03C5E130', '03C589F0')
HEADER = ['pkg', 'root', 'site_elf', 'function', 'kind', 'owner', 'condition', 'stock_evidence',
          'observed_or_static', 'fix_status', 'note', 'reached_on_menu']

# ---- sinks whose entry the stock menu x1 run hooked (each has observed callers in
# menu-x1-observed-producers.tsv / menu-path-tree.tsv). A caller of one of these that the x1
# run never reported was not executed in that run.
X1_WATCHED = {
    '01BCB3A0': 'AllocateRendererResourceRegistryEntry', '025D58D0': 'CreateRetailTypedDisplayGridBuffer',
    '014CA270': 'sub_14CA270 (inline 014CA2C8)', '014C9990': 'sub_14C9990', '0135DB40': 'sub_135DB40',
    '0386A690': 'CreateKeyedRenderTargetAndView', '02C1F370': 'sub_2C1F370',
    '01BC9780': 'ConstructTextureViewOfExistingBacking', '01BC71C0': 'BuildAuxiliaryColorTarget',
    '08517340': 'BuildColorTargetViewDescriptor', '01BCBCD0': 'sub_1BCBCD0',
    '040D4180': 'InitTransientTextureBackingNode', '01BCA490': 'sub_1BCA490',
    '01BCC370': 'InitializeTargetResourceRegistryEntry (x1 sink 01BCC475)',
}
# ---- sinks owned at the primitive entry by an engine-shape owner with a typed refusal.
SHAPE_OWNER = {
    '01BC6540': 'prim_texfamily WHICH_ROOT (key==0 arm); transient arm replays stock bookkeeping',
    '01BCADB0': 'prim_texfamily WHICH_NORMALIZED_VIEW', '01BCA490': 'prim_texfamily WHICH_SAMPLED_VIEW',
    '01BCB3A0': 'prim_texfamily WHICH_STATE_BLOCK', '01BCBCD0': 'prim_texfamily WHICH_TEXTURE_BACKING',
    '01BC7E10': 'prim_texfamily WHICH_COLOR_BACKING', '01BC71C0': 'prim_texfamily WHICH_AUX_COLOR_VIEW',
    '002F2630': 'prim_texfamily (attach_ps5_prim_texfamily.py:82) shared destructor',
    '01BCBAB0': 'prim_texfamily / prim_rawview inline image descriptor release',
    '01BC9780': 'prim_textureview (unrouted request on a native backing traps)',
    '0386A690': 'prim_keyedtarget (key!=0 native; key==0 -> 01BC7E10 texfamily)',
    '0386BC10': 'prim_keyedtarget (key!=0 native; key==0 -> 025D58D0 typedgrid)',
    '040D4180': 'prim_keyedextra / prim_keyedroot', '02C16D50': 'prim_misc', '014C9990': 'prim_misc',
    '02C1F370': 'prim_misc', '01375960': 'prim_misc', '014CA270': 'prim_misc',
    '0135E150': 'prim_rawview', '01BCC370': 'prim_texfamily/keyedtarget registry init',
    '01BCBC30': 'texfamily registry-entry release (state block owner)',
    '08516FE0': 'startup_transient_transition (postgroup_sites) wrapper bookkeeping',
    '08517340': 'startup_transient_transition (postgroup_sites)',
    '085177B0': 'prim_keyedtarget depth wrapper', '08517A80': 'prim_texfamily/row252 placement',
    '03E93650': 'startup_ui_deferred_views / ui_shader_fuse',
}
PRIM_MISC = {'014C9990', '02C1F370', '02C16D50', '01375960', '014CA270'}
# Static reach proof (target/wk-r37-d3/reach.py: recursive descent, depth 5, direct calls and tail jumps, RIP
# references to the legacy pools 0E3BEC80/0E3BEC30/0E3D1F08/10/18/0E7BBC58/0E3B51E0): none of these reaches a
# console primitive entry or a pool cell. Indirect `call [rax]` (vtable slot 0, record destructors) is not followed.
SHADER_FUSE = {'08514DC0', '08515FC0', '085058A0', '0850EF30', '0850FEF0', '08510CB0', '08511CA0', '08512C90'}
STOCK_SAFE = {
    '02F38DC0': 'ConstructRetailNamedRecordRegistryShell is the CPU shell producer (row180_named_scopes hooks it for scope identity); reach depth 5: libc plts only, no console entry, no pool cell',
}
for _s in SHADER_FUSE:
    STOCK_SAFE[_s] = ('shader program/combination producer: reach depth 5 touches only the provider-served CPU shader helpers '
                      '(sceAgcCreateShader/CreatePrimState/CreateInterpolantMapping/GetFusedShaderSize/FuseShaderHalves, implemented in the '
                      'pinned AnyPS5 libSceAgc with host tests ShaderHelpers.cpp/ShaderFusion.cpp) and libc plts; no console primitive, no legacy pool cell. '
                      'Producer side only: the native pipeline creation from the recorded combinations (prim_keyedextra/sv-shader) is the shader packages')
OPEN_NOTE = {
    '0011FFF0': ('0011FFF0 is the legacy descriptor-pool slot pop (reads [0E3BEC80] cursor/limit, INT 41 on exhaustion) and 025D1FC0/025D21D0 '
                 'store its slot at view+0x18 and encode a buffer descriptor (dfmt 0x5204 / 0x30005004 words): a console descriptor producer with '
                 'no native owner and no x1 watch. Needs a native view owner at 025D1FC0/025D21D0 (engine meaning: root+0x18 data pointer, recipe '
                 'first/count/stride) or a proof the callers are unreachable'),
    '08516B20': ('08516B20 walks the deferred transient queue 0E3D1F08 (CPU list over guest records); its drain-side console half is replaced by '
                 'row252 placement, but this walker has no owner and no x1 watch: needs an IDA caller walk before a stock-safe claim'),
    '0852E140': ('0852E140 walks 0E3D1F08 and calls 01BCBAB0 (inline descriptor release, texfamily/rawview owned by native identity); '
                 'no owner for the walker and no x1 watch: needs an IDA caller walk'),
}
GRID = {'025D58D0', '0135DB40'}

md = Cs(CS_ARCH_X86, CS_MODE_64)
f = elf_path.open('rb')
elf = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
o, e, n = struct.unpack_from('<Q14xHH', elf, 32)
segs = [struct.unpack_from('<II6Q', elf, o + i * e) for i in range(n)]


def rd(va, size):
    for k, _, off, base, _, ln, *_ in segs:
        if k == 1 and base <= va < base + ln:
            return bytes(elf[off + va - base:off + va - base + min(size, base + ln - va)])
    return b''


def decode(va):
    ins = list(md.disasm(rd(va, 16), va, 1))
    return ins[0] if ins else None


def sinks_of(note):
    m = re.search(r'sink (\w+)', note)
    return m.group(1) if m else ''


obs = {}
for r in csv.DictReader((target / 'census/menu-x1-observed-producers.tsv').open(encoding='utf-8'), delimiter='\t'):
    obs[r['producer_va'].upper()] = r
wit = {}
for r in csv.DictReader((target / 'census/r25-witness-values-r34-witness-b.tsv').open(encoding='utf-8'), delimiter='\t'):
    wit.setdefault(r['site_elf'].upper(), []).append(r)

rows = list(csv.DictReader((target / 'census/r24-gates-master.tsv').open(encoding='utf-8'), delimiter='\t'))
mine = [r for r in rows if r['pkg'] == 'v3' and r['fix_status'] == 'open' and 'row189' in r['root']
        and not r['root'].endswith(STAGE_SKIP)]


def first_site(r):
    return r['site_elf'].split(';')[0].replace('0x', '').strip().upper()


def witness_tags(r):
    tags = []
    for s in r['site_elf'].replace('0x', '').upper().replace(',', ';').split(';'):
        for w in wit.get(s.strip(), ()):
            tags.append(f"{w['pkg']}/{w['tag']}={w['status']}")
    return sorted(set(tags))


def verify_site(r, sink):
    """Byte-check the call at the site against the sink; returns (ok, text)."""
    if not sink:
        return None, ''
    va = int(first_site(r), 16)
    ins = decode(va)
    if ins is None:
        return False, f'site {va:08X} not file-backed'
    if ins.mnemonic in ('call', 'jmp') and ins.op_str.startswith('0x'):
        tgt = int(ins.op_str, 16)
        ok = f'{tgt:08X}' == sink or (sink == '014CA270' and 0x14CA270 <= tgt < 0x14CA600)
        return ok, f'{ins.mnemonic} {ins.op_str} at {va:08X}' + ('' if ok else f' (sink {sink}: inline/indirect use, not a direct call)')
    return None, f'{ins.mnemonic} {ins.op_str} at {va:08X} (non-call: inline use inside the sink body or pool access)'


out = []
for r in mine:
    sink = sinks_of(r['note'])
    site = first_site(r)
    stage = r['root'].split('stage ')[-1]
    x1 = site in obs
    ok, ins_text = verify_site(r, sink)
    tags = witness_tags(r)
    status, kind, ev, note, obsv = 'open', r['kind'], r['stock_evidence'], '', 'static'
    reached = 'yes'
    f_ = r['function']
    cond = r['condition']

    hand = (not sink) or any(k in r['function'] for k in ('vfx_vbuffer', 'visibility_consumer', 'sky_ambient', 'VFX', 'sky/ambient', 'visibility'))
    if hand:
        # hand-audited owner-refusal / conditional rows
        if 'vfx_vbuffer' in f_ or 'VFX vbuffer' in f_ or 'visibility' in f_.lower() or 'sky' in f_.lower():
            status = 'witness'
            kind = 'guarded'
            note = ('typed refusal at the owner (REJECT -> UD2 / "needs native lowering") when any listed reader runs; '
                    'row 189 was never reached by a native boot (r34-b stops in row 181), so the armed-silent r25 probes '
                    f'({", ".join(tags) or "none"}) are not a negative. Witness: first row-189 boot, any hit at the listed '
                    'site: capture live receiver/root, selected field and consumer target; lower at the bind builders if hit.')
        elif 'dependency order' in f_:
            status, kind = 'open', 'owner-refusal'
            note = ('row 189 starts after rows 188 and 181 retire; r34-b: row 180 passes, stop in the row 181 vertex owner '
                    '(r36-c1 owns it). No row-189-local cause; closes when row 181 retires.')
        else:
            status, kind = 'witness', r['kind']
            note = ('first row-189 boot value needed: ' + (r['note'].split('witness:')[-1].strip() if 'witness:' in r['note'] else r['note'])
                    + f' (r25 probes: {", ".join(tags) or "none armed"}; armed-silent = row 189 not reached, not a negative)')
    elif site == '01BC975D' and any('observed' in t for t in tags):
        status, kind, obsv = 'closed', 'native', 'observed (r34-b g14 resource_primitive_caller + _ret)'
        note = ('r34-b observed the call (rdi=guest backing, rsi=request, rax=non-null view returned) with no refusal or stop; '
                'prim_textureview serves 01BC9780 by backing identity')
    elif sink in STOCK_SAFE:
        status, kind = 'closed', 'stock-safe'
        note = STOCK_SAFE[sink]
        if x1:
            obsv = 'observed (stock x1) + static reach'
    elif sink in OPEN_NOTE:
        status, kind = 'open', r['kind']
        note = OPEN_NOTE[sink]
    elif sink == '08521AA0':
        status, kind = 'closed', 'native'
        note = ('08521AA0 deferred-view destroy: prim_rawview/textureview_late `retire` runs at entry; returns STOCK for views '
                'that are not native, so unclaimed callers run the stock unlink/free (CPU records only). Lifecycle hook is '
                'caller-independent')
    elif x1:
        obsv = 'observed (stock x1 menu run, svtr-cfi-caller)'
        if sink in PRIM_MISC or sink in ('01BCBCD0', '08517340', '01BC71C0', '01BCB3A0', '01BCC370', '040D4180') or sink in GRID:
            status, kind = 'witness', 'guarded'
            note = (f'stock executes this call on the menu path; {SHAPE_OWNER.get(sink, "typed-grid/raw-view owner")} claims by engine shape at '
                    f'the primitive entry and refuses typed. Not yet executed by a native boot (row 189 unreached). Armed r25 probes: '
                    f'{", ".join(tags) or "none"}. Witness: first row-189 boot, probe values at {site} and the owner status line')
        else:
            status, note = 'witness', f'observed in stock x1; owner {SHAPE_OWNER.get(sink, "?")}; witness probes {", ".join(tags) or "none"}'
    elif sink in X1_WATCHED:
        status, kind, reached = 'offmenu', r['kind'], 'no'
        obsv = 'static; stock x1 negative (sink entry hooked)'
        note = (f'stock menu x1 run hooked the {sink} entry ({X1_WATCHED[sink]}) and reported callers, but never executed this site '
                f'(site absent from menu-x1-observed-producers.tsv, which lists every executed watched producer; row 189 stage '
                f'{stage} itself runs in that run via 03C5E790). Scope limit: proves the stock main-menu frame only. ')
        if sink == '025D58D0':
            note += ('Guard: startup_prim_grid_roots now logs every unadmitted 025D58D0 caller once ("SkylineVice grid root: unadmitted '
                     '025D58D0 caller, return ...") so a native boot that reaches it names the return. Admission itself needs the '
                     'root cell readers lowered first (bind builders 08210420/0820E130, see handoff-r37-d3)')
        elif sink in SHAPE_OWNER:
            note += f'If reached: {SHAPE_OWNER[sink]} refuses typed.'
        if ok is False:
            note += f' Site decode: {ins_text}.'
    elif sink in SHAPE_OWNER:
        status, kind = 'witness', 'guarded'
        note = (f'primitive owned by engine shape ({SHAPE_OWNER[sink]}); refusal is typed (REJECT -> focused UD2 naming the caller return), '
                f'transient/tag-2 arms replay stock CPU bookkeeping consumed by row 252. The stock x1 run did not watch this sink entry, '
                f'so absence is not proven. Witness: first row-189 boot, any UD2/typed refusal at return {site}+5 (PE +0x10000); '
                f'armed probes: {", ".join(tags) or "none"}')
    else:
        status, kind = 'open', r['kind']
        note = f'sink {sink} has no installer owner and no x1 observation; decode {ins_text}. Needs an IDA walk of the primitive before a native owner or stock-safe proof'
    out.append(dict(pkg='v3', root=r['root'], site_elf=r['site_elf'], function=r['function'], kind=kind,
                    owner=r['owner'], condition=cond, stock_evidence=(r['stock_evidence'] + ' | r37-d3: ' + (ins_text or 'hand-audited row'))[:1500],
                    observed_or_static=obsv, fix_status=status, note=note, reached_on_menu=reached))

with out_path.open('w', encoding='utf-8', newline='') as fh:
    w = csv.DictWriter(fh, HEADER, delimiter='\t', lineterminator='\n')
    w.writeheader()
    w.writerows(out)
print(len(mine), 'input rows ->', len(out), 'rows')
print(Counter(r['fix_status'] for r in out))
print(Counter((r['fix_status'], r['kind']) for r in out))
