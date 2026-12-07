"""Join s8's retained evidence. Offline only; no debugger, GPU or title."""

import argparse
import collections
import csv
import json
import mmap
import re
import struct
from pathlib import Path


SCHED = '064E8D00 row180 -> 064D2A90(mode 2)'
FRAME = '0369E590 -> 0633B210/0633AA60 -> 0633B760'
C11 = '065086E0 -> 0633B760'
FIELDS = ('pkg root site_elf function kind owner condition stock_evidence '
          'observed_or_static fix_status note').split()


def tsv(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        return list(csv.DictReader(stream, delimiter='\t'))


def main(root):
    target = root / 'target'
    census = target / 'census'
    old = {r['site_elf']: r for r in tsv(census / 'r24-gates-g3.tsv')[:50]}
    c2 = {r['site_elf']: r for r in tsv(census / 'r25-gates-c2.tsv')[:20]}
    witness = collections.defaultdict(list)
    log = (target / 'ps5-menu-r25-witness.log').read_bytes()
    log = log.decode('utf-16' if log.startswith((b'\xff\xfe', b'\xfe\xff')) else 'utf-8', errors='replace')
    for i, line in enumerate(log.splitlines(), 1):
        match = re.match(r'^R25W pkg=g3 site=([0-9A-F]{8}) tag=\w+ .*tid=[0-9a-f]+\b', line)
        if match and '%p' not in line and 'unreadable=1' not in line:
            witness[match[1]].append(i)

    def live(site):
        return 'r25 witness log:' + ','.join(map(str, witness[site])) if witness[site] else 'r25: armed, no value'

    rows = []

    def add(site, fn, kind, owner, cond, evidence, status, note, *, root=SCHED, obs=False):
        rows.append(dict(zip(FIELDS, ('s8', root, site, fn, kind, owner, cond, evidence,
                                      'observed' if obs else 'static', status, note), strict=True)))

    def take(source, site, *, note=None, evidence=None, root=None, obs=None):
        r = source[site].copy()
        for field, value in (('note', note), ('stock_evidence', evidence), ('root', root),
                             ('observed_or_static', None if obs is None else 'observed' if obs else 'static')):
            if value is not None:
                r[field] = value
        r['pkg'] = 's8'
        rows.append(r)

    for site in ('064E8D28', '064D68BD', '0252F803', '0252F993', '0252F9D4', '03160A1F', '0633A1FE', '064D7E29', '064D8A69'):
        take(old, site)
    take(old, '0252F993+', note='No r25 bank-refusal message and same worker reached 064D6A16 and 064D8988; do not broaden admission for an unwitnessed alternate key.')
    rows[-1].update(kind='native', fix_status='closed', observed_or_static='observed', stock_evidence='r25 stderr:2227, cdb:1250,1265 (exact row continued)')
    add('064D6A16', 'CPU-only 03819340 layout/size estimator', 'stock-safe', 'stock sizer', 'result feeds aligned engine allocation at 064D6A82', live('064D6A16'), 'closed', '0x1000ff output RAX alone is not a GPU object or allocation receipt; see r25-c11 static sizing walk.', obs=True)
    for site, detail in {
        '064D8979': 'Outer return publishes shell; RAX is the canary, not factory AL. Need exact inner ancestry, both selected lanes at 00932D4E/06F6F773/06F7048F, refresh span and frame tag at 03185294/031852C2, and fence to permit overwriting.',
        '064D8988': 'Mode 2 reached, planner input 1,0x80,0,0x80,...,1 at 03864662. No 03864667 or 064D898D return. s1 owns 038648A5; after that, capture LUT root 0D6FF3F8, quality/enable latches and first 02D73FC0 live slot/sky stage work.',
        '064D89A6': 'Not reached on r25. Capture wrapper 0BE49928 and its +0 effect at 0642E807/8C3, both resolved draw IDs/mode-1 args and exact 08541150/08540FA0 branch.',
        '064D740A': 'Outer call returned. A canary return is not proof of all 58 static alternatives. Need selected first non-native leaf and trailmaprender wrapper/parameter stage contract; routed in r25-c11.',
        '064D7DD3': 'Outer call returned; no evidence of seed 02F2EB84 reached. Need owner+370 seed descriptor/0x150 bytes and first reader or classifier record with live selector.',
        '064D8997': 'Not reached on r25. Capture exact caller 0350814D/03828772, source key/N+1 span, assigned bank and eventual upload/fence. See c11 for alternatives.',
        '064D8992': 'No r25 hit proving the auxiliary arms. Need 041574B0 borrowed 0C08BB48/R12D and 03A6DBD4 live lane/retirement; see r25-c11.',
    }.items():
        ev = live(site)
        if site == '064D8988':
            ev += '; ' + live('03864662')
        take(old, site, note=detail, evidence=old[site]['stock_evidence'] + '; ' + ev, obs=bool(witness[site]))
    add('0394FFAC', 'shared Next4 constructor CALL (exact row parent 0394FDF3)', 'uncovered', 'attach_ps5_row180_next4.py:CREATE (disabled)', 'row expects (shell,0,0x5dc0,0x40,1,RBP-0x48;0x108,0x2d,0)', live('0394FFAC'), 'open', 'First-hit probe consumed foreign call before 064D8979: (shell,0,1,0xf8,1,0;8,0x2d,0). Re-arm with [RBP+8]==retail+0x395FDF3; capture AL at 0394FFB1 using same parent filter.')
    for site, operation in [('00932D4E', 'semantic binder'), ('03185252', 'map/refresh'), ('06F6F773', 'access record'), ('06F7048F', 'alternate access record')]:
        add(site, 'Next4 ' + operation, 'uncovered', 'startup_row180_next4.rs / disabled access guard', 'exact shell selected; child slots would stay null', 'stock ELF window and r24-p5 static walk', 'open', 'Need effective lane selected by stock shell/generation, recording ctx, and first use/last-use receipts. Refresh also needs 0C62BAA8 records and 0C62BAA0 source bytes before the map/copy.')
    add('03864662', 'mode-two C26 planner ingress', 'uncovered', 'startup_row180_c26_planner.rs (arm_c26 off)', 'mode 1 LUT invocation', live('03864662'), 'open', 'Do not claim 03864667 returned. Capture after s1 fixes the earlier scene guard. Need live LUT identity, renderer context, selector/dispatch/target phases at 02D7419D..02D7499D.', obs=True)
    for site in ('02D7419D', '02D744A6', '02D748B3', '02D748FA'):
        add(site, 'C26 LUT deferred recorder', 'uncovered', 'startup_row180_c26_planner.rs (allocation/reader owner only)', 'queued 02D73FC0 after TLS scope select', 'r24-p5 static queued path', 'open', 'Capture live LUT and depth/color state, sky_dome/sky_system pass and shader identities, 0D51BD88/default cube alias generations and first writes, then prove native barriers and fence.')
    for site in ('0642E807', '0642E8C3'):
        add(site, 'shadowZCM wrapper -> effect load/selector', 'uncovered', 'attach_ps5_row180_p5_shadowzcm.py (opt-in guard only)', 'row-local wrapper read and downstream mode-1 appends', live('0642E807'), 'open', 'Need wrapper contents and both 00329E30 selector results before 08541150/08540FA0. A retained FXDB effect is not the wrapper.')
    add('038695D3', 'C11 sampler alias publication', 'native', 'startup_row180_post_weather.rs:publish', 'exact backing, placement generation and empty alias', 'r25 witness runner arms C11; default stage does not', 'closed', 'Publication only; no native access claimed.')
    for site, cell in [('0650872B', '0BF1FB00'), ('06508732', '0BF1FB08'), ('06508739', '0BF1FB10'), ('06508740', '0BF1FB18')]:
        add(site, f'C11 alias access {cell}', 'uncovered', 'startup_row180_post_weather.rs:acquire_weathering_accesses (not called)', 'armed alias shim reads native-null cell and skips stock access', 'ELF 06508718..06508995; ' + live('0650872B'), 'open', 'At 06508718 verify ESI=0x3D; use RBX after call at 0650871D. Capture ctx+1218C/+12110/+12114/+121B0, four alias/root/backing IDs and access generation before and after 0633B760.', root=C11)
    for site in ('0650879F', '065087E9', '06508830', '06508877', '06508995'):
        add(site, 'C11 access bookkeeping / pass body', 'uncovered', 'stock 0023F890 / 0633B760', 'non-null legacy IDs within table limit, before selected pass', 'ELF 065086E0..0650899A', 'open', 'Replace accesses and preserve dirty-field state in the same generation as C11 binding; see 0650872B.', root=C11)
    for site in ('02F38D1A', '02F38D35', '02F38D50', '0647CECD', '0647CEE8', '02F38D98', '02F38DB0', '02F36922', '02F3695B'):
        add(site, 'named completion CPU shell -> 02F38DC0', 'native', 'attach_ps5_row180_named_scopes.py:_CTOR / startup_row180_named_scopes.rs', 'exact caller/parent, live cell, hash/kind/policy', live(site) + '; staged producer 02F38E5A', 'closed', 'Witness tuple matches existing constructor route; completion signal/wait/retire is scoped separately, not implied by constructor success.', obs=True)

    notes = {
        '0369F58B': 'Both 0369F58B/F5BB reach 0633B210 after 0633AA60 on alternate instrumentation arms; preserve 0369F590 profiling cleanup separately from the common 0369F5C0 rejoin. Need one pass owner 0633B210 and native dispatch for 0633AA60.',
        '0633BFE2': 'Exact Weathering aux ordinal 3 from +0x48, selector [0B3F4EC0]; FXDB 908 stage 5-3146 CS_ClassifyWeatheringTiles key 3fc87fb63a6faeac, 16x16x1. Need resources/semantics, wave/atomic equivalence and ctx/work counts.',
        '0633C3E5': 'Exact aux ordinal 2 (VS 0-303, PS 1-6977 ModifyGBufferMirror); need live attachment/storage/viewport mapping and lower PS LDS/DPP/image writes, not dummy fullscreen draw.',
        '0633C8E8': 'Exact aux ordinal 4 from +0x60; FXDB 908 stage 5-3147 CS_GenerateWeatheringIndirectArgs key fb8bd27418104732, 8x8x1. 0633C880 binds UAV alias C09+8 when semantic word 0B3F53C8 is nonzero. Need descriptor placement/format and full per-record initialization by the writer; no blanket claim based on the alias name.',
        '0633D99A': 'Need first native effect reader and same-gen bank record/pass/attachments/stencil for i and i+0x40. Keep trap until both 0633B210 and C11 admissions preserve compute->graphics->compute->draw and downstream reads.',
        '0633D9EF': 'Shared Vulkan command half now exists. Keep 0633D9DE native-root guard and original 0006B7D0 for stock until producing dispatch record, linked pipeline, exact draw enable/flush/marker conditions, and args generations are proven. No shared primitive detour armed.',
        '0633AF55': 'Exact aux ordinal 0, not bank select. Need Reset/prepare writes and effect-global semantic/dispatch records at 0633B0F7.',
        '0315DCFC': 'Exact aux ordinal 5 from +0x78. Need selected thread owner RBX/R12, live +12198 row, dispatch group counts, resource aliases and completion receipt at 0315DEDD.',
    }
    for site in ('0197A7F0', '002EC68E', '0369F58B', '0633B2D1', '0633BFE2', '0633C3E5', '0633C8E8', '0633D99A', '0633D9EF', '0633AF55', '0315DCFC', '0134F1F6', '0134F3F4', '0369F17B'):
        take(c2, site, note=notes.get(site))
    add('0369F29F', 'earlier 0369E590 indirect caller', 'uncovered', '0006B7D0 stock', 'bind at 0369F17B, unknown args owner', 'menu-x1 boundary-hits: DrawIndirect <- 0006B7D0 <- 0369E590@0369F2A3', 'open', 'Need exact [0D42B1F8] ownership and args/offset at 0369F29F; never route through C09.', root=FRAME, obs=True)
    add('0633D9DE', 'C09 root load immediately before indirect draw', 'guarded', 'attach_ps5_row180_c07c08.py / startup_row180_ph_g3.rs:bank_reader', 'published native C09 root, selected GPU reader mode 1', 'ELF 0633D9DE..0633D9F4; menu-x1 boundary-hits 560..623', 'open', 'Mode 1 refuses native GPU access by design; retain trap until shared indirect arm has the live writer/args receipt.', root=FRAME, obs=True)
    add('041EB039', 'C09 backing (0x100 dwords) and 041EB067 full-range UAV alias', 'native', 'startup_row180_ph_g3.rs:prepare', 'exact parent 0252FBEB, independent device-local bytes; C09 root has INDIRECT_BUFFER usage', 'ELF 041EB00A..041EB067; in-memory attach confirms both windows', 'closed', 'Args backing and identity seam only; never treat unseeded bytes as initialized DrawIndirectCommand.', root=SCHED)

    with (census / 'r26-gates-s8.tsv').open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, FIELDS, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)
    print(len(rows), collections.Counter((r['kind'], r['fix_status']) for r in rows))
    write_ida(root, target)


def write_ida(root, target):
    entries = [
        (0x0394FFAC, 'CallNext4SharedStructuredAllocator', 'Verify parent 0394FDF3. r25 first-hit registers belong to a different invocation with count=1 and R9=0, not the two-lane 0x5DC0 recipe.', 'e8affb5eff'),
        (0x0650872B, 'LoadWeatheringC11SampledAlias0', 'After 0x3D scope select at 06508718, RBX is TLS renderer context. Four consecutive aliases 0BF1FB00..18 feed access records and 0633B760 at 06508995.', '4c8b2dce73a105'),
        (0x0633BFE2, 'SelectWeatheringTileClassifier', 'Weathering aux ordinal 3 via +0x48 stride 24, stage 5-3146. ClassifyWeatheringTiles, 16x16x1. Dispatch 0633C15A observed in menu-x1.', '488b05cf8e0b05'),
        (0x0633C880, 'LoadWeatheringIndirectArgsStorageAlias', 'C09 alias at 0B3F53C0; semantic nonzero at 0B3F53C8 selects context table +0x39C0. Shares 0x400-byte root 0B3F53B8.', '488b0d398b0b05'),
        (0x0633C8E8, 'SelectWeatheringIndirectArgsGenerator', 'Weathering aux ordinal 4 via +0x60, stage 5-3147. GenerateWeatheringIndirectArgs, 8x8x1; dispatch 0633CA6A observed. Native writer still needs output layout/initialization proof.', '488b05c9850b05'),
        (0x0633D9EF, 'DrawWeatheringVariantIndirect', 'Ctx RDI, RSI=C09 root, EDX=16*(original EDX+ECX), independent of 0x40 stage bank half; returns 0633D9F4. Seen in 64 menu-x1 chains.', 'e8dcddd2f9'),
        (0x0006B7D0, 'DrawIndirectWithArgsObject', 'Shared non-indexed draw: flush callbacks/dirty state; SetBase from [args+18]; 49068 bits 29..31 gate emit; postcall 4905C clear. C09 only one caller route; retain foreign stock replay.', '554889e54157'),
    ]
    path = root / '_decomp/ps5-retail/eboot.elf'
    with path.open('rb') as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as data:
        assert data[:6] == b'\x7fELF\x02\x01'
        phoff, = struct.unpack_from('<Q', data, 32)
        phsize, phnum = struct.unpack_from('<HH', data, 54)
        program = [struct.unpack_from('<IIQQQQQQ', data, phoff + i*phsize) for i in range(phnum)]
        for va, _, _, expected in entries:
            size = len(bytes.fromhex(expected))
            offsets = [offset + va - start for typ, flags, offset, start, _, filesz, _, _ in program
                       if typ == 1 and flags & 1 and start <= va <= start + filesz - size]
            assert len(offsets) == 1, hex(va)
            assert data[offsets[0]:offsets[0] + size].hex() == expected, hex(va)
    queue = {'package': 'r26-s8', 'address_space': 'ELF VA', 'items': [
        {'va': f'0x{va:08X}', 'name': name, 'comment': note, 'expected_hex': expected}
        for va, name, note, expected in entries]}
    (target / 'ida-queue-r26-s8.json').write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8')
    print(f'{len(entries)} IDA windows verified against executable ELF PT_LOAD; no DB writes')


if __name__ == '__main__':
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument('repository', type=Path)
    main(args.parse_args().repository)
