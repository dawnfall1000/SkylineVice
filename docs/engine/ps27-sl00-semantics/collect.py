"""CPU metadata replay from immutable predecessor manifest, not a rescan."""
import argparse
import collections
import csv
import hashlib
import io
import json
import mmap
import pathlib
import struct
import subprocess
import types
from parser import parse, need

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = 'dc4c4ea2ad27fa610a5bdb1053b99bbd05a25a72'
PRE = 'crates/sv-shader/evidence/ps27-sl00-decoder/'
SOURCES = {'elf': ('D:/SkylineVice/_decomp/ps5-retail/eboot.elf', '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'),
           'archive': ('F:/GTAVIPS5/shaders.rpf', 'c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788')}


def blob(path):
    return subprocess.check_output(['git', 'show', BASE + ':' + PRE + path], cwd=ROOT)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def replay():
    manifest = blob('records.tsv')
    old_source = blob('decoder.py')
    old = types.ModuleType('predecessor')
    exec(compile(old_source, BASE + ':' + PRE + 'decoder.py', 'exec'), old.__dict__)
    rows = list(csv.DictReader(io.StringIO(manifest.decode()), delimiter='\t'))
    need(len(rows) == 18909, 'manifest count changed')
    counts = collections.Counter()
    rejects = []
    focus = []
    summaries = []
    source_pins = {}
    ref_stats = collections.Counter()
    tag_stats = collections.Counter()
    form_stats = collections.Counter()
    for carrier, (path, expected) in SOURCES.items():
        with open(path, 'rb') as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as data:
            need(digest(data) == expected, carrier + ' hash changed')
            source_pins[carrier] = {'path': path, 'sha256': expected, 'bytes': len(data)}
            for row in rows:
                if (row['origin'] == 'archive_sgd5_stage') != (carrier == 'archive'):
                    continue
                m, size, h, c = int(row['sl00_start'], 16), int(row['sl00_bytes']), int(row['header_file'], 16), int(row['code_file'], 16)
                raw = data[m:m + size]
                need(digest(raw) == row['sl00_sha256'], 'record pin changed')
                f = m + ((size + 15) & ~15)
                framed = old.decode(data, m, f, h)
                a, b, root = int(row['schema_end_relative']), int(row['packed_bytes']), int(row['root_relative'])
                need((framed['correlated']['table_end_relative'], framed['correlated']['packed_candidate_bytes'], framed['root_offset_word']) == (a, b, root), 'predecessor extents disagree')
                profile = '/'.join(row[k] for k in ('family_number', 'build_number'))
                key = carrier + ':' + row['sl00_start']
                counts[profile + ':attempted'] += 1
                try:
                    parsed = parse(raw, a, b, root)
                except ValueError as ex:
                    rejects.append({'record': key, 'cohort': profile, 'error': str(ex)})
                    continue
                counts[profile + ':accepted'] += 1
                node_count = len(parsed['nodes'])
                counts[profile + ':nodes'] += node_count
                counts[profile + ':packed_bytes_opaque'] += b
                counts[profile + ':packed_bytes_not_range_covered'] += b - parsed['packed']['range_covered_bytes']
                for node in parsed['nodes'].values():
                    tag_stats[(profile, node['tag'])] += 1
                    for field in node['fields']:
                        form_stats[(profile, field['id'], field['form'])] += 1
                for ref in parsed['form40_references']:
                    direction = 'null' if not ref['target'] else 'forward' if ref['target'] > ref['source'] else 'self' if ref['target'] == ref['source'] else 'backward'
                    ref_stats[(profile, direction, ref['padded'])] += 1
                serial = (json.dumps(parsed, sort_keys=True, separators=(',', ':')) + '\n').encode()
                summaries.append([key, profile, node_count, len(parsed['prefix_links']), len(parsed['form40_references']), len(parsed['form60_ranges']), b, digest(serial)])
                if carrier == 'archive' and c in (0x315ce99, 0x48d89):
                    hl, cl = struct.unpack_from('<II', data, h + 64)
                    isa = struct.unpack_from('<I', data, c + cl - 48 + 20)[0]
                    focus.append({'record': row, 'archive_file_base': hex(m),
                                  'header_pin': {'span': [hex(h), hex(h + hl)], 'sha256': digest(data[h:h + hl])},
                                  'code_pin': {'span': [hex(c), hex(c + cl)], 'sha256': digest(data[c:c + cl])},
                                  'isa_pin': {'span': [hex(c), hex(c + isa)], 'sha256': digest(data[c:c + isa])},
                                  'graph': parsed})
    text = 'record\tcohort\tnodes\tprefix_links\tform40_refs\tform60_ranges\topaque_packed_bytes\tcanonical_graph_sha256\n'
    text += ''.join('\t'.join(map(str, row)) + '\n' for row in summaries)
    receipt = {'schema_version': 1, 'shader_acceptance': False,
               'grammar_authority': 'empirical_cross_cohort_not_identified_reader',
               'sources': source_pins,
               'dependencies': {'commit': BASE, 'records_tsv_sha256': digest(manifest),
                                'decoder_py_sha256': digest(old_source)},
               'counts': dict(sorted(counts.items())), 'accepted': len(summaries), 'rejections': rejects,
               'reference_direction_counts': [[*key, value] for key, value in sorted(ref_stats.items())],
               'node_tag_counts': [[*key, value] for key, value in sorted(tag_stats.items())],
               'field_form_counts': [[*key, value] for key, value in sorted(form_stats.items())],
               'focus': focus, 'graph_manifest_sha256': digest(text.encode()),
               'numeric_residual_definition': 'zero after dictionary/node framing; packed bytes are entirely undecoded, not zero residual semantics'}
    return (json.dumps(receipt, sort_keys=True, indent=2) + '\n').encode(), text.encode()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--write-receipt', action='store_true')
    ap.add_argument('--check', action='store_true')
    args = ap.parse_args()
    receipt, manifest = replay()
    if args.write_receipt:
        (HERE / 'receipt.json').write_bytes(receipt)
        (HERE / 'graphs.tsv').write_bytes(manifest)
    if args.check:
        need((HERE / 'receipt.json').read_bytes() == receipt, 'receipt differs')
        need((HERE / 'graphs.tsv').read_bytes() == manifest, 'graph manifest differs')
    result = json.loads(receipt)
    print(json.dumps({**{k: result[k] for k in ('accepted', 'counts', 'graph_manifest_sha256', 'shader_acceptance')}, 'rejection_counts': dict(collections.Counter(r['error'] for r in result['rejections'])), 'rejection_examples': result['rejections'][:6]}, indent=2))


if __name__ == '__main__':
    main()
