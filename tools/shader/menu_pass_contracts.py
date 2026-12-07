#!/usr/bin/env python3
"""Join exact menu selections to authored blobs and audit each actual VS/PS pair.

The full-inventory report is single-stage/representative-pair evidence only.
This tool does not launch a title or a graphics device.
"""
import argparse
import csv
import mmap
import struct
import subprocess
from collections import Counter
from pathlib import Path

from extract_inventory import stage_tables


PASS = ('effect', 'effect_ordinal', 'technique', 'selector', 'variation', 'pass')

# Ordinary declarations whose words and widths are recovered at the ELF
# addresses in menu_pass_layouts.tsv. Portal width is a minimum, not a
# substitute for the actual stride of the stream bound by the portal draw.
IM_WORDS = '00000300,60018e06,70020807'
AUTHORED = {
    ('im', '38', '0'): (24, IM_WORDS),
    ('im', '90', '0'): (24, IM_WORDS),
    ('firevolumes', '0', '0'): (8, '00000500'),
    ('deferred_tiled', '0', '8'): (16, '00000100'),
}


def rows(path):
    with path.open(encoding='utf-8-sig', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def write(path, fields, records):
    with path.open('w', encoding='utf-8', newline='') as f:
        w = csv.DictWriter(f, fieldnames=fields, delimiter='\t', lineterminator='\n')
        w.writeheader()
        w.writerows(records)


def identity(row, fields):
    return tuple(row[k] for k in fields)


def unique(records, fields):
    d = {}
    for r in records:
        k = identity(r, fields)
        if k in d:
            raise ValueError(f'duplicate identity: {k}')
        d[k] = r
    return d


def archive_extensions(archive, entries, out):
    """Use exactly the extension from the row's byte-matched mounted stage."""
    with archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        banks = {off: stage_tables(data, off) for off in {int(m['archive_offset'], 0) for m in entries.values()}}
        paths = {}
        for blob, m in entries.items():
            off = int(m['archive_offset'], 0)
            ord_ = int(m['ordinal'])
            _, key, start, end = banks[off][0][ord_]
            if key != int(m['key'], 16) or data[start:end] != Path(blob).read_bytes():
                raise ValueError(f'archive/manifest VS identity mismatch: {blob}')
            # After the sgaProg: u64 key, 0x90-byte metadata, sized extension.
            size_at = end + 8 + 0x90
            size, = struct.unpack_from('<I', data, size_at)
            start = size_at + 4
            if start + size > len(data):
                raise ValueError(f'truncated VS extension: {blob}')
            path = out / (Path(blob).stem + '.extension')
            path.write_bytes(data[start:start + size])
            paths[blob] = str(path.resolve())
    return paths


def audit(args):
    exact = unique((r for r in rows(args.evidence) if r['basis'] == 'exact-selection'), PASS)
    if len(exact) != args.expected:
        raise ValueError(f'{len(exact)} exact selections; expected {args.expected}')
    programs = unique(rows(args.inventory), PASS + ('family', 'ordinal'))
    manifest = unique(rows(args.manifest), ('key', 'family', 'ordinal'))
    report = unique(rows(args.report), ('key', 'stage', 'ordinal'))
    args.out.mkdir(parents=True, exist_ok=True)
    pairs, metadata, vertices = [], {}, {}
    for i, (p, r) in enumerate(exact.items(), 1):
        idx = str(i)
        pair = dict(id=idx, vs='', vs_blob='', ps='', ps_blob='')
        status = []
        families = set()
        for entry in r['stages'].split(','):
            family, ordinal = entry.split(':')
            tag = {'0': 'VS', '1': 'PS', '5': 'CS'}[family]
            if family in families:
                raise ValueError(f'multiple {tag} in {p}')
            families.add(family)
            inv = programs[p + (family, ordinal)]
            m = manifest[identity(inv, ('key', 'family', 'ordinal'))]
            if identity(inv, ('code_len', 'code_fnv')) != identity(m, ('code_len', 'code_fnv')):
                raise ValueError(f'code identity mismatch for {p}: {entry}')
            lower = report[(inv['key'], tag, ordinal)]
            if lower['archive_offset'] != m['archive_offset'] or lower['code_len'] not in {m['code_len'], '0'}:
                raise ValueError(f'lower-report identity mismatch for {p}: {entry}')
            status.append(f'{tag}:{ordinal}={lower["lower"]}/{lower["spirv_val"]}' +
                          (f' ({lower["first_gap"]})' if lower['lower'] != 'pass' else ''))
            if family != '5':
                slot = tag.lower()
                pair[slot] = ordinal
                pair[slot + '_blob'] = str((args.manifest.parent / m['blob']).resolve())
                if family == '0':
                    vertices[pair['vs_blob']] = m
        if families not in ({'0', '1'}, {'0'}, {'5'}):
            raise ValueError(f'unsupported stage combination for {p}: {families}')
        paths = {q[-2:] for q in programs if q[:len(PASS)] == p}
        if paths != {tuple(e.split(':')) for e in r['stages'].split(',')}:
            raise ValueError(f'pass stage links disagree for {p}: {paths}')
        pairs.append(pair)
        metadata[idx] = {k: r[k] for k in PASS + ('stages', 'selection')}
        metadata[idx]['baseline_lower_val'] = '; '.join(status)

    extensions = archive_extensions(args.archive, vertices, args.out) if args.archive else {}
    layout_key = ('effect', 'selector', 'variation')
    for p in pairs:
        p['vs_extension'] = extensions.get(p['vs_blob'], '')
        stride, words = AUTHORED.get(identity(metadata[p['id']], layout_key), ('', '')) if args.archive else ('', '')
        p.update(stride=stride, words=words)
    work = args.out / 'pairs.tsv'
    write(work, ('id', 'vs', 'vs_blob', 'ps', 'ps_blob', 'vs_extension', 'stride', 'words'), pairs)
    raw = args.out / 'pair-audit.tsv'
    with raw.open('wb') as f:
        subprocess.run([args.probe, work], stdout=f, check=True)
    audited = unique(rows(raw), ('id',))
    if set(audited) != {(k,) for k in metadata}:
        raise ValueError('probe dropped or added pass rows')
    layout = unique(rows(args.layouts), layout_key)
    merged = []
    used = set()
    for i, meta in metadata.items():
        pair_info = {k: v for k, v in audited[(i,)].items() if k != 'id'}
        if pair_info['emitted_link'] == 'compute-only':
            host = dict(layout_status='compute-only', engine_declaration='-', host_vertex_input='-', layout_evidence='no graphics stages')
        else:
            layout_id = identity(meta, layout_key)
            if layout_id in used:
                raise ValueError(f'layout evidence would be reused ambiguously: {layout_id}')
            used.add(layout_id)
            host = {k: v for k, v in layout[layout_id].items() if k not in layout_key}
            if host['layout_status'] == 'no-vertex-stream' and pair_info['fetch_contract'] != '[]':
                raise ValueError(f'streamless declaration contradicts VS fetches: {layout_id}')
        merged.append({**meta, **pair_info, **host})
    if used != set(layout):
        raise ValueError(f'unused layout receipts: {set(layout) - used}')
    write(args.out / 'menu-pass-contracts.tsv', merged[0].keys(), merged)
    print(f'{len(merged)} exact selections: {dict(Counter(r["emitted_link"] for r in merged))}')
    print(f'Layout evidence: {dict(Counter(r["layout_status"] for r in merged))}')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ('evidence', 'inventory', 'manifest', 'report', 'probe', 'out'):
        p.add_argument('--' + name, required=True, type=Path)
    p.add_argument('--layouts', type=Path, default=Path(__file__).with_name('menu_pass_layouts.tsv'))
    p.add_argument('--archive', type=Path, help='local shaders.rpf for mounted vertex semantic remaps')
    p.add_argument('--expected', default=33, type=int)
    audit(p.parse_args())


if __name__ == '__main__':
    main()
