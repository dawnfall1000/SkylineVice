"""Offline r27-t4 ledger and original-byte proposals for the Weathering frame slice."""

import argparse
import collections
import csv
import json
import mmap
import struct
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
import pefile

FIELDS = ('pkg root site_elf function kind owner condition stock_evidence '
          'observed_or_static fix_status note').split()
FRAME = '0369E590 -> 0633B210 -> 0633B760'
RESET = '0315CB80 -> 00920B80 (Weathering reset)'
C11 = '065086E0 -> 0633B760 (mirror)'
ACCUM = '0369E590 -> 0633AA60 (Weathering accumulate)'


def main(root):
    target = root / 'target'
    report = target / 'rendermap/menu-x1/report/boundary-hits.tsv'
    trace = report.read_text(encoding='utf-8-sig').splitlines()
    draws = [i for i, line in enumerate(trace, 1) if 'DrawIndirect <- 0006B7D0@0006B954 <- 0633D990@0633D9F3 <- 0633B760@' in line]
    assert len(draws) == 64
    assert not any('0633B760@0633C599' in line for line in trace)
    stock = target / 'ps5-boot-native-menu-r26-witness/retail.exe'
    pe = pefile.PE(str(stock), fast_load=True)
    ef = root / '_decomp/ps5-retail/eboot.elf'
    with ef.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        po, = struct.unpack_from('<Q', elf, 32)
        ps, pn = struct.unpack_from('<HH', elf, 54)
        ph = [struct.unpack_from('<IIQQQQQQ', elf, po + j * ps) for j in range(pn)]

        def get(va, size):
            off = next(o + va - v for t, p, o, v, _, sz, *_ in ph if t == 1 and p & 1 and v <= va <= v + sz - size)
            return elf[off:off+size]

        def inst(va):
            return next(md.disasm(get(va, 15), va, 1))

        md = Cs(CS_ARCH_X86, CS_MODE_64)
        rows = []
        def add(site, fn, kind, owner, condition, evidence, note, *, root=FRAME, obs=False, closed=False):
            if isinstance(site, str):
                site = int(site, 16)
            receipt = inst(site).bytes
            staged = pe.get_data(site + 0x10000, len(receipt))
            ev = f'{evidence}; stock bytes {receipt.hex()}, r26 stage {staged.hex()}'
            rows.append(dict(zip(FIELDS, ('t4', root, f'{site:08X}', fn, kind, owner, condition, ev,
                                          'observed' if obs else 'static', 'closed' if closed else 'open', note), strict=True)))

        add('0633B210', 'Weathering world wrapper', 'uncovered', 'stock wrapper', 'bare/profiling arm after 0633AA60', 'menu-x1:557-558,560-623', 'Need TLS recorder identity and six world G-buffer, separate stencil/depth views, 0D6FFDE8/0BE85BE8-derived aliases; preserve pre/post access scope, original caller continuations 0369F590/0369F5C0.', obs=True)
        add('0633B2D1', 'Optional GPU release marker', 'uncovered', 'sceAgcCbReleaseMem stock only', 'ctx[1218D+selected] nonzero', 'ELF 0633B273; not attributed in menu-x1', 'Capture selected index and byte, requested marker value/address and last consumer before replacing this branch. No unconditional early success.')
        add('0633B2E8', 'World target alias ingress', 'guarded', 'attach_ps5_deferred_frame_targets.py', 'native alias reader or stock replay', 'installed target alias window', 'Need 0BF03190 current handle and neighboring G-buffer formats, extents and actual access modes; marker/dirty bits do not prove a native barrier.')
        add('0633BB8E', 'Deferred lighting sampled alias', 'guarded', 'attach_ps5_deferred_lighting_runtime.py', 'world sampled target', 'installed reader window', 'Need +7FE8 alias owner, effective subresource/format, and layout before classifier.')
        for start, end, chain in [(0x633B2DA, 0x633B735, FRAME), (0x633B760, 0x633CC00, FRAME), (0x65086E0, 0x6508B10, C11), (0x633AA60, 0x633B1B0, ACCUM), (0x315DA80, 0x315DF30, RESET)]:
            for i in md.disasm(get(start, end-start), start):
                if i.mnemonic == 'call' and i.op_str in ('0x23f890', '0x92e0d0'):
                    bind = i.op_str == '0x92e0d0'
                    add(i.address, 'Legacy sampled resource bind' if bind else 'Legacy resource access record', 'uncovered', i.op_str,
                        'nonzero semantic and changed binding' if bind else 'view/backing present and legacy ID < limit',
                        'decoded stock call before/after selected pass', 'Capture effective native alias generation, semantic, access mode, range and referenced pass stage; consume at shared pass owner without legacy descriptors.', root=chain)
        add('0633BFE2', 'Select Weathering classifier (FXDB 908/Weathering #3)', 'guarded', 'attach_ps5_row180_weathering3.py:reader', 'native effect; +C60 stage 5-3146', 'menu-x1:557', 'Need actual scene depth/flags/material sources, output atomics texture format, constants and LDS lowering; preserve 16x16x1 and the two group barriers.', obs=True)
        add('0633C15A', 'Dispatch tile classifier', 'uncovered', 'startup_menu_emitters.rs:dispatch (scoped pass only)', '00920B80; no prepared scope', 'menu-x1:557', 'Capture ESI/EDX/ECX, ctx +12198 stage, user constants and semantic/root tuple in same recorder as subsequent work.', obs=True)
        add('0633C38D', 'Mirror vs tiled branch', 'stock-safe', 'stock CPU branch', '[RBP+0x28] == 0 selects tiled', '0633B5A8 pushes 0, 06508995 pushes 1, 0633C66E jumps 0633D7E2', 'Mutually exclusive; do not lower as classify->direct->generate->indirect in one call.', closed=True)
        add('0633C3E5', 'Select Weathering graphics #2', 'guarded', 'attach_ps5_row180_weathering3.py:reader', 'mirror only: fourth stack arg nonzero', 'ELF 06508995 and 0633C38D / inventory 0-303, 1-6977', 'Need C11 scope/pass, dynamic attachments and storage aliases for PS_ModifyGBufferMirror, including formats and all mixed storage/attachment writes.', root=C11)
        add('0633C595', 'Mirror DRAW-AUTO, 3 vertices', 'owner-refusal', 'startup_menu_providers.rs:menu_provider; separate fixtures have startup_reader_pipelines.rs:CLAIMS', 'known pass lacks a registered lowering', 'direct static branch only; not observed in the world sample', 'Preserve 011DE090 selection; lower VS_Common and PS_ModifyGBufferMirror as one native pair and capture binding/attachment state, viewport and blend/depth inputs.', root=C11)
        add('06508995', 'C11 weathering mirror decision', 'uncovered', 'startup_row180_post_weather.rs:acquire_weathering_accesses (not called)', 'calls the common body directly, with stack arg 1', 'ELF static; r26 s8 armed/silent', 'Capture RBX TLS after 0650871D and four root/alias IDs at 0BF1FB00..18. Do not apply a world-only detour to C11.', root=C11)
        add('0633C8E8', 'Select indirect args generator #4', 'guarded', 'attach_ps5_row180_weathering3.py:reader', 'tiled branch; +C60 stage 5-3147', 'menu-x1:558', 'Runtime-derived SPIR-V exists but no Vulkan binding path; need exact tile flags, 0B3F53C0/0B3F53D8 generation, grid and reset receipt.', obs=True)
        add('0633CA6A', 'Dispatch indirect args generator', 'uncovered', 'startup_weathering_args.rs:lower / 00920B80 scope missing', 'ceil(live tile dimensions/8), z=1', 'menu-x1:558; native r26 witness silent at downstream 0633D99A', 'Capture 0B3F53E4/E8 and pixel constants, flags view and output ranges; allocate matching 64 * tileCount dwords and order reset->generator, then indirect and vertex consumers.', obs=True)
        add('0633CB02', 'C09 tile-list backing and graphics binding', 'guarded', 'attach_ps5_row180_c07c08.py:C09_BIND', 'native C09 tile-list slot active; semantic at 0B3F53E2', 'ELF 0633CB02/CB6E/CBA6', 'Join 0B3F53D8 writer alias to graphics 0B3F53D0 parent, buffer stride, and the per-variant VS offset.', obs=True)
        add('0633D99A', 'Load Weathering effect for tiled recipe', 'guarded', 'attach_ps5_row180_weathering3.py:reader', 'native effect pointer', 'menu-x1:560-623; r26 actual hit count zero', 'Need selected bank index and typed pass state; keep reader trap until world arm emits all 64 draws.', obs=True)
        add('0633D9D9', 'Bind native tiled draw recipe', 'native', 'startup_config_bind.rs:skylinevice_render_config_bind', 'intern_alt configuration, i + ((sil & 1)*64)', 'menu-x1:560-623 indirect chains; static dominating call', 'Reuse the current shared owner; no legacy stage-pair read for native record. Pipeline selection remains separate.', obs=True, closed=True)
        add('0633D9DE', 'Resolve C09 indirect command range', 'guarded', 'startup_row180_ph_g3.rs:bank_reader', 'mode=1 rejects a published native C09 root', 'menu-x1:560-623 indirect chains', 'Use retained exact written alias at C09+8, after reset and generation on ordered recorder. Leave guard in place.', obs=True)
        add('0633D9EF', '0006B7D0 non-indexed indirect', 'uncovered', 'startup_reader_draws.rs:record_indirect_draw (not wired)', 'stock bind/flush and ctx+49068 high bits', 'menu-x1:560-623', 'Capture ctx+49068/+49060/+4905C and pending callbacks; record 16-byte command per index, retain its generation, then preserve 0633D9F4 bookkeeping and original failure.', obs=True)
        for line_num in draws:
            ret = int(trace[line_num-1].split('0633B760@')[1][:8], 16)
            site = ret-4 # CFI return word minus one; rel32 call is 5 bytes
            assert inst(site).op_str == '0x633d990', hex(site)
            add(site, 'Tiled Weathering bin draw request', 'uncovered', '0633D990 -> 0006B7D0', 'tiled path, selected bank half independent of args index', f'menu-x1 boundary-hits.tsv:{line_num}', 'One shared native draw primitive, not one detour per bin.', obs=True)
        add('0633DA3E', 'Restore CPU overrides after tiled draw', 'stock-safe', 'stock scalar context tail', 'saved ctx+125D8 state', 'ELF after 0633D9F4', 'Keep CPU mutations; do not claim conditional ring-space slow path stock-safe.', closed=True)
        add('0633DB94', 'Indirect command-ring slow path', 'uncovered', 'stock 01315870 ring path', 'ring occupancy / context flags', 'ELF 0633DA15/DA38 to DB94', 'Witness ctx+12118/+12138/+1213C/+12140 and owning queue; native path must not enter retail command-ring retirement.')
        add('0633D7F1', 'Pass tail CPU-state restore', 'stock-safe', 'stock TLS scalar state', 'both branch paths rejoin', 'ELF 0633C66E / last tiled call', 'Preserve marker callbacks when armed and original return.', closed=True)
        add('0633AF55', 'Select accumulate #0', 'guarded', 'attach_ps5_row180_weathering3.py:reader', '+C60 stage 5-3145', 'menu-x1:556', 'Capture declared formats, accumulate sampled/storage roots 0B3F4EF8/F08/F18 and bound 8x8 grid, constants and last-writer ordering.', root=ACCUM, obs=True)
        add('0633B0F3', 'Dispatch accumulate', 'uncovered', 'startup_menu_emitters.rs:dispatch (scope missing)', '00920B80, groups from selected view mip', 'menu-x1:556', 'Capture RDI/ESI/EDX/ECX, bound level, dimensions, constants and active command scope.', root=ACCUM, obs=True)
        add('0315DCFC', 'Select reset #5', 'guarded', 'attach_ps5_row180_weathering3.py:reader', 'stage 5-3148', 'menu-x1:515', 'Capture reset user scalar s4, all four declared roots and frame/queue handoff before 0633CA6A; no fake reset from zero allocation.', root=RESET, obs=True)
        add('0315DED9', 'Dispatch reset, 64 z groups', 'uncovered', 'startup_menu_emitters.rs:dispatch (scope missing)', '8x8x1 local; x/y=ceil(tile sizes/8)', 'menu-x1:515; shader 5-3148 +0x44,+0xd0,+0x110', 'Reset stores {vertexCount,0,0,0} per arg slot, clears flags/list separately. Need packet logical vertex count, flags extents and exact cross-queue dependency to tiled pass.', root=RESET, obs=True)
        add('0315DFA1', 'Weathering reset completion-label reader', 'guarded', 'attach_ps5_row180_completion.py:_READERS', 'active native completion bit 1', 'ELF reset worker tail (after 0315DED9)', 'Capture the producer label, operation and waited value, then link its generation to the first read at 0633B210/0633C15A; CPU publication is not GPU completion.', root=RESET)
        add('0369F58B', 'Profiled Weathering world call', 'uncovered', 'stock 0633B210', '0A3E9CC0 instrumentation branch', 'ELF 0369F558..0369F5C0', 'Preserve the 0369F590 profiling cleanup separately from the common rejoin.')
        add('0369F5BB', 'Bare Weathering world call', 'uncovered', 'stock 0633B210', '0A3E9CC0 null', 'menu-x1:557-558', 'Both world callsites share one pass owner and keep callers’ return PCs.', obs=True)
        add('002EC68E', 'Legacy shader-resource table build', 'guarded', 'startup_state_flush.rs:native pass probe', 'native selected pass outside a native recorder', 'ELF shared state-builder entry; startup config binds native pass before indirect emit', 'A successful CPU bind is not pipeline admission. On the native arm consume the linked pass and native descriptors before the legacy table build.')
        add('0369F29F', 'Foreign earlier indirect draw', 'uncovered', 'stock 0006B7D0', 'not C09; do not claim from Weathering', 'ELF 0369F17B -> 0369F29F', 'Need exact [0D42B1F8] config ownership and args identity before shared draw admission.')

        names = [
            ('0633B210', 'RecordWeatheringWorldAccessScope', 'World access wrapper; always passes stack mode 0 to 0633B760. Preserve profiling and hazard scopes.'),
            ('0633C38D', 'BranchWeatheringMirrorOrTiled', 'Fourth stack argument: zero branches to tiled dispatch + indirect drawings; nonzero mirror direct draw jumps over tiled path at 0633C66E.'),
            ('0633C595', 'DrawWeatheringMirrorTriangle', 'Only mirror arm; 3-vertex auto draw after FXDB 908 Weathering pass 2. Not in the observed stock world chain.'),
            ('0315DED9', 'DispatchWeatheringTileAndArgsReset', 'FXDB 908 Weathering pass 5 (5-3148). Dispatch Z=64; writes complete args [scalar,0,0,0] plus flags/list resets. Receipt of ordering to world consumers still needed.'),
            ('0633CA6A', 'DispatchWeatheringBinAndArgsGeneration', 'FXDB 908 Weathering pass 4 (5-3147): one per-grid-tile atomic reservation in args +4 and packed XY write into bin-major tile list.'),
        ]
        queue = {'package': 'r27-t4', 'address_space': 'ELF VA', 'items': [
            {'va': f'0x{site}', 'name': name, 'comment': note, 'expected_hex': inst(int(site, 16)).bytes.hex()}
            for site, name, note in names]}
    pe.close()
    ledger = target / 'census/r27-gates-t4.tsv'
    with ledger.open('w', newline='', encoding='utf-8') as f:
        w = csv.DictWriter(f, FIELDS, delimiter='\t', lineterminator='\n')
        w.writeheader()
        w.writerows(rows)
    (target / 'ida-queue-r27-t4.json').write_text(json.dumps(queue, indent=2)+'\n', encoding='utf-8')
    with ledger.open(encoding='utf-8') as f:
        actual = list(csv.DictReader(f, delimiter='\t'))
    assert rows == actual and len({(r['root'], r['site_elf']) for r in actual}) == len(actual)
    print(len(actual), collections.Counter((r['kind'], r['fix_status']) for r in actual))


if __name__ == '__main__':
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument('repository', type=Path)
    main(arg.parse_args().repository)
