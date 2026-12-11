"""Collect PS27 static provenance and conditional definedness; never run a GPU.

Run from this coherent worktree:
  py -3.12 -B crates/sv-shader/evidence/ps27-derivative/collect.py
Public reference downloads belong in ignored target/ps27-proof, not in git.
This is an evidence enumerator, NOT a shader validator or a regression test.
"""
from pathlib import Path
import csv
import hashlib
import itertools
import json
import struct
import sys

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
ARCHIVE = Path('F:/GTAVIPS5/shaders.rpf')
REFERENCE = ROOT / 'target/ps27-proof'
SDK = Path('D:/SkylineVice/_SDK/Xbox-DEV-2026-10-Microsoft-GDKX-10.0.26100.9661/Extracted')
SDK_DOC = SDK / '2026.10-GDKX-MarkdownDocsOnly/tools/tools-console/shadercompiler'
PAL = 'c5e800072a32f68b6ccc4422936d96167c6e0728'
VK = '5adf3d5f0c06dabf6c532aa263d2dcade334341a'
PINS = {
    'rdna2.pdf': '22aec03f2706dba2e148ffde1f3a25d5cdd42c71a96f95240aeb48d995d44795',
    'gfx10_sq_ko_reg.h': 'a7c82aa24c458c45c47a249bd176bf4f18205da3f48d4ffae3b9e349c08e9129',
    'dxc-xbox-intrinsics.md': '58187b58e3e7c635e66bff8376d185166c409d6ff7134e29c175255699596a80',
    'dxc-xbox-extensions.md': 'e230e1b832657209b0235f703f9194004eb97af7dd0e0f6e484a07eabd0ff004',
    'd3d12_xs.h': '48571f6a8e71386331c51c9afb19fc25bd272c0fd902edf47b9ecc01297f725a',
    'shaders.adoc': 'fa3d193ac196640eb4772fd2274a385c9de55b3cd64772730a7fe23ed80b9b84',
    'textures.adoc': 'c2e835cae37aeccf75bb688ba73351a6ef453c6fcb974065eea0187c8a8c5aec',
}
STAGE_PINS = {
    1: ('99db6f837a0d06090917e056fc63981c9d6ec538eb2fbeaeb9cd741bfa167d36',
        'ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c'),
    0: ('b202bad3d7fcb9c7f6be96f5193427e385acba4d62c90186fb474aa1cd1aca10',
        '73847f6567f3b346d1625b72138c553c45779b7fed6f70f74a0eb761eb75ff33'),
}
sys.path[:0] = [str(ROOT / 'tools/shader'), str(ROOT / 'tools/census'), str(ROOT / 'tools')]
from extract_inventory import stage_tables
from r30_w4_programs import parse
from dump_path import map_readonly


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def source(path, spans, url=None):
    return dict(path=str(path), sha256=digest(path), spans=spans, url=url)


with map_readonly(ARCHIVE) as data:
    tables = stage_tables(data, 0x40000)
    selected = []
    for family, ordinal, expected_key in ((1, 27, 0x734c34ed9656097d), (0, 3, 0xf15d9b9502a7bc2a)):
        name, key, start, end = tables[family][ordinal]
        if key != expected_key:
            raise ValueError('wrong source stage identity')
        blob = data[start:end]
        if blob[:8] != b'sgaProg\0':
            raise ValueError('wrong stage container')
        hl, cl = struct.unpack_from('<II', blob, 8)
        header, code = blob[16:16+hl], blob[16+hl:]
        if len(code) != cl:
            raise ValueError('wrong stage span')
        if (hashlib.sha256(header).hexdigest(), hashlib.sha256(code).hexdigest()) != STAGE_PINS[family]:
            raise ValueError('changed source header/code; this evidence no longer applies')
        at = 0x18 + struct.unpack_from('<Q', header, 0x18)[0]
        context = [struct.unpack_from('<II', header, at + 8*i) for i in range(header[0x5b])]
        selected.append(dict(family=family, ordinal=ordinal, name=name, key=f'{key:016x}',
            archive_start=hex(start), archive_end=hex(end), blob_length=len(blob),
            header_length=hl, code_length=cl,
            blob_sha256=hashlib.sha256(blob).hexdigest(),
            header_sha256=hashlib.sha256(header).hexdigest(),
            code_sha256=hashlib.sha256(code).hexdigest(),
            context_registers=[dict(register=hex(k), value=hex(v)) for k,v in context]))
    links = parse(data, 0x40000, {'blurfilters': {'DirectionalWithMask'}})
    pass_links = [dict(effect=r[0], selector=r[3], variation=r[4], pass_ordinal=r[5],
                       family=r[6], ordinal=r[7], program=r[8], key=r[9]) for r in links]

references = [
    source(REFERENCE/'rdna2.pdf', ['printed pp13-14 (EXEC)', 'pp22-25 (launch state)',
        'pp69-78 (MIMG, sampler)', 'pp111-112 (WQM)', 'pp219-221 (opcode list omits0xa0)'],
        'https://gpuopen.com/download/rdna2-shader-instruction-set-architecture.pdf'),
    source(REFERENCE/'gfx10_sq_ko_reg.h', ['497-563'],
        f'https://github.com/GPUOpen-Drivers/pal/blob/{PAL}/src/core/hw/gfxip/gfx9/chip/gfx10_sq_ko_reg.h#L497-L563'),
    source(SDK_DOC/'dxc-xbox-intrinsics.md', ['1048-1056', '1662-1688']),
    source(SDK_DOC/'dxc-xbox-extensions.md', ['153-158']),
    source(SDK/'2026.10-GDKX-ExtractedforBuildSystems/Microsoft GDK/261000/xbox/include/gen9/d3d12_xs.h', ['16184-16293 (sampler API; not a PS5 opcode definition)']),
    source(REFERENCE/'shaders.adoc', ['3839-3913'],
        f'https://github.com/KhronosGroup/Vulkan-Docs/blob/{VK}/chapters/shaders.adoc#L3839-L3913'),
    source(REFERENCE/'textures.adoc', ['1347-1402'],
        f'https://github.com/KhronosGroup/Vulkan-Docs/blob/{VK}/chapters/textures.adoc#L1347-L1402'),
]
for ref in references:
    if ref['sha256'] != PINS[Path(ref['path']).name]:
        raise ValueError('changed primary reference: ' + ref['path'])
parent_isa = Path('D:/SkylineVice/.worktrees/t_005990f5/target/post-diagnosis/isa/BlurFilters-1-27.txt')
disassembly = source(parent_isa, ['1-108: inherited parent disassembly; not re-decoded by collector'])
if disassembly['sha256'] != 'e85b43cf78b0248d31f3c27ab58efcdbdac2907b1b77f80e477cc7a7f3a87c2a':
    raise ValueError('changed inherited disassembly')
disassembly['producer_source'] = source(ROOT/'crates/sv-shader/src/bin/disasm.rs', ['whole file: formatter, including misleading dpp249 label'])
disassembly['pc_ledger_independently_decoded_by_collector'] = False
disassembly['opcode_0xa0_layout'] = 'base-op decoder interpretation; primary PS5 operand-count/layout proof missing'
research_material = [source(REFERENCE/name, spans) for name, spans in (
    ('rdna2.txt', ['pypdf7.3.1 extraction; V_MIN_F32 lines5160-5178; SDWA11139-11181']),
    ('gfx9Device.cpp', ['5069 onward: inspected sampler builder, not PS5 opcode evidence']),
    ('pal-tree.json', ['download discovery only; dev-tree identity not used to pin source']),
    ('VK_KHR_shader_quad_control.adoc', ['whole extension history; source semantics not established']),
)]
code_sources = [source(ROOT/p, spans) for p,spans in [
    ('crates/sv-shader/src/mem/model.rs', ['659-661: explicitly UNVERIFIED for gfx1013']),
    ('crates/sv-shader/src/mem/compute_lod.rs', ['1-30: internal coarse-pair claim, not primary evidence']),
    ('crates/sv-shader/src/exec/plan.rs', ['1519-1580: quad loop proof']),
    ('crates/sv-shader/src/ctx.rs', ['475-527: parked lane scheduling']),
    ('crates/sv-shader/src/mem/spirv.rs', ['1270-1364: quad samples']),
    ('crates/sv-effects/src/startup_effect_readiness.rs', ['479-481: context table parser']),
    ('crates/sv-shader/src/io.rs', ['153-164', '489-497: PS input layout']),
    ('crates/skylinevice-arena-host/src/post/native_post/diagnosis/extract_stages.py', ['1-20']),
]]
archive_digest = digest(ARCHIVE)
if archive_digest != 'c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788':
    raise ValueError('changed source archive')
manifest = dict(status='INCOMPLETE_PRIMARY_PS5_TEXTURE_CONTRACT_REFUSAL_REQUIRED',
    checkpoint='55a2471e85b2b4bf23342563a48fa7cd4be1e754',
    archive=dict(path=str(ARCHIVE), size=ARCHIVE.stat().st_size, sha256=archive_digest, member='0x40000'),
    stages=selected, pass_links=pass_links, references=references, implementation_sources=code_sources,
    disassembly=disassembly, research_material=research_material,
    collector_checks='archive, stage header/code and cited primary-reference pins checked; source files/research extras hashed only',
    conditional_table='symbolic enumeration, not derived from source bytes; candidate PS5 address layout/pairing/lane order unproved',
    native_implementation_changed=False, gpu_executed=False, tests_executed=False,
    source_pairing_proven=False, ps5_adjust_semantics_proven=False,
    prerequisite='t_0570989b')
(OUT/'provenance.json').write_text(json.dumps(manifest, indent=2)+'\n', encoding='utf-8')

# A is currently sampling, P parked after sampling, O bypassed outer blur,
# Z entered blur but has not yet written loop coordinate v7. Z is conservative:
# the source scalar cap/absolute-value proof excludes Z with A in one wave.
initialized = {'A': (True,True), 'P': (True,True), 'O': (False,False), 'Z': (True,False)}
rows = []
for states in itertools.product('APOZ', repeat=4):
    for lane, state in enumerate(states):
        if state != 'A':
            continue
        fine_h = ((lane & 2), (lane & 2) + 1)
        fine_v = ((lane & 1), (lane & 1) + 2)
        row = dict(quad=''.join(states), sampling_lane=lane,
                   source_reachability='unreachable_A_and_Z_same_wave' if 'Z' in states else 'not_excluded_by_zero_trip_proof')
        for model, hpair, vpair in (('candidate_coarse', (0,1), (0,2)), ('candidate_fine', fine_h, fine_v)):
            for axis, pair in (('dx',hpair), ('dy',vpair)):
                for comp, idx in (('u',0),('v',1)):
                    ok = all(initialized[states[q]][idx] for q in pair)
                    row[f'{model}_{axis}_{comp}'] = ('defined' if ok else 'uninitialized_dependency') + f':{pair[1]}-{pair[0]}'
            depends = any(str(row[f'{model}_{axis}_{comp}']).startswith('uninitialized_dependency')
                          for axis in ('dx','dy') for comp in ('u','v'))
            row[f'{model}_sample'] = 'uninitialized_derivative_dependency' if depends else 'initialized_operands_only_not_result_proof'
        rows.append(row)
with (OUT/'conditional-components.tsv').open('w', encoding='utf-8', newline='') as f:
    writer = csv.DictWriter(f, fieldnames=rows[0].keys(), delimiter='\t', lineterminator='\n')
    writer.writeheader()
    writer.writerows(rows)
print(json.dumps(dict(stages=len(selected), selected_pass_links=len(pass_links),
    conditional_active_lane_rows=len(rows), source_pairing_proven=False,
    unreachable_A_and_Z_rows=sum(row['source_reachability']=='unreachable_A_and_Z_same_wave' for row in rows),
    source_contract='REFUSED_PENDING_t_0570989b', gpu_executed=False, tests_executed=False)))
