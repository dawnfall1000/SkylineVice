#!/usr/bin/env python3
"""Symbolic conditional obligations: no ISA interpreter, GPU or test suite.

Read source-pinned AMD compiler permutation tables. Enumerate source-register
establishedness for two comparison models, never selecting a PS5 model.
"""
from pathlib import Path
import collections
import csv
import hashlib
import itertools
import json
import math
import re
import struct

ROOT = Path(__file__).resolve().parent
CACHE = ROOT / '_cache'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def f32(value):
    try:
        return struct.unpack('<f', struct.pack('<f', value))[0]
    except OverflowError:
        return math.copysign(math.inf, value)


def classify(value):
    if math.isnan(value):
        return 'NaN'
    if math.isinf(value):
        return '-infinity' if value < 0 else '+infinity'
    return value


def reference_matrix(gx, gy, matrix):
    a, b, c, d = matrix
    return [classify(f32(f32(a * gx) + f32(b * gy))),
            classify(f32(f32(c * gx) + f32(d * gy)))]


def main():
    receipt = json.loads((ROOT / 'sources.json').read_text(encoding='utf-8'))
    pins = {r['id']: r for r in receipt['sources']}
    for key in ['llpc-misc', 'llvm-wqm', 'pal-gfx10-sampler']:
        if digest(CACHE / (key + '.txt')) != pins[key]['sha256']:
            raise RuntimeError('Source pin mismatch: ' + key)
    source = (CACHE / 'llpc-misc.txt').read_text(encoding='utf-8')
    arrays = []
    for name in ['FirstDppCtrl', 'SecondDppCtrl']:
        match = re.search(name + r'\[4\]\s*=\s*\{(.*?)\}', source, re.S)
        if not match:
            raise RuntimeError('Cannot locate source permutation table')
        arrays.append([int(token, 16) for token in re.findall(r'0x[0-9A-Fa-f]+', match.group(1))])
    first, second = arrays
    if not (len(first) == len(second) == 4):
        raise RuntimeError('Changed source permutation table size')
    partners: dict[str, list[dict]] = {}
    for mode, xi, yi in [('coarse-comparison', 0, 2), ('fine-comparison', 1, 3)]:
        partners[mode] = [
            {'lane': lane,
             'dx': [(second[xi] >> (2 * lane)) & 3, (first[xi] >> (2 * lane)) & 3],
             'dy': [(second[yi] >> (2 * lane)) & 3, (first[yi] >> (2 * lane)) & 3]}
            for lane in range(4)]
    # True is established source-operand lifetime, not finiteness or a sample result rule.
    lifetime = {'A': {'u': True, 'v': True}, 'P': {'u': True, 'v': True},
                'O': {'u': False, 'v': False}, 'Z': {'u': True, 'v': False}}
    fields = ['model', 'states_0123', 'active_lane', 'zero_trip_excluded',
              'dx_u', 'dx_v', 'dy_u', 'dy_v', 'dx_endpoints', 'dy_endpoints',
              'parked_endpoint_tokens', 'sample_result']
    rows: list[dict] = []
    for states in itertools.product('APOZ', repeat=4):
        for lane, state in enumerate(states):
            if state != 'A':
                continue
            for model, mapping in partners.items():
                pairs = mapping[lane]
                row = {'model': model, 'states_0123': ''.join(states),
                       'active_lane': lane, 'zero_trip_excluded': int('Z' in states),
                       'sample_result': 'NOT_CONCLUDED'}
                parked = set()
                for axis in ['dx', 'dy']:
                    a, b = pairs[axis]
                    row[axis + '_endpoints'] = f'{b}-{a}'
                    for component in ['u', 'v']:
                        row[axis + '_' + component] = int(lifetime[states[a]][component] and lifetime[states[b]][component])
                        for endpoint in [a, b]:
                            if states[endpoint] == 'P':
                                parked.add(f'{component}{endpoint}_last_sample_bits')
                row['parked_endpoint_tokens'] = ','.join(sorted(parked))
                rows.append(row)
    with (ROOT / 'conditional-components.tsv').open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)
    sampler = [0x92, 0xfff000, 0x06500000, 0]
    comparisons = []
    for gx, gy, name in [(3.0, math.inf, 'finite_dx_infinite_dy'),
                         (math.inf, 3.0, 'infinite_dx_finite_dy'),
                         (3.0, math.nan, 'finite_dx_nan_dy'),
                         (3.0, 5.0, 'finite_control')]:
        comparisons.append({'case': name, 'true_bypass': [classify(gx), classify(gy)],
                            'identity_matrix_ieee_reference': reference_matrix(gx, gy, [1.0, 0.0, 0.0, 1.0]),
                            'zero_matrix_ieee_reference': reference_matrix(gx, gy, [0.0, 0.0, 0.0, 0.0])})
    # Locator searches on downloaded PDFs are extraction checks, not hardware proofs.
    anchors = {
        'amd-angular-lod': ['Equation (2)', 'partial derivative generator', 'mipmapping or anisotropic', 'FIG. 2', 'FIG. 5'],
        'sony-nonorthogonal': ['Gradient Adjustment', 'trans_xx', 'lower right', 'without modification'],
        'sony-per-pixel-scale': ['Per-Pixel Gradient Adjustment', 'scaleX', 'non-orthonormality'],
        'amd-vrs': ['helper pixels', 'coarse quads'],
        'r600-isa': ['FETCH_WHOLE_QUAD', 'NaN', 'Sample Texture'],
    }
    locators = {}
    for key, terms in anchors.items():
        text = (CACHE / (key + '-pages.txt')).read_text(encoding='utf-8')
        pages = re.split(r'=== PDF PAGE (\d+) ===\n', text)
        locators[key] = {}
        for term in terms:
            normalized = re.sub(r'[^a-z0-9]+', ' ', term.lower()).strip()
            matches = []
            for page_no, page in zip(pages[1::2], pages[2::2]):
                normalized_page = re.sub(r'[^a-z0-9]+', ' ', page.lower()).strip()
                if re.search(r'\b' + re.escape(normalized) + r'\b', normalized_page):
                    matches.append(int(page_no))
            locators[key][term] = matches
    result = {
        'schema_version': 1, 'source': 'AMD LLPC comparison only; PS5 texture mode is NOT selected',
        'llpc_sha256': pins['llpc-misc']['sha256'], 'source_span': 'MiscBuilder.cpp:197-232',
        'pixel_number_is_not_proved_ps5_lane_id': True,
        'coarse_first_second': [first[0], second[0], first[2], second[2]],
        'fine_first_second': [first[1], second[1], first[3], second[3]],
        'partners': partners, 'state_operand_establishedness': lifetime,
        'rows': len(rows), 'rows_by_model': dict(collections.Counter(r['model'] for r in rows)),
        'zero_trip_excluded_rows': sum(r['zero_trip_excluded'] for r in rows),
        'rows_not_excluded_by_zero_trip_proof': sum(not r['zero_trip_excluded'] for r in rows),
        'not_a_reachability_proof_for_all_remaining_rows': True,
        'component_table_sha256': digest(ROOT / 'conditional-components.tsv'),
        'sampler_words_hex': ['0x92', '0xfff000', '0x06500000', '0'],
        'pal_interpretation_only': {'deriv_adjust_en': (sampler[2] >> 31) & 1,
                                    'matrix_storage': hex(sampler[3]),
                                    'xy_mag_filter': (sampler[2] >> 20) & 3,
                                    'xy_min_filter': (sampler[2] >> 22) & 3,
                                    'mip_filter': (sampler[2] >> 26) & 3},
        'nonfinite_countermodel': {'scope': 'CPU IEEE reference illustration; not AMD/PS5 rounding, NaN handling or witness',
                                  'operation': 'two separately rounded binary32 multiplies then rounded add, no FMA',
                                  'examples': comparisons},
        'source_pdf_locators': locators,
        'shader_acceptance': False, 'gpu_executed': False, 'tests_executed': False,
        'title_executed': False, 'runtime_changed': False,
    }
    (ROOT / 'symbolic-receipt.json').write_text(json.dumps(result, indent=2, allow_nan=False) + '\n', encoding='utf-8', newline='\n')
    print(json.dumps(result, indent=2, allow_nan=False))

if __name__ == '__main__':
    main()
