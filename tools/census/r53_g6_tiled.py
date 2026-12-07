#!/usr/bin/env python3
"""CPU-only retail ELF/PE audit for the deferred tiled job (round 53 g6)."""

import argparse
import csv
import mmap
import struct
from pathlib import Path

import pefile

from r52_f1_audit import (
    GUARDS, ROOTS, SHIFT, Elf, disassembler, first_thunk_import, immediate,
    named_iat, pe_bytes, walk,
)

# ELF instruction, exact original encoding, settled role. Consumers are not
# claimed as lowered just because the staged stock instruction was replaced.
ANCHORS = {
    0x036A512C: ('e8ff1bc502', 'scheduled frame job calls tiled'),
    0x062F6DAF: ('488d15aa406b05', 'conditional 0x87 post-drain shell access before 062F6DDF'),
    0x062F6DDF: ('488b0dea202f05', 'first structured range read; R13=TLS[-0x28]'),
    0x062F6E3C: ('e84f8af4f9', '0x83, phase zero; continuation 062F6E41'),
    0x062F838F: ('488b053a0b2f05', 'second structured range read; R14=ctx'),
    0x062F856A: ('e82173f4f9', '0x83, phase zero; continuation 062F856F'),
    0x062F8972: ('488b0d8f216b05', '0B9AAB08 -> job+20'),
    0x062F8980: ('488b0579216b05', '0B9AAB00 -> job+110'),
    0x062F8987: ('488b358a216b05', '0B9AAB18 -> job+F8'),
    0x062F898E: ('4c8b25f3216b05', '0B9AAB88 -> R12 and job+10'),
    0x062F89AD: ('488b0cca488b1558216b05', 'selected bounds alias -> job+108; 0B9AAB10 -> job+100'),
    0x062F8A5E: ('488b8308010000', 'first selected bounds range read'),
    0x062F8AEE: ('488b83f0000000', 'separate 0B9AAB78 alias range'),
    0x062F8B36: ('498b542408', 'mode-two alias 1 range'),
    0x062F8D46: ('488b0ddb1d6b05', 'conditional class-A mode-two member 4 bind'),
    0x062F8D8C: ('0fb705316d0f05', 'separate class-B binding for 0B9AAB88'),
    0x062F8DE5: ('e8967d62fa', 'laser and fallback common dispatch'),
    0x062F9083: ('e8f87a62fa', 'tile mask reset dispatch; native post-budget continuation 062F90D5'),
    0x062F9151: ('e8ea2beffa', 'portal color attach before PSO'),
    0x062F917D: ('e84e28effa', 'portal depth attach before PSO'),
    0x062F91DD: ('e8ae4eeefa', 'portal technique variation 8, before draw gate'),
    0x062F9B54: ('837b28004c8b6b080f842b020000', 'zero count branches to 062F9D8D before dispatch hook'),
    0x062F9D8D: ('488b8308010000488b5008', 'shared bounds tail dereferences job+108; native range arm rejoins 062F9DD1'),
    0x062F9DCC: ('e8bf5af4f9', 'bounds tail whole-range 0x85; rejoin 062F9DD1'),
    0x062FA8F6: ('488b52284c8b7928', 'VTableOffsets dereferences selected inline views before bind'),
    0x062FAB7E: ('488b53288b05bc8b61048b0dba8b6104', 'VTableOffsets count and two constants'),
    0x062FB1D5: ('be3c000000ba10000000', 'portal reserves 60 records with stride 16'),
    0x062FB1F6: ('e81511e0f9', 'portal stream reserve'),
    0x062FB4A5: ('8b9340620000be3c000000', 'portal instance count and 60 vertices'),
    0x062FB4BA: ('e87133d7f9', 'portal draw emitter, non-indexed'),
    0x062FCD82: ('0f84b9040000', 'proxy zero-instance return'),
    0x062FCDDD: ('e82e3ed9f9', 'proxy upload, exactly stride 0x88'),
    0x062FD152: ('e8393000fa', 'proxy draw emitter, indexed'),
    0x062FD228: ('48c780d825010000000000', 'proxy state restore clears ctx+125D8'),
}
EXTRA_GUARDS = {
    0x062F838F: 'skylinevice_guard_deferred_lighting_buffer',
    # r59: matched publication and eight live native AB00/08/10 ranges.
    0x062F8972: 'skylinevice_publish_tiled_mask_aliases',
    **dict.fromkeys((0x062F89D4, 0x062F8A15, 0x062F8AA6, 0x062F94C6,
                     0x062F9514, 0x062F955F, 0x062FA435, 0x062FA4B5),
                    'skylinevice_tiled_mask_range'),
    # Armed screen bounds owner (attach_ps5_deferred_tiled_bounds.SITES).
    0x062F89AD: 'skylinevice_publish_tiled_bounds_alias',
    0x062F8A5E: 'skylinevice_tiled_bounds_range',
    0x062F9B83: 'skylinevice_dispatch_tiled_screen_bounds',
    0x062F9D8D: 'skylinevice_tiled_bounds_range',
    # r58: tile mask reset owner and the portal cut moved to the draw decision.
    0x062F8E55: 'skylinevice_dispatch_tiled_tile_masks',
    0x062F91B4: 'skylinevice_skip_tiled_portal_pso',
    0x062FAD5A: 'skylinevice_guard_deferred_tiled_consumer',
    0x062F8D46: 'skylinevice_check_row180_mode2_buffer_read',
    0x062FA8D5: 'skylinevice_check_row180_mode2_buffer_read',
    0x062FA8DC: 'skylinevice_check_row180_mode2_buffer_read',
    0x062FA8E3: 'skylinevice_check_row180_mode2_buffer_read',
}


def verify_portal(md, elf, src):
    insns, edges = walk(md, elf, 0x0006E830, 0x0006EBD0)
    assert 0x0006E84B in insns and 0x0006E852 in insns  # input count saves
    assert (0x0006E9BB, 'direct-call', '08F69130') in edges
    # The unarmed host backend must have a non-indexed path for this operation,
    # rather than route the portal pass through the proxy Uint16 emitter.
    body = src.split('unsafe fn draw_portal(', 1)
    assert len(body) == 2, 'missing non-indexed portal encoder'
    portal = body[1].split('\n    }', 1)[0]
    assert 'cmd_draw(rec.command, PORTAL_VERTEX_COUNT, instances, 0, 0)' in portal
    assert 'cmd_draw_indexed' not in portal and 'cmd_bind_index_buffer' not in portal


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for arg in ('elf', 'stock', 'stage', 'output'):
        cli.add_argument(arg, type=Path)
    a = cli.parse_args()
    a.output.mkdir(parents=True, exist_ok=True)
    md = disassembler()
    stock, stage = (pefile.PE(str(x), fast_load=True) for x in (a.stock, a.stage))
    assert stock.FILE_HEADER.Machine == stage.FILE_HEADER.Machine == 0x8664
    iat = named_iat(stage)
    src = Path(__file__).resolve().parents[2] / 'crates/skylinevice-arena-host/src/post/startup_deferred_tiled_vk.rs'
    with a.elf.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data, \
            (a.output / 'g6-stage-sites.tsv').open('w', encoding='utf-8', newline='') as out:
        elf = Elf(data)
        sites = {}
        for start, end in ROOTS:
            instructions, edges = walk(md, elf, start, end)
            sites.update(instructions)
            print(f'{start:08X}: {len(instructions)} reachable instructions, {len(edges)} edges')
        for va, (text, _) in ANCHORS.items():
            b = bytes.fromhex(text)
            assert elf.read(va, len(b)) == b, f'ELF anchor {va:08X}: {elf.read(va, len(b)).hex()}'
            assert pe_bytes(stock, va, len(b)) == b, f'stock PE anchor {va:08X}'
            sites.setdefault(va, next(md.disasm(elf.read(va, 15), va, count=1)))
        assert immediate(sites[0x036A512C]) == ROOTS[0][0]
        writer = csv.writer(out, delimiter='\t', lineterminator='\n')
        writer.writerow(['site_elf', 'elf', 'stock_pe', 'stage_pe', 'stage_rel32_target_rva', 'stage_first_import', 'note'])
        verified = set()
        for va, ins in sorted(sites.items()):
            g = {**GUARDS, **EXTRA_GUARDS}.get(va)
            original = pe_bytes(stock, va, ins.size)
            installed = pe_bytes(stage, va, ins.size)
            jump = pe_bytes(stage, va, max(ins.size, 5))
            if va not in ANCHORS and not g and original == installed == ins.bytes:
                continue
            target = None
            bridge = ''
            if original != installed and jump[:1] == b'\xe9':
                target = va + SHIFT + 5 + struct.unpack_from('<i', jump, 1)[0]
                section = stage.get_section_by_rva(target)
                if section is not None and section.Name.rstrip(b'\0') == b'.svtext':
                    bridge = first_thunk_import(md, stage, target, iat)
            if g is not None:
                assert bridge == g, f'{va:08X}: got {bridge!r}, expected {g!r}'
                verified.add(va)
            writer.writerow([f'{va:08X}', ins.bytes.hex(), original.hex(), installed.hex(),
                             f'{target:08X}' if target is not None else '', bridge, ANCHORS.get(va, ('', ''))[1]])
        assert verified == ({**GUARDS, **EXTRA_GUARDS}.keys() & sites.keys())
        assert pe_bytes(stage, 0x062FB4BA, sites[0x062FB4BA].size) == sites[0x062FB4BA].bytes
        print(f'{len(ANCHORS)} original windows; {len(verified)} staged IAT guards; bounds cuts armed, portal draw still stock')
        verify_portal(md, elf, src.read_text(encoding='utf-8'))
    print('portal emits exactly 60 non-indexed vertices per instance in the unarmed host backend')


if __name__ == '__main__':
    main()
