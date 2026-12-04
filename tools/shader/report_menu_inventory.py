"""Verify/join a menu FXDB inventory to lower_all and bucket actual failures."""

import argparse
import re
import struct
from collections import Counter, defaultdict
from pathlib import Path

from menu_inventory import read_tsv, write_tsv
from r30_w4_programs import fnv

# Match lower_all's Stage::tag(); do not infer a Vulkan DS/HS/GS from the
# archive's numeric family. Non-VS/PS/CS materialization is unsupported.
FAMILY = dict(enumerate(('VS', 'PS', 'F2', 'F3', 'F4', 'CS')))


def stage_id(r):
    family = FAMILY[int(r['family'])] if 'family' in r else r['stage']
    return (r['archive_offset'], family, r['ordinal'], r['key'])


def program_id(r):
    return (FAMILY[int(r['family'])], r['ordinal'], r['key'])


def pass_id(r):
    return tuple(r[k] for k in ('effect', 'effect_ordinal', 'technique', 'selector', 'variation', 'pass'))


RULES = (
    ('decode: invalid branch boundary', r'branch target .* is not an instruction'),
    ('decode: reachable code past span', r'reachable code falls off the decoded span'),
    ('decode: other control flow', r'control flow of'),
    ('NGG: unavailable vertex input', r'not available in a Vulkan vertex invocation'),
    ('NGG: code-relative SGPR', r'ngg prepare: code address'),
    ('NGG: other', r'ngg prepare'),
    ('descriptor: runtime V# reformat', r'shader reformats V#'),
    ('descriptor: provenance', r'descriptor provenance'),
    ('descriptor: runtime indexing', r'runtime-indexed descriptor'),
    ('memory: typed texel buffer', r'texel[- ]buffer|typed view lowering'),
    ('memory: image GetLod', r'image_get_lod'),
    ('memory: image cube face coordinates', r'sampling a cube'),
    ('memory: image operation', r'lowering image_'),
    ('wave: pixel helper lanes / WQM', r'fragment WQM|helper lanes'),
    ('wave: lane/partition/control', r'Wave64|Wave32|wave (?:prepare|finish)'),
    ('PS: interpolation', r'VINTRP|unpaired/non-center'),
    ('PS: ancillary input', r'PS ancillary VGPR'),
    ('metadata: target/pointer', r'unsupported shader target or embedded code pointer'),
    ('metadata: stage/resource kind', r'unsupported (?:direct shader resource kind|materialized stage family or binary type)'),
    ('metadata: other', r'FXDB at'),
    ('memory: other', r'FAIL memory'),
    ('I/O: other', r'FAIL io:'),
)


def failure_kind(r):
    if r['lower'] == 'pass':
        if r['spirv_val'] != 'pass':
            return 'external SPIR-V validation'
        if r['spv_check'] != 'pass':
            return 'internal SPIR-V structural check'
        return None
    for category, pattern in RULES:
        if re.search(pattern, r['lower'], re.IGNORECASE):
            return category
    if r['decode'].startswith('FAIL'):
        return 'decode: other'
    return 'lower: other'


def unique(rows, key):
    indexed = {}
    for r in rows:
        identity = key(r)
        if identity in indexed:
            raise ValueError(f'duplicate row: {identity}')
        indexed[identity] = r
    return indexed


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for name in ('inventory', 'evidence', 'manifest', 'report', 'baseline', 'out'):
        ap.add_argument(f'--{name}', required=True, type=Path)
    args = ap.parse_args()

    inv = read_tsv(args.inventory)
    evidence = unique(read_tsv(args.evidence), pass_id)
    manifest = unique(read_tsv(args.manifest), stage_id)
    report = unique(read_tsv(args.report), stage_id)
    baseline = unique(read_tsv(args.baseline), stage_id)
    if manifest.keys() != report.keys() or not baseline.keys() <= manifest.keys():
        raise ValueError('report and manifest do not cover the same stages or omit an r38 baseline stage')
    if len(set(tuple(r.items()) for r in inv)) != len(inv) or evidence.keys() != {pass_id(r) for r in inv}:
        raise ValueError('duplicate inventory link or stale pass evidence')

    # The r30-format inventory doesn't name a bank; check its content address
    # resolves unambiguously to the extracted bank before joining.
    identity = unique(manifest.values(), lambda r: (FAMILY[int(r['family'])], r['ordinal'], r['key']))
    vertex_pairs = defaultdict(set)
    inventory_passes = defaultdict(dict)
    for r in inv:
        m = identity[program_id(r)]
        if any(m[k] != r[k] for k in ('code_len', 'code_fnv', 'program')):
            raise ValueError(f'fingerprint/program mismatch in {r}')
        p = pass_id(r)
        if r['family'] in inventory_passes[p]:
            raise ValueError(f'two distinct stages in same pass and family: {p}')
        inventory_passes[p][r['family']] = stage_id(m)
    for p, stages in inventory_passes.items():
        if '1' in stages:
            vertex_pairs[stages['1']].add(stages.get('0'))
    for k, m in manifest.items():
        if k[1] == 'PS':
            authentic = {(v[2], manifest[v]['blob']) if v else ('', '') for v in vertex_pairs[k]}
            if (m['vertex_ordinal'], m['vertex_blob']) not in authentic:
                raise ValueError(f'not an authored paired vertex blob for PS {k}')
        r = report[k]
        if any(m[field] != r[field] for field in ('program', 'effect', 'code_len')):
            raise ValueError(f'manifest/report mismatch for {k}')
        blob = (args.manifest.parent / m['blob']).read_bytes()
        if len(blob) < 16 or blob[:8] != b'sgaProg\0':
            raise ValueError(f'not an sgaProg: {m["blob"]}')
        header_len, code_len = struct.unpack_from('<II', blob, 8)
        start = 16 + header_len
        if len(blob) != start + code_len or int(r['code_len']) != code_len or fnv(blob[start:]) != m['code_fnv']:
            raise ValueError(f'extracted sgaProg fingerprint mismatch: {m["blob"]}')

    effects = defaultdict(set)
    exact = set()
    pass_results = []
    for p, stages in inventory_passes.items():
        vals = [(k, report[k]) for k in stages.values()]
        effects[p[0]].update(stages.values())
        source = evidence[p]['basis']
        if source == 'exact-selection':
            exact.update(stages.values())
        result = '; '.join(f'{k[1]}:{k[2]}={failure_kind(r) or "validated"}' for k, r in vals)
        pass_results.append((*p, source, result, evidence[p]['selection']))

    groups = defaultdict(list)
    failure_rows = []
    for k, r in report.items():
        if not (category := failure_kind(r)):
            continue
        groups[category].append(k)
        failure_rows.append((*k, r['effect'], r['program'], category, k in baseline, k in exact, r['lower'], r['spirv_val']))
    aggregates = []
    for cat, ids in sorted(groups.items(), key=lambda e: (-len(e[1]), e[0])):
        counts = Counter(k[1] for k in ids)
        examples = sorted(ids, key=lambda k: (k not in exact, k in baseline, k))[:3]
        aggregates.append((cat, len(ids), sum(k not in baseline for k in ids), sum(k in baseline for k in ids),
                           sum(k in exact for k in ids), ','.join(f'{s}={n}' for s, n in sorted(counts.items())),
                           ' | '.join(report[k]['program'] for k in examples)))
    write_tsv(args.out / 'r43-shader-failure-classes.tsv',
              ('class', 'total', 'new_vs_r30', 'r30', 'exact_selection', 'stage_counts', 'examples'), aggregates)
    write_tsv(args.out / 'r43-shader-failures-j1.tsv',
              ('archive_offset', 'stage', 'ordinal', 'key', 'effect', 'program', 'class', 'r30', 'exact_selection', 'lower', 'spirv_val'), failure_rows)
    write_tsv(args.out / 'r43-shader-passes-j1.tsv',
              ('effect', 'effect_ordinal', 'technique', 'selector', 'variation', 'pass', 'basis', 'stage_results', 'selection'), pass_results)
    effect_rows = []
    for effect, ids in sorted(effects.items(), key=lambda e: e[0].lower()):
        effect_rows.append((effect, len(ids), sum(k not in baseline for k in ids), sum(k in exact for k in ids),
                            sum(not failure_kind(report[k]) for k in ids), sum(failure_kind(report[k]) is not None for k in ids)))
    write_tsv(args.out / 'r43-shader-effects-j1.tsv',
              ('effect', 'unique_stages', 'new_vs_r30', 'exact_selection', 'validated', 'failed'), effect_rows)

    print(f'{len(inv)} links / {len(evidence)} passes / {len(effects)} effects; '
          f'{len(report)} stages, {len(report) - len(baseline)} new; {len(exact)} exact-selection stages')
    for label, keys in [('r30', baseline), ('new', manifest.keys() - baseline.keys()), ('exact', exact), ('all', report)]:
        print(label, len(keys), Counter('validated' if not failure_kind(report[k]) else 'failed' for k in keys))
    print(f'{len(groups)} failure classes; {sum(len(v) > 1 for v in vertex_pairs.values())} PS identities with multiple linked VS choices')


if __name__ == '__main__':
    main()
