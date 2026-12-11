"""Manifest-driven sl00 consistency join; NOT source semantics.

Independent implementation, with grammar/constants inherited from the sibling.
Emits only numeric analysis and span hashes, never serialized shader payloads.
Replays listed records, not an independent SGD5 discovery/coverage walk.
Numeric grammar remains empirical/nonunique even when every listed record passes.
"""
import collections
import csv
import hashlib
import io
import mmap
from pathlib import Path
import struct


def need(ok, what):
    if not ok:
        raise ValueError('sl00 join: ' + what)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def nums(data, lo, hi):
    result = []
    while lo < hi:
        start = lo
        value = 0
        for shift in range(0, 70, 7):
            need(lo < hi, 'truncated base128')
            b = data[lo]
            lo += 1
            need(shift < 63 or b < 2, 'base128 overflow')
            value |= (b & 127) << shift
            if b < 128:
                break
        else:
            raise ValueError('sl00 join: oversized base128')
        result.append((value, start, lo))
        need(len(result) <= 65536, 'token count')
    return result


def join(blobs, elf_path, archive_path, origin_stage_spans):
    import json
    contract = json.loads(blobs['contract.json'])
    receipt = json.loads(blobs['metadata-receipt.json'])
    need(contract['shader_acceptance'] is False and receipt['shader_acceptance'] is False,
         'acceptance must remain false')
    need(contract['full_quad_refusal'] == 'unchanged'
         and contract['defined_parked_lane_snapshots'] == 'must_remain_preserved', 'policy drift')
    for key in ['PC_mapping', 'liveness_mapping', 'register_mapping',
                'original_sample_0x1d0_intrinsic', 'initial_v6_v7_domain',
                'never_written_value_consistency', 'PS5_A0_authority_bridge',
                'derivative_partner_order', 'adjust_disabled_path',
                'adjust_matrix_packing', 'adjust_nonfinite_behavior']:
        need(contract['proof_status'][key] == 'unknown', key + ' unexpectedly closed')
    need(contract['runtime_changes'] is False, 'runtime policy drift')
    for key in ['middle_record_grammar', 'packed_region_bit_grammar',
                'field_list_numeric_ids_and_forms', 'source_location_mapping']:
        need(contract['proof_status'][key] == 'unknown', key + ' unexpectedly closed')
    need(contract['proof_status']['actual_metadata_reader_writer'] == 'not_identified'
         and contract['proof_status']['retained_source_or_IR'] == 'not_established_and_not_proved_stripped'
         and contract['proof_status']['source_pair_ordering'] == 'independent_unclosed_obligation',
         'source-scope policy drift')
    need(set(contract['prohibited_substitutions']) == {'default_zero', 'fixed_LOD',
         'Grad_baseUV', 'config8_skip', 'fullquad_relaxation',
         'recomputed_parked_coordinates', 'fabricated_witness'}, 'substitution policy drift')
    raw_manifest = blobs['records.tsv']
    need(sha(raw_manifest) == receipt['all_record_locators']['sha256'], 'manifest receipt pin')
    records = list(csv.DictReader(io.StringIO(raw_manifest.decode()), delimiter='\t'))
    need(len(records) == receipt['all_record_locators']['count'] == 18909, 'record count')
    counts = collections.Counter()
    cohorts = collections.Counter()
    seen = set()
    headers = set()
    intervals = {True: [], False: []}
    focus = {}
    with Path(elf_path).open('rb') as ef, Path(archive_path).open('rb') as af:
        with mmap.mmap(ef.fileno(), 0, access=mmap.ACCESS_READ) as elf, \
             mmap.mmap(af.fileno(), 0, access=mmap.ACCESS_READ) as archive:
            for name, data, pin in [('elf', elf, receipt['coverage']['elf']['elf']),
                                    ('archive', archive, receipt['coverage']['archive']['archive'])]:
                need(len(data) == pin['bytes'] and sha(data) == pin['sha256'], name + ' identity')
            need(elf[:6] == b'\x7fELF\x02\x01', 'ELF64LE')
            phoff = struct.unpack_from('<Q', elf, 32)[0]
            phstride, phcount = struct.unpack_from('<HH', elf, 54)
            need(phstride == 56 and phcount < 256, 'program headers')
            ph = [struct.unpack_from('<II6Q', elf, phoff + i * phstride) for i in range(phcount)]

            def va_file(va, size):
                matches = [p[2] + va - p[3] for p in ph
                           if p[0] == 1 and p[3] <= va <= va + size <= p[3] + p[5]]
                need(len(matches) == 1, 'unique file-backed VA')
                return matches[0]

            def file_va(at, size):
                matches = [p[3] + at - p[2] for p in ph
                           if p[0] == 1 and p[2] <= at <= at + size <= p[2] + p[5]]
                need(len(matches) == 1, 'unique PT_LOAD span')
                return matches[0]

            dynamic = [p for p in ph if p[0] == 2]
            need(len(dynamic) == 1, 'unique PT_DYNAMIC')
            p = dynamic[0]
            tags = {}
            for tag, value in struct.iter_unpack('<QQ', elf[p[2]:p[2] + p[5]]):
                if tag == 0:
                    break
                if tag in (7, 8, 9):
                    need(tag not in tags, 'duplicate DT_RELA tag')
                    tags[tag] = value
            need(tags[9] == 24 and tags[8] % 24 == 0, 'DT_RELA shape')
            rela = va_file(tags[7], tags[8])
            relocs = {}
            for at in range(rela, rela + tags[8], 24):
                slot, kind, addend = struct.unpack_from('<QQq', elf, at)
                if kind == 8:
                    need(slot not in relocs, 'duplicate relocation')
                    relocs[slot] = (addend, at)

            for row in records:
                origin = row['origin']
                is_elf = origin.startswith('elf_')
                d = elf if is_elf else archive
                need(is_elf or origin == 'archive_sgd5_stage', 'record origin')
                h, c, m = (int(row[k], 16) for k in ['header_file', 'code_file', 'sl00_start'])
                size = int(row['sl00_bytes'])
                identity = (is_elf, m)
                need(identity not in seen, 'duplicate listed record')
                seen.add(identity)
                need((is_elf, h) not in headers, 'duplicate listed header')
                headers.add((is_elf, h))
                intervals[is_elf].append((m, m + size))
                need(0 <= h < c <= m < m + size <= len(d), 'record bounds')
                need(d[h:h + 4] == b'1234' and d[m:m + 4] == b'sl00', 'record stamps')
                hl, cl = struct.unpack_from('<II', d, h + 64)
                end = c + cl
                footer = end - 48
                need(hl >= 0x5c and h + hl <= c and end <= len(d)
                     and m + size <= footer, 'header/code bounds')
                need(d[footer:footer + 8] == b'barefoot', 'footer stamp')
                version, isa, lit, meta = struct.unpack_from('<4I', d, footer + 16)
                need(version == 1 and isa > 0 and c + isa <= m
                     and c + ((isa + 15) & ~15) + lit == m and meta == size, 'footer extents')
                root, declared, reserved = struct.unpack_from('<III', d, m + 4)
                need(declared == size and 16 <= root < size and ((size + 15) & ~15) == footer - m
                     and not any(d[m + size:footer]), 'metadata size/alignment')
                need(sha(d[m:m + size]) == row['sl00_sha256'], 'listed metadata hash')
                if is_elf:
                    hv, cv = file_va(h, hl), file_va(c, cl)
                    if origin == 'elf_toolkit_relocated_pair':
                        slot = int(row['pair_slot_va'], 16)
                        need(relocs.get(slot) == (hv, int(row['header_rela_file'], 16))
                             and relocs.get(slot + 8) == (cv, int(row['code_rela_file'], 16)),
                             'actual adjacent relocated pair')
                    elif origin == 'elf_toolkit_direct_create':
                        call = int(row['create_call_va'], 16)
                        need(any(p[0] == 1 and p[1] & 1 and p[3] <= call - 14
                                 and call + 5 <= p[3] + p[5] for p in ph), 'executable call span')
                        at = va_file(call - 14, 19)
                        need(d[at:at + 3] == b'\x48\x8d\x35'
                             and d[at + 7:at + 10] == b'\x48\x8d\x15'
                             and d[at + 14] == 0xe8, 'actual argument/call instructions')
                        need(call - 7 + struct.unpack_from('<i', d, at + 3)[0] == hv
                             and call + struct.unpack_from('<i', d, at + 10)[0] == cv
                             and call + 5 + struct.unpack_from('<i', d, at + 15)[0] == 0x8f68ee0,
                             'actual argument/call targets')
                    else:
                        need(origin == 'elf_embedded_sgaProg', 'unhandled ELF origin')
                if origin in {'elf_embedded_sgaProg', 'archive_sgd5_stage'}:
                    need(h >= 16 and d[h - 16:h - 8] == b'sgaProg\x00'
                         and struct.unpack_from('<II', d, h - 8) == (hl, cl)
                         and h + hl == c, 'actual wrapper/header join')
                tokens = nums(d, m + root, m + size)
                values = [t[0] for t in tokens]
                target = struct.unpack_from('<I', d, h + 0x4c)[0]
                stage = d[h + 0x5a]
                revision = struct.unpack_from('<I', d, footer + 0x24)[0]
                matches = [i for i in range(len(values) - 3) if values[i] == target
                           and values[i + 1] in (11000, 12000, 13000) and values[i + 3] == stage]
                need(len(matches) == 1, 'unique empirical root tuple')
                i = matches[0]
                a_index = i + 4
                if stage == 8:
                    need(values[i + 4:i + 12] == [4, 104, 16, 64, 0, 0, 5, 0],
                         'bounded empirical stage8 extension')
                    a_index = i + 12
                need(a_index + 2 <= len(values), 'root extent token bound')
                a, b = values[a_index:a_index + 2]
                need(16 <= a <= a + b <= root, 'dictionary/packed bounds')
                need(root == int(row['root_relative']) and a == int(row['schema_end_relative'])
                     and b == int(row['packed_bytes']), 'manifest extents')
                need([target, stage, values[i + 1], values[i + 2], revision] ==
                     [int(row[k], 0) for k in ['target', 'type', 'family_number', 'build_number', 'revision']],
                     'manifest root/header/footer correlation')
                suffixes = [n for n in (1, 3, 5) if len(values) >= n and values[-n] == revision]
                need(len(suffixes) == 1, 'unique revision suffix')
                schemas = 0
                q = m + 16
                while q < m + a:
                    # Decode only a tag here, then raw u8 pairs, not all varints.
                    for n in range(1, 11):
                        need(q + n <= m + a, 'tag bound')
                        if d[q + n - 1] < 128:
                            nums(d, q, q + n)
                            q += n
                            break
                    else:
                        raise ValueError('sl00 join: tag overflow')
                    while True:
                        need(q + 2 <= m + a, 'field-pair bounds')
                        field, form = d[q:q + 2]
                        q += 2
                        if field == form == 0:
                            break
                        need(field != 0 and form != 0, 'empirical zero-pair grammar')
                    schemas += 1
                need(q == m + a and schemas == int(row['schema_count']), 'dictionary endpoint/count')
                counts[origin] += 1
                cohorts[(values[i + 1], values[i + 2])] += 1
                if not is_elf and c in (0x315ce99, 0x48d89):
                    name = 'PS27' if c == 0x315ce99 else 'VS3'
                    selected = next(x for x in receipt['focus'] if int(x['code_file'], 16) == c)
                    origin = origin_stage_spans[name]
                    need(c == int(origin['code_field']['range'][0], 16)
                         and [hex(m), hex(m + size)] == origin['sl00']['range']
                         and size == origin['sl00']['bytes']
                         and row['sl00_sha256'] == origin['sl00']['sha256'],
                         name + ' actual origin-key/header/code/sl00 join')
                    regions = {}
                    for label, lo, hi in [('schema_table', m + 16, m + a),
                                          ('packed_candidate', m + a, m + a + b),
                                          ('opaque_middle', m + a + b, m + root),
                                          ('root', m + root, m + size)]:
                        pin = dict(range=[hex(lo), hex(hi)], bytes=hi - lo, sha256=sha(d[lo:hi]))
                        need(pin == selected[label], name + ' focused span ' + label)
                        regions[label] = pin
                    need(values == [t['value'] for t in selected['root_tokens']], name + ' root values')
                    focus[name] = dict(regions=regions, root_values=values,
                                       semantic_interpretation='unassigned_not_source_or_PC_proof')
            raw_elf_offsets = set()
            q = 0
            while (q := elf.find(b'sl00', q)) != -1:
                raw_elf_offsets.add(q)
                q += 1
            need(raw_elf_offsets == {m for is_elf, m in seen if is_elf},
                 'manifest frames account for all raw ELF sl00 markers')
    for entries in intervals.values():
        ordered = sorted(entries)
        need(all(a[1] <= b[0] for a, b in zip(ordered, ordered[1:])), 'overlapping metadata spans')
    need(dict(counts) == {'elf_toolkit_direct_create': 62, 'elf_toolkit_relocated_pair': 515,
                         'elf_embedded_sgaProg': 148, 'archive_sgd5_stage': 18184}, 'origin totals')
    need(len(cohorts) == 4 and len(focus) == 2, 'cohort/focus accounting')
    return dict(status='STRUCTURAL_JOIN_ONLY_SEMANTIC_CONTRACT_OPEN', shader_acceptance=False,
                manifest_sha256=sha(raw_manifest), manifest_driven_records_verified=len(records),
                counts=dict(counts), cohorts=[dict(family=k[0], build=k[1], records=v)
                                             for k, v in sorted(cohorts.items())],
                selected_reparsed_regions=focus, preserved_proof_status=contract['proof_status'],
                next_parser_lead=contract['next_parser_lead'],
                not_replayed=['Complete SGD5 loader walk or independent discovery of manifest records',
                              '45.5GB binary content scan or compressed-container marker assignment',
                              'Unique or authoritative metadata semantic schema',
                              'Texture execution, source/IR retention or absence, shader acceptance'],
                direct_call_name='62 exact argument/call spans target0x8f68ee0; sceAgcCreateShader name inherited, import/NID name not resolved here',
                elf_raw_marker_accounting='All raw sl00 markers equal manifest-framed ELF record starts; not a new program catalog',
                bounded_grammar='Base128 roots and tag/u8-pair dictionaries remain empirical/nonunique')
