"""Join immutable PS27 evidence; metadata collection, never shader admission.

Reads only pinned Git blobs and the named authorized SDK/archive files. Does
not execute sibling collectors, compilers, tests, GPU work or downloaded code.
Run from the private worktree: python -B <this path>.
"""
import collections
import csv
import hashlib
import io
import json
import re
import struct
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
GXDK = Path('D:/SkylineVice/_SDK/Xbox-DEV-2026-10-Microsoft-GDKX-10.0.26100.9661/Extracted/2026.10-GDKX-ExtractedforBuildSystems/Microsoft GDK/261000/GXDK')
ARCHIVE = Path('F:/GTAVIPS5/shaders.rpf')
ARCHIVE_SHA = 'c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788'


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def hash_file(path):
    h = hashlib.sha256()
    with path.open('rb') as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()


def git_blob(ref):
    return subprocess.check_output(['git', 'show', ref], cwd=ROOT)


def rows(data):
    return list(csv.DictReader(io.StringIO(data.decode('utf-8')), delimiter='\t'))


def main():
    manifest_bytes = (HERE / 'integration-inputs.json').read_bytes()
    manifest = json.loads(manifest_bytes)
    require(manifest['schema_version'] == 1, 'manifest schema')
    require(manifest['shader_acceptance'] is False, 'manifest acceptance changed')
    receipts = []
    data = {}
    contracts = {}
    for source in manifest['inputs']:
        role = source['role']
        data[role] = {}
        for item in source['files']:
            require(item['path'].startswith(source['directory']), 'out-of-directory evidence')
            value = git_blob(source['commit'] + ':' + item['path'])
            require(len(value) == item['bytes'] and digest(value) == item['sha256'], item['path'])
            rel = item['path'][len(source['directory']):]
            data[role][rel] = value
        document = source.get('contract_document', 'contract.json')
        parsed = json.loads(data[role][document])
        if role == 'origin':
            origin = parsed
            require(origin['status']['shader_acceptance'] is False, 'origin acceptance changed')
        else:
            contracts[role] = parsed
            require(parsed['shader_acceptance'] is False, role + ' acceptance changed')
        receipts.append(dict(role=role, commit=source['commit'], verified_blobs=len(source['files']),
                             contract_document=document, contract_sha256=digest(data[role][document])))

    require(set(data) == {'public', 'local', 'mechanism', 'source', 'mask', 'origin', 'decoder'}, 'roles changed')
    require(contracts['public']['complete_ps5_contract'] is False, 'public completeness changed')
    require(contracts['mechanism']['source_pairing_proven'] is False, 'pairing changed')
    require(contracts['mechanism']['ps5_adjust_semantics_proven'] is False, 'adjust changed')
    require(contracts['source']['schema'] == 'skylinevice.ps27-source-closure.v1', 'source schema')
    require(contracts['source']['shader_implementation_changed'] is False, 'source implementation changed')
    source_receipt = json.loads(data['source']['source-receipt.json'])
    require(ARCHIVE_SHA in json.dumps(source_receipt), 'archive identity not in source receipt')

    artifact_rows = rows(data['local']['binary/artifacts.tsv'])
    artifacts = []
    current_hashes = {}
    for r in artifact_rows:
        rel = Path(r['relative_to_GXDK'])
        require(not rel.is_absolute() and '..' not in rel.parts, 'artifact relative path')
        path = GXDK / rel
        require(path.stat().st_size == int(r['bytes']), 'artifact size ' + str(rel))
        actual = hash_file(path)
        require(actual == r['sha256'], 'artifact hash ' + str(rel))
        current_hashes[path.as_posix().casefold()] = actual
        artifacts.append(dict(relative_to_GXDK=rel.as_posix(), sha256=actual, bytes=path.stat().st_size))
    require(len(artifacts) == 12, 'artifact count')
    require(ARCHIVE.stat().st_size == 246563760 and hash_file(ARCHIVE) == ARCHIVE_SHA, 'original archive')

    # Rehash the new handoff's transitive Git pins and the actual selected
    # archive spans. Catalog totals below remain sibling structural-parse
    # findings, not a second catalog walk or recovered source semantics.
    origin_git_pins = {}
    for ref, pin in origin['evidence_pins']['git_blobs'].items():
        value = git_blob(ref)
        require(len(value) == pin['bytes'] and digest(value) == pin['sha256'], 'origin Git pin ' + ref)
        origin_git_pins[ref] = pin
    origin_statuses = origin['status']
    require(origin['archive']['sha256'] == ARCHIVE_SHA and origin['archive']['bytes'] == ARCHIVE.stat().st_size,
            'origin archive identity')
    for key in ['derivative_pairing', 'derivative_adjust_bypass', 'derivative_adjust_matrix_packing',
                'target_compiler_bridge']:
        require(origin_statuses[key] == 'open', 'origin status ' + key)
    require(origin_statuses['full_quad_refusal'] == 'unchanged'
            and origin_statuses['sl00_body_schema'] == 'open_bounded_opaque'
            and origin_statuses['source_debug_ir'] == 'not_established_and_not_proven_stripped',
            'origin schema/source/refusal statuses')
    base_extent = origin['members_by_physical_extent'][0]
    require(base_extent['filename'] == 'sga_ps5_final.fxdb'
            and set(base_extent['focus']) == {'PS27', 'VS3'}, 'origin selected bank/pair')
    require(base_extent['focus']['PS27']['key'] == contracts['mask']['stage']['ps_key']
            == '734c34ed9656097d' and base_extent['focus']['VS3']['key'] == 'f15d9b9502a7bc2a',
            'origin selected stage keys')
    origin_stage_spans = {}
    with ARCHIVE.open('rb') as f:
        for stage, record in base_extent['focus'].items():
            checked = {}
            f.seek(int(record['key_location'], 16))
            require(struct.unpack('<Q', f.read(8))[0] == int(record['key'], 16), stage + ' original key')
            for name in ['agc_header', 'code_field', 'isa']:
                pin = record[name]
                lo, hi = map(lambda x: int(x, 16), pin['range'])
                bank_lo, bank_hi = (int(x, 16) for x in base_extent['range'])
                record_lo, record_hi = (int(x, 16) for x in record['record']['range'])
                require(bank_lo <= record_lo <= lo <= hi <= record_hi <= bank_hi, stage + ' extent containment')
                f.seek(lo)
                value = f.read(hi - lo)
                require(len(value) == pin['bytes'] and digest(value) == pin['sha256'], stage + ' ' + name)
                checked[name] = {key: pin[key] for key in ['range', 'bytes', 'sha256']}
            pin = record['sl00']['record']
            lo, hi = map(lambda x: int(x, 16), pin['range'])
            code_lo, code_hi = (int(x, 16) for x in record['code_field']['range'])
            isa_lo, isa_hi = (int(x, 16) for x in record['isa']['range'])
            require(code_lo == isa_lo <= isa_hi <= lo <= hi <= code_hi,
                    stage + ' ISA/sl00/code containment')
            f.seek(lo)
            value = f.read(hi - lo)
            require(len(value) == pin['bytes'] and digest(value) == pin['sha256'], stage + ' sl00')
            require(value[:4] == b'sl00', stage + ' sl00 tag')
            word4, length, wordc = struct.unpack_from('<III', value, 4)
            require(length == len(value) and word4 == record['sl00']['unassigned_word_at_0x04']
                    and hex(wordc) == record['sl00']['unassigned_word_at_0x0c'], stage + ' sl00 header')
            checked['sl00'] = dict(pin, word4_unassigned=word4, word8_physical_length=length,
                                   wordc_unassigned=hex(wordc), decoded_schema=None)
            origin_stage_spans[stage] = checked
    elf_path = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
    elf = elf_path.read_bytes()
    require(len(elf) == origin['evidence_pins']['elf']['bytes']
            and digest(elf) == origin['evidence_pins']['elf']['sha256'], 'original ELF')
    # These are deliberately raw hits, not a shader/header census. The new
    # decoder owner must frame them before interpreting any cohort relationship.
    raw_hits = {tag.decode(): [hex(m.start()) for m in re.finditer(tag, elf)]
                for tag in [b'sl00', b'barefoot']}
    elf_lead = dict(path=elf_path.as_posix(), sha256=digest(elf), bytes=len(elf),
                    raw_hit_counts={k: len(v) for k, v in raw_hits.items()},
                    first_raw_file_offsets={k: v[:8] for k, v in raw_hits.items()},
                    interpretation='Unframed marker hits only; not a source/IR or reader identification')
    del elf
    from sl00_join import join
    decoder_join = join(data['decoder'], elf_path, ARCHIVE, origin_stage_spans)

    # Independently rehash relative/immutable-Git references in the fact ledgers.
    # URL/document content is NOT refetched here; exact source pins/spans remain
    # in the immutable sibling contracts and their independently replayable tools.
    refs = {}
    evidence_counts = collections.Counter()
    fact_counts = {}
    for role, contract in contracts.items():
        facts = contract.get('facts', [])
        if role in {'source', 'mask', 'decoder'}:
            fact_counts[role] = dict(scope='No fact ledger in this schema; source content pinned by blob hash only.')
        else:
            counts = collections.Counter((f['status'], f['applies_to_ps5']) for f in facts)
            fact_counts[role] = [dict(status=s, applies_to_ps5=p, count=n)
                                 for (s, p), n in sorted(counts.items())]
        for fact in facts:
            require(fact['status'] in {'proved', 'inferred', 'unknown'}, 'fact status')
            for e in fact.get('evidence', []):
                source = e['source']
                require(bool(e.get('span')) and len(e.get('sha256', '')) == 64, 'missing source pin/span')
                if source in data[role]:
                    value = data[role][source]
                    key = role + ':' + source
                elif source.startswith('git:'):
                    value = git_blob(source[4:])
                    key = source
                elif re.match(r'^[0-9a-f]{40}:', source):
                    value = git_blob(source)
                    key = 'git:' + source
                elif source.replace('\\', '/').casefold() in current_hashes:
                    require(current_hashes[source.replace('\\', '/').casefold()] == e['sha256'], 'local artifact reference ' + source)
                    evidence_counts['local_artifact_reference_occurrences_verified'] += 1
                    continue
                else:
                    require(source.startswith(('https://', 'http://')), 'unclassified reference ' + source)
                    evidence_counts['url_reference_occurrences_not_replayed'] += 1
                    continue
                require(digest(value) == e['sha256'], 'reference hash ' + source)
                refs[key] = e['sha256']
                evidence_counts['internal_reference_occurrences_verified'] += 1

    table = rows(data['mechanism']['conditional-components.tsv'])
    keys = set()
    excluded = 0
    parked_rows = 0
    model_counts = collections.Counter()
    for r in table:
        model, state, lane = r['model'], r['states_0123'], int(r['active_lane'])
        require(len(state) == 4 and set(state) <= set('APOZ'), 'state alphabet')
        require(state[lane] == 'A', 'active lane')
        key = (model, state, lane)
        require(key not in keys, 'duplicate component row')
        keys.add(key)
        require(model in {'coarse-comparison', 'fine-comparison'}, 'candidate model')
        model_counts[model] += 1
        expected_pairs = ('1-0', '2-0') if model == 'coarse-comparison' else (
            ('1-0' if lane < 2 else '3-2'), ('2-0' if lane % 2 == 0 else '3-1'))
        require((r['dx_endpoints'], r['dy_endpoints']) == expected_pairs, 'comparison endpoints')
        parked = set()
        for axis in ['dx', 'dy']:
            end, start = map(int, r[axis + '_endpoints'].split('-'))
            for comp, suffix, established in [('u', 'u', 'APZ'), ('v', 'v', 'AP')]:
                expected = int(state[end] in established and state[start] in established)
                require(int(r[axis + '_' + comp]) == expected, 'component definedness')
                for endpoint in [start, end]:
                    if state[endpoint] == 'P':
                        parked.add(suffix + str(endpoint) + '_last_sample_bits')
        require(r['parked_endpoint_tokens'] == ','.join(sorted(parked)), 'parked snapshot tokens')
        parked_rows += bool(parked)
        # Parked tokens are source state labels, NOT permission to choose any
        # source implementation or execute arithmetic in parked lanes.
        require(r['sample_result'] == 'NOT_CONCLUDED', 'whole sample conclusion changed')
        x = int('Z' in state)
        require(int(r['zero_trip_excluded']) == x, 'A/Z exclusion')
        excluded += x
    require(len(keys) == 512 and excluded == 296, 'conditional census')
    require(dict(model_counts) == {'coarse-comparison': 256, 'fine-comparison': 256}, 'model census')


    # Preserve separate semantics gaps. Completion of a prerequisite evidence
    # card, corpus absence or comparison-target match cannot close any one.
    gaps = {}
    for role, contract in contracts.items():
        for gap in contract.get('remaining_gaps', []):
            status = gap.get('status', 'listed_unresolved_without_status_field')
            require(status in {'open', 'open_blocking', 'partial_not_acceptance', 'not_established',
                               'listed_unresolved_without_status_field'}, 'gap status changed')
            gaps.setdefault(gap['id'], []).append(dict(role=role, status=status))
    mask = contracts['mask']
    require(mask['schema'] == 'skylinevice.ps27-mask-producers', 'mask schema')
    require(mask['quad_uniformity'] == 'unknown' and mask['counterexample'] == 'OPEN', 'mask closure changed')
    require(mask['stage']['ps_key'] == '734c34ed9656097d', 'mask stage identity')
    mask_receipt = json.loads(data['mask']['source-receipt.json'])
    require(mask_receipt['archive_sha256'] == ARCHIVE_SHA, 'mask source archive pin')
    route_summary = []
    for route in mask['routes']:
        route_summary.append(dict(mode=route['mode'],
            excluded_kinds=[x['kind'] for x in route['kinds'] if x['admission'] == 'excluded'],
            conditional_kinds=[x['kind'] for x in route['kinds'] if x['admission'] == 'conditional'],
            unknown_generation_kinds=[x['kind'] for x in route['kinds'] if x.get('last_writer_generation') == 'unknown']))
    output = dict(
        schema_version=1, task='t_e41483b0',
        status='INCOMPLETE_PS5_CONTRACT_SL00_STRUCTURE_JOINED_SEMANTICS_PENDING',
        shader_acceptance=False, source_pairing_proven=False,
        ps5_adjust_semantics_proven=False, source_only_independence_proven=False,
        integration_manifest_sha256=digest(manifest_bytes), inputs=receipts,
        verifier_code_sha256={name: digest((HERE / name).read_bytes())
                              for name in ['integrate.py', 'sl00_join.py']},
        verified_git_blobs=sum(x['verified_blobs'] for x in receipts),
        internal_reference_hashes=refs, evidence_reference_counts=dict(evidence_counts),
        fact_status_counts=fact_counts,
        conditional_components=dict(rows=len(table), models=dict(model_counts),
            zero_trip_excluded=excluded, not_excluded=len(table)-excluded,
            parked_snapshot_rows_verified=parked_rows,
            table_sha256=digest(data['mechanism']['conditional-components.tsv']),
            source_pairing_not_proved=True, not_excluded_is_not_reachability=True),
        current_local_artifacts=artifacts,
        current_source_archive=dict(path=ARCHIVE.as_posix(), bytes=ARCHIVE.stat().st_size, sha256=ARCHIVE_SHA),
        remaining_gap_routes=gaps,
        mask_delivery=dict(quad_uniformity=mask['quad_uniformity'], counterexample=mask['counterexample'],
            routes=route_summary, writers=sorted(mask['writers']),
            source_receipt_sha256=digest(data['mask']['source-receipt.json']),
            replay_scope='Committed source receipt identities and status/route aggregation only; no new CPU decode, coverage, last-generation or shader simulation proof'),
        compilation_origin_delivery=dict(statuses=origin['status'],
            selected_stage_spans_rehashed=origin_stage_spans,
            transitive_git_pins_verified=origin_git_pins,
            catalog_findings_not_reparsed_here=dict(
                stages=sum(sum(x['family_counts']) for x in origin['members_by_physical_extent']),
                effects=sum(x['effect_count'] for x in origin['members_by_physical_extent']),
                banks=[dict(filename=x['filename'], stages=sum(x['family_counts']), effects=x['effect_count'])
                       for x in origin['members_by_physical_extent']]),
            not_replayed=['AGC decoded field values and relative tables', 'ELF loader anchor spans',
                          'local pseudocode export hashes', 'complete catalog parse', 'source semantics'],
            original_elf_new_decoder_lead=elf_lead,
            replay_scope='New immutable blobs/transitive Git pins, original ELF identity and raw marker hits, actual selected archive spans only; no new metadata schema or source-intrinsic proof'),
        sl00_decoder_delivery=decoder_join,
        next_prerequisite=dict(task='t_2a9ca32b',
            route='Recover actual sl00 middle-record/packed-reference grammar and source meanings from framed dictionary/record cohorts',
            mask_semantic='0E3738BB',
            stage_path='USER[0]+0x0 -> s[4:11] -> sample_lz@0x84 -> cmpx@0xf0',
            sample_contract='PS27 key734c34ed9656097d sample_a@0x1d0; initial domain, exact pairing and adjustment semantics remain open',
            distinction='Actual middle/dictionary/packed semantics, not repeated framing, marker/content inventory, codec-negative, colour-mip or mask census',
            gate='Must source-pin recovered field semantics and PS5 applicability; opaque metadata is not proof of source absence or shader acceptance'),
        parent_policy_declared_not_replayed=dict(existing_fullquad_refusal=True, parked_coordinates='last source-written bits',
            outer_never_written='No source-authorized initialization model recovered',
            no_fixed_lod=True, no_zero_seed=True, no_config8_skip=True),
        replay_scope='Immutable evidence integrity, conditional table arithmetic and local artifact identities only; exact citation spans are pinned, not independently reinterpreted here. URL content, current shader code/refusal behavior and texture execution semantics not replayed or newly established.',
        not_executed=['tests', 'builds', 'compiler targets', 'GPU', 'window', 'title', 'downloaded code'],
        runtime_changed=False)
    (HERE / 'integration-receipt.json').write_text(json.dumps(output, indent=2) + '\n', encoding='utf-8', newline='\n')
    print(json.dumps({k:output[k] for k in ['status','shader_acceptance','verified_git_blobs','evidence_reference_counts','fact_status_counts','conditional_components']}, indent=2))
    print('verified local artifacts:', len(artifacts))
    print('verified source archive:', ARCHIVE_SHA)


if __name__ == '__main__':
    main()
