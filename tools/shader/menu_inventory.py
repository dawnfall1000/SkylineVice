"""Expand menu-path FXDB evidence to r30-format pass/stage links (no payloads).

Preserve the r30 representatives first. New exact or observed selections get
priority over conservative owner/declaration candidates in the same inventory.
A retained or logged declaration is not evidence that each variant executes.
"""

import argparse
import csv
import mmap
import re
import struct
from collections import defaultdict
from pathlib import Path

from extract_inventory import ARCHIVE_OFFSETS, INVENTORY_FIELDS
from r30_w4_programs import parse  # imported via extract_inventory's census path

ROOT = Path(__file__).resolve().parents[2]
# Static pass selection or bounded candidate effects from the producer census.
CENSUS = {
    'deferred_tiled': 'r39-f1 062F6D30, 062FCF77, 062FD152; both techniques',
    'fireVolumes': 'r39-f2 02609760; 02F334D3 loader, 02530E96..02531084 warmups',
    'terrain_virtual_texture': 'r39-f2/f3 0643D8CB/0643DB84, 0354A0F0 feedback',
    'terrain_indirection_texture': 'r39-f2 0354D31B/DB7B/DE05/DFAD/E54F; loader 0299813D',
    'terrain_geometry': 'r39-f3 0643D700 -> 02996140; lookup 02996169',
    'water_vehicle_related': 'r39-f3 0650CF76 -> 062E5710 -> lookup 062E586D',
    'ped_skinning_cs': 'r39-f3 05B98F70 -> lookup 05B98FA0',
    'ped_skin_processing': 'r39-f3 05B98F70 -> 029923F0 -> lookup 02992411',
    'scattering_transmittance_system': 'r39-f1 06424640 -> 06424C25, effect [0BE45370] inferred',
    'vfx_proj_decal_hit_detection': 'r39-f3 row 188, 03182954; nonzero item gate, not witnessed',
    'vfx_proj_decal_vbuffer': 'r39-f3 row 189; declared, selected program not witnessed',
    'cascadeshadows': 'r34-b stderr 2378 interleaved; known declaration in stock/NID-independent ELF',
    'cascadeshadows_processing': 'r34-b stderr 2380 interleaved; backed by startup_row180_next3',
    'trailmapRender': 'r34-b stderr 2353; registry publication only',
    'lod_lights': 'r34-b retained LOD-light family; backed by startup_lod_lights_effect',
}
# (lookup call, gap after literal LEA, expected name). The r39-f3 walk proves
# direct may-reach under 0650C910/0643D700/05B98F70, not the branch outcome.
ELF_LOOKUPS = (
    (0x01A1910D, 2, 'OceanWaveSim'),
    (0x02992411, 2, 'ped_skin_processing'),
    (0x029927A9, 2, 'water_tessellation_surface_primitives'),
    (0x0299291B, 2, 'water_interaction_foam'),
    (0x02996169, 12, 'terrain_geometry'),
    (0x0299633D, 2, 'water_micro_geom_distance_texture'),
    (0x02997A85, 2, 'water_shading'),
    (0x0299813D, 2, 'terrain_indirection_texture'),
    (0x02998C8D, 2, 'water_combined_reflections'),
    (0x02998EEF, 2, 'scattering_transmittance_system'),
    (0x0299A71C, 13, 'water_micro_geom_renderer'),
    (0x0299E240, 9, 'water_micro_geom_renderer'),
    (0x0299F889, 2, 'water_compressed_simulation_rendertarget'),
    (0x02F334D3, 2, 'fireVolumes'),
    (0x03949CDD, 2, 'water_hierarchical_transmittance_occluders'),
    (0x03949E3D, 2, 'water_underwater_mask_mesh_helper'),
    (0x0394AE5B, 2, 'water_micro_geom'),
    (0x0394B0FD, 11, 'water_pool'),
    (0x0394B112, 9, 'water_bucket'),
    (0x0394B413, 2, 'water_pool'),
    (0x0394B579, 2, 'water_bucket'),
    (0x041D9DF4, 2, 'water_shading_surface_detail'),
    (0x041DA07B, 9, 'water_micro_geom'),
    (0x05B98FA0, 2, 'ped_skinning_cs'),
    (0x062C78E9, 2, 'water_underwater_mask'),
    (0x062E586D, 2, 'water_vehicle_related'),
    (0x0643D8CB, 9, 'terrain_virtual_texture'),
    (0x0650D516, 2, 'water'),
    (0x0650D60A, 2, 'water_clip_fx'),
    (0x0650DD68, 2, 'waterTex'),
)
# Explicit selectors/variations recovered from bind/producer paths. Strings
# name FXDB techniques (not HAL aliases); integer selectors are FXDB ordinals.
EXACT = (
    ('deferred_tiled', 0, (1, 3, 5, 7), '062FA3B4/062FA3D8/062FA3FC/062FA424 -> 062FCF77'),
    ('deferred_tiled', 0, (8,), '062F91B4 -> 062F91DD'),
    ('deferred_tiled', 1, (2, 3, 4, 6, 7, 8, 10), '062F8BD6/062F8E55/062F9B83/062FA67D/062FA9A4/062FB8A3'),
    ('fireVolumes', 0, (0,), '0260A56B/0260AA8C; selector hash 701B1A14 at 02F33501'),
    ('fireVolumes', 1, (0,), '02530FA8/02530FED warmup; hash 976FD00F at 02F3352C'),
    ('fireVolumes', 2, (0,), '02531032 warmup; hash 3A9950F3 at 02F33555'),
    ('terrain_virtual_texture', 0, (0,), '0643DB84 warmup'),
    ('terrain_virtual_texture', 1, (1,), '0354A5DD +0x18 -> 0354A781 feedback setup'),
    ('terrain_virtual_texture', 1, (2,), '0354A9C4 +0x30 -> 0354AB6F process feedback'),
    ('terrain_virtual_texture', 1, (3,), '0354AC6B +0x48 -> 0354AE19 list build'),
    ('terrain_indirection_texture', 0, (0,), '0354D31B pending-clear; 0354D9F0..DA05 -> 0354DE05 selects base row again'),
    ('terrain_indirection_texture', 0, (1,), '0354E3F0 +0x18 -> 0354E54F'),
    ('terrain_indirection_texture', 0, (2,), '0354D8CB +0x30 -> 0354DB7B'),
    ('terrain_indirection_texture', 0, (3,), '0354DC87 +0x48 -> 0354DFAD; distinct from DE05'),
    ('scattering_transmittance_system', 2, (64,), '02998EEF -> 0BE45370, selector hash 26C64F92 -> 0BE45378; 06424A26..A37 bind, 06424C25 draw'),
    ('im', 38, (0,), 'r34-b regular UI prepass pass 0x26; startup_ui_prepass_shader'),
    ('im', 90, (0,), 'r34-b early im selector/pass 90/91'),
    ('im', 91, (0,), 'r34-b early im selector/pass 91/92'),
    ('scaleform_shaders_base', 'SF_TexTG', (0,), 'startup_menu_providers / startup_ui_restore: SF_TexTG'),
    ('scaleform_shaders_base', 16, (0,), 'startup_ui_material: SF_TexTGCxformEAlphaDither, HAL 0x40006'),
    ('scaleform_shaders_base', 32, (0,), 'startup_ui_material: SF_VertexEAlpha, HAL 0x1005'),
    ('scaleform_shaders_base1', 96, (0,), 'startup_ui_restore: SF_BatchTexTG, HAL 9 remap'),
    ('scaleform_shaders_base2', 32, (0,), 'startup_ui_material: SF_BatchVertexCxformEAlpha, HAL 0x100e'),
    ('scaleform_shaders_base_text', 'SF_Solid', (0,), 'startup_menu_providers: SF_Solid'),
)
# For names with no static selector we deliberately keep all variations. This
# includes feature-gated recipe/owner candidates but excludes the registry's
# global supported-name list, test bodies, and unrelated catalog-only effects.
OWNER_DIR = ROOT / 'crates/skylinevice-arena-host/src'
RUST_LITERAL = re.compile(r'"([A-Za-z0-9_]+)(?:\\0)?"')
TEST_MODULE = re.compile(r'^#\[cfg\(test\)\]\s*\n(?:#\[[^\n]*\]\s*\n)*mod\s', re.M)
LOG_EFFECT = re.compile(r"(?:effect registry: served '([A-Za-z0-9_]+)'|(?:\bmounted|\bretained|\bdeclared|\brenderer|\bbound|\bnative|\barea) ([A-Za-z0-9_]+) effect\b|\bretained row 180 effect ([A-Za-z0-9_]+)\b)")


def read_tsv(path):
    with path.open(encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def write_tsv(path, fields, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('w', encoding='utf-8', newline='') as f:
        out = csv.writer(f, delimiter='\t', lineterminator='\n')
        out.writerow(fields)
        out.writerows(rows)


def literal_evidence(names):
    evidence = defaultdict(set)
    for path in sorted(OWNER_DIR.rglob('*.rs')):
        text = TEST_MODULE.split(path.read_text(encoding='utf-8'), maxsplit=1)[0]
        if 'tests' in path.parts or path.stem.startswith('test_') or path.stem.endswith('_tests'):
            continue
        for number, line in enumerate(text.splitlines(), 1):
            if line.lstrip().startswith('//'):
                continue
            for literal in RUST_LITERAL.findall(line):
                if literal.lower() in names:
                    evidence[literal.lower()].add(f'{path.relative_to(ROOT).as_posix()}:{number}')
    return evidence


def log_evidence(path, names):
    evidence = defaultdict(set)
    if path:
        for number, line in enumerate(path.read_text(encoding='utf-8-sig', errors='replace').splitlines(), 1):
            if '.printf' in line or 'SkylineVice' not in line:
                continue
            for match in LOG_EFFECT.finditer(line):
                name = next(group for group in match.groups() if group)
                if name.lower() in names:
                    evidence[name.lower()].add(f'{path.name}:{number}')
    return evidence


def stock_lookup_evidence(path):
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        if elf[:6] != b'\x7fELF\x02\x01':
            raise ValueError(f'not a little-endian ELF64: {path}')
        phoff, = struct.unpack_from('<Q', elf, 0x20)
        pitch, count = struct.unpack_from('<HH', elf, 0x36)
        segments = []
        for i in range(count):
            typ, _, off, va, _, length = struct.unpack_from('<IIQQQQ', elf, phoff + i * pitch)
            if typ == 1:
                segments.append((va, off, length))

        def at(va, length):
            for base, off, size in segments:
                if base <= va and va + length <= base + size:
                    start = off + va - base
                    return elf[start:start + length]
            raise ValueError(f'ELF VA not file-backed: {va:#x}')

        for pc, gap, name in ELF_LOOKUPS:
            lea = pc - 7 - gap
            lead = at(lea, 7)
            call = at(pc, 5)
            if (lead[:3] != b'\x48\x8d\x3d' or call[0] != 0xe8
                    or pc + 5 + struct.unpack_from('<i', call, 1)[0] != 0x03948FC0):
                raise ValueError(f'lookup instruction changed at ELF {pc:08X}')
            literal = lea + 7 + struct.unpack_from('<i', lead, 3)[0]
            if at(literal, len(name) + 1) != name.encode('ascii') + b'\0':
                raise ValueError(f'expected {name!r} in ELF at {literal:08X}')
            yield name.lower(), f'ELF {pc:08X} -> 03948FC0, literal {literal:08X} ({name})'


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('archive', type=Path)
    ap.add_argument('--baseline', required=True, type=Path)
    ap.add_argument('--log', type=Path, help='r34-b arena stderr (text)')
    ap.add_argument('--out', required=True, type=Path)
    ap.add_argument('--evidence', required=True, type=Path)
    ap.add_argument('--empty-effects', type=Path, help='optional TSV for mounted effects with no pass-stage links')
    ap.add_argument('--elf', required=True, type=Path, help='stock retail ELF for byte-verified lookup literals')
    args = ap.parse_args()

    baseline = [tuple(row[k] for k in INVENTORY_FIELDS) for row in read_tsv(args.baseline)]
    with args.archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        bank_names = {off: [] for off in ARCHIVE_OFFSETS}
        for off, names in bank_names.items():
            parse(data, off, {}, effect_names=names)
        names = {name.lower() for bank in bank_names.values() for name, _ in bank}
        owners = literal_evidence(names)
        observed = log_evidence(args.log, names)
        census = defaultdict(set, {k.lower(): {v} for k, v in CENSUS.items()})
        for name, why in stock_lookup_evidence(args.elf):
            census[name].add(why)
        # The captured init mount publishes all 22 CPU interfaces. Include the
        # other HAL effects as candidates, not as observed menu widget binds.
        for name, _ in bank_names[0xe980000]:
            if name.lower().startswith('scaleform_shaders_'):
                census[name.lower()].add('init-FXDB HAL effect table; r34-b stderr 45/48 (mount, not draw)')
        wanted = set(owners) | set(observed) | set(census) | {r[0].lower() for r in baseline}
        if missing := wanted - names:
            raise ValueError(f'not in either FXDB member: {sorted(missing)}')
        candidates = [tuple(map(str, r)) for off in bank_names for r in parse(data, off, dict.fromkeys(wanted))]

    # Use technique name for SF_Solid rather than assuming a HAL selector is a
    # catalog technique ordinal. Unlike draw recipes, HAL aliases are remapped.
    exact = defaultdict(set)
    for name, selector, variations, why in EXACT:
        matches = [r for r in candidates if r[0].lower() == name.lower()
                   and (r[2] == selector if isinstance(selector, str) else int(r[3]) == selector)
                   and int(r[4]) in variations]
        if {int(r[4]) for r in matches} != set(variations):
            raise ValueError(f'missing exact link: {name}/{selector}/{variations} ({why})')
        for r in matches:
            exact[r[:6]].add(why)

    absent_baseline = set(baseline) - set(candidates)
    if absent_baseline:
        raise ValueError(f'{len(absent_baseline)} original pass links differ from archive')
    # The extractor picks the first pass carrying a stage as its representative.
    links = list(dict.fromkeys([*baseline, *(r for r in candidates if r[:6] in exact), *candidates]))
    write_tsv(args.out, INVENTORY_FIELDS, links)
    by_pass = defaultdict(list)
    for r in links:
        by_pass[r[:6]].append(f'{r[6]}:{r[7]}')
    baseline_passes = {r[:6] for r in baseline}
    evidence_rows = []
    for p, stages in by_pass.items():
        effect = p[0].lower()
        basis = ('exact-selection' if p in exact else 'r30-pass' if p in baseline_passes else
                 'observed-declaration-candidate' if effect in observed else
                 'census-candidate' if effect in census else 'owner-reference-candidate')
        evidence_rows.append((*p, ','.join(stages), basis, ' | '.join(sorted(exact.get(p, ()))),
                              ' | '.join(sorted(observed.get(effect, ()))), ' | '.join(sorted(census.get(effect, ()))),
                              ' | '.join(sorted(owners.get(effect, ())))))
    write_tsv(args.evidence, (*INVENTORY_FIELDS[:6], 'stages', 'basis', 'selection', 'r34_log', 'census', 'owner'), evidence_rows)
    empty = wanted - {r[0].lower() for r in links}
    if args.empty_effects:
        write_tsv(args.empty_effects, ('archive_offset', 'effect', 'effect_ordinal', 'r34_log', 'census', 'owner'), (
            (hex(off), name, ordinal, ' | '.join(sorted(observed.get(name.lower(), ()))),
             ' | '.join(sorted(census.get(name.lower(), ()))), ' | '.join(sorted(owners.get(name.lower(), ()))))
            for off, entries in bank_names.items() for name, ordinal in entries if name.lower() in empty
        ))
    print(f'{len(links)} links, {len(by_pass)} passes, {len({r[0] for r in links})} effects with stages; '
          f'{len(set(exact) & by_pass.keys())} exact pass selections; {len(observed)} r34-b declarations; '
          f'no links: {", ".join(sorted(empty)) or "none"}')


if __name__ == '__main__':
    main()
