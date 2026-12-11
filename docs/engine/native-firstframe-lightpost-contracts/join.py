"""Join static contract shards, preserving the fixed 14-column schema.
Documentation/data validation only. Does not build, test, boot or query a DB.
Run from any directory with Python 3; writes only next to this file.
"""
from __future__ import annotations

import csv
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
RUNTIME = '984c0e8f78ff0eeee53e8c3c8bb4a8d0b4e19aa2'
REPORT = '38c22329403a4bb743425815d5c5bee0ede1e1bf'
FIELDS = 'func end name module layer operation engine_inputs console_outputs callers_up engine_producer coverage_today native_plan confidence evidence'.split()
LAYERS = {'sdk', 'ctx', 'resource', 'pass', 'frame', 'other'}


def load(name):
    with (HERE / name).open(encoding='utf-8-sig', newline='') as stream:
        raw = list(csv.reader(stream, delimiter='\t'))
    assert raw and raw[0] == FIELDS, (name, raw[0])
    for number, row in enumerate(raw[1:], 2):
        assert len(row) == len(FIELDS), (name, number, len(row))
    return [dict(zip(FIELDS, row)) for row in raw[1:]]


def dump_tsv(name, fields, rows):
    with (HERE / name).open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)


def blob(path, revision=RUNTIME):
    return subprocess.check_output(['git', 'show', f'{revision}:{path}'], cwd=REPO)


def main():
    selected = []
    selection = {}
    def add(name, indexes=None):
        rows = load(name)
        indexes = list(range(len(rows))) if indexes is None else list(indexes)
        selection[name] = indexes
        for index in indexes:
            row = rows[index].copy()
            row['evidence'] = f'shard={name}:{index + 2}; R={RUNTIME}; ' + row['evidence']
            selected.append(row)

    # Worklist ELF correction supersedes the first six lighting-joins rows.
    add('lighting-worklist-cut.tsv')
    add('lighting-joins.tsv', [i for i in range(6, 23) if i != 9])  # stale proxy packing superseded by ELF row
    add('shadows.tsv')
    # Original pass inventory remains useful, but output attribution is corrected.
    post = load('post.tsv')
    for index in range(28):
        row = post[index].copy()
        if index == 2:
            row['engine_inputs'] = row['engine_inputs'].replace('(r350a sampled 0 x8 = SR off)', '(r350a loading-only 0; first-world selection UNKNOWN)')
        if index == 11:
            row['engine_inputs'] = 'ScreenTrail BF0F060; EntityMask B3CEDC8; override iff E3BDD41==0 and B3D2128!=0, then read B3D2130; relevant owner branches test unsigned mode>=2, not equality; stock selector separate from native mode5-to6 policy'
        if index == 12:
            row['console_outputs'] = '56 initialized bytes in a 64-byte caller record; copy seven owner qwords to scene tuple rsp+2E0..310; final eight bytes not initialized by this copy'
            row['native_plan'] = 'Use temporal-detail.md owner bank and branches; publish leased seven-reference tuple, not eight invented references'
        if index in (15, 19, 24, 26):
            row['console_outputs'] = 'Branch-specific working/output tuple writes; do not infer common target from RefuseOutput policy. See post-joins.md, output-handoff.md and README.'
            row['native_plan'] = 'Implement selected pass shader/resource and CPU publication contract; carry explicit scene/output tuple permutations; preserve required refusal until actual writes and next consumers are proved'
        row['evidence'] = f'shard=post.tsv:{index + 2}; R={RUNTIME}; corrected by post-joins/output-handoff/temporal-detail; ' + row['evidence']
        selected.append(row)
    selection['post.tsv'] = list(range(28))
    add('post-joins.tsv', [0, 1, 2, 3, 5, 6, 7, 8])
    add('temporal-detail.tsv')
    add('output-handoff.tsv')
    for row in selected:
        if 'CallbackSourceWritersNoSecondary' in row['name']:
            row['console_outputs'] = 'Direct callback clear/UI writers established; indirect helper side effects not exhaustively audited'
        if 'PostSelectedOutputDescriptorIndexUpload' in row['name']:
            row['native_plan'] = 'Resolve the consumer semantic resource identity and lease; do not publish a PS5 descriptor index or infer an image write'
        assert row['layer'] in LAYERS, row
        assert all('\n' not in row[f] and '\t' not in row[f] for f in FIELDS), row
    # Table rows are per step, so repeated function VAs are intentional.
    dump_tsv('contracts.tsv', FIELDS, selected)

    # One queue per VA. Existing meaningful names are preserved by the canonical writer.
    names = {}
    for filename in ['lighting-names.tsv', 'shadows-names.tsv', 'post-names.tsv']:
        with (HERE / filename).open(encoding='utf-8-sig', newline='') as stream:
            reader = csv.DictReader(stream, delimiter='\t')
            assert reader.fieldnames == ['va', 'name', 'kind', 'comment']
            for row in reader:
                assert re.fullmatch(r'[0-9A-Fa-f]{8,16}', row['va']), row
                va = int(row['va'], 16)
                if va in names:
                    old = names[va]
                    if row['name'] != old['name']:
                        old['comment'] += f" | alternative {row['name']} ({row['kind']})"
                    old['comment'] += ' | ' + row['comment']
                else:
                    names[va] = row
    names[0x062FBA30] = {
        'va': '062FBA30', 'name': 'BuildDeferredTiledCpuWorkLists', 'kind': 'function',
        'comment': 'Preserve existing name; correction: sorts prebuilt 32-byte entries and folds z+r maximum; inline 062F6D30 owns collect/sort/post-sort. Comparator z-r differs from maximum. See lighting-worklist-cut.md; no semantic rename from old inferred label alone.'
    }
    for va, name, comment in [
        (0x062F7CA8, 'DeferredTiledDepthBinsCopySize1002', 'ELF immediate store 0x1002 for depth-bin+f16 footer copy to D6FF2E8; not count*512 light records; next copy call 062F7CCF. Preserve prior meaningful name if any.'),
        (0x062F79A3, 'DeferredTiledMappedLightRecordCopy', 'ELF copy exactly 0x200 bytes from emitter scratch to current D6FF2F0 mapping+512*ordinal; distinct from depth-bin transfer. Preserve prior meaningful name if any.'),
    ]:
        names[va] = {'va': f'{va:08X}', 'name': name, 'kind': 'code', 'comment': comment}
    for row in names.values():
        row['comment'] = 'Single-writer queue only; verify ELF identity/bytes and preserve meaningful names; ' + row['comment']
    dump_tsv('names-queue.tsv', ['va', 'name', 'kind', 'comment'], [names[k] for k in sorted(names)])

    local_inputs = []
    evidence_text = '\n'.join(p.read_text(encoding='utf-8') for p in HERE.glob('*.md'))
    # Pin every explicitly mentioned decompile if present. No source payload is copied.
    addrs = sorted(set(re.findall(r'(?<![0-9A-Fa-f])([0-9A-F]{8})(?:\.c|:)', evidence_text)))
    for addr in addrs:
        path = Path('D:/SkylineVice/target/pseudoc') / addr[:2] / (addr + '.c')
        if path.is_file():
            data = path.read_bytes()
            local_inputs.append({'path': str(path), 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()})
    for path in [Path('D:/SkylineVice/target/wk-spec-S5/post_dis.txt'), Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')]:
        if path.is_file():
            digest = hashlib.sha256()
            with path.open('rb') as stream:
                for chunk in iter(lambda: stream.read(1024 * 1024), b''):
                    digest.update(chunk)
            local_inputs.append({'path': str(path), 'bytes': path.stat().st_size, 'sha256': digest.hexdigest()})
    runtime_paths = [
        'crates/skylinevice-arena-host/src/post/native_lighting/' + f + '.rs' for f in ['passes','select','title','decl']
    ] + [
        'crates/skylinevice-arena-host/src/post/native_post/' + f + '.rs' for f in ['chain','table','temporal']
    ] + ['crates/skylinevice-arena-host/src/post/startup_deferred_tiled_vk.rs', 'crates/skylinevice-arena-host/src/post/startup_composition.rs', 'crates/sv-vkcore/src/vk_formats.rs', 'crates/skylinevice-arena-host/src/startup_output.rs', 'crates/skylinevice-arena-host/src/abi/startup_arena_regular_composition.rs']
    git_inputs = []
    for path in runtime_paths:
        data = blob(path)
        git_inputs.append({'revision': RUNTIME, 'path': path, 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()})
    for suffix in ['S5/passlist_mainview_0369E590.tsv', 'S5/passlist_post_03837D00.tsv', 'S6b/spec.md']:
        path = 'docs/engine/native-renderer-spec/' + suffix
        data = blob(path, REPORT)
        git_inputs.append({'revision': REPORT, 'path': path, 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()})
    evidence = {'runtime_revision': RUNTIME, 'report_revision': REPORT, 'local_inputs': local_inputs, 'git_inputs': git_inputs, 'payloads_copied': False}
    (HERE / 'evidence.json').write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')
    shards = {}
    for path in HERE.glob('*.tsv'):
        if path.name in ('contracts.tsv', 'names-queue.tsv') or path.name.endswith('-names.tsv'):
            continue
        rows = load(path.name)
        shards[path.name] = len(rows)
    result = {
        'scope': 'static documentation and schema validation, not software tests',
        'contract_rows': len(selected), 'columns': len(FIELDS), 'layers': sorted({r['layer'] for r in selected}),
        'unique_name_addresses': len(names), 'shard_rows': shards, 'selected_shard_indexes_zero_based': selection,
        'post_inventory_corrected_rows': [2,11,12,15,19,24,26],
        'runtime_revision': RUNTIME, 'report_revision': REPORT,
        'builds_run': False, 'tests_run': False, 'gpu_run': False, 'title_boot': False, 'ida_modified': False,
        'first_world_gates_witnessed': False, 'full_shader_contract_closed': False,
        'remaining_static_frontiers': ['selected light shader lane/resource ABI', 'shadow indirect producer and storage consumers', 'post indirect tuple/attachment branches', 'history rotation call and exposure feedback lifecycle'],
    }
    (HERE / 'validation.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
