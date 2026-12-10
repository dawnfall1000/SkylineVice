"""Build the r340 manifest from the scoped evidence queues, using retail ELF PT_LOAD VAs."""
import collections
import csv
import hashlib
import json
from pathlib import Path
import re
import struct

ROOT = Path(__file__).resolve().parents[4]
WORK = ROOT / 'target/wk-ida-r340'
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
DATA = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
assert hashlib.sha256(DATA).hexdigest() == ELF_SHA
phoff, = struct.unpack_from('<Q', DATA, 0x20)
entsize, entries = struct.unpack_from('<HH', DATA, 0x36)
loads = [p for i in range(entries) if (p := struct.unpack_from('<IIQQQQQQ', DATA, phoff+i*entsize))[0] == 1]

def locate(va):
    for _, _, off, base, _, fsz, msz, _ in loads:
        if base <= va < base+msz:
            delta = va-base
            if delta < fsz:
                return {'kind': 'file', 'offset': off+delta, 'avail': fsz-delta}
            return {'kind': 'bss', 'size': min(8, msz-delta)}
    raise ValueError(f'not a PT_LOAD address: {va:08X}')

work_queues = set(ROOT.glob('target/wk-*/ida-queue*.tsv')) | set(ROOT.glob('target/wk-*/*names*.tsv'))
prior = {p.name for p in (ROOT / 'target/ida-queue-applied').rglob('*') if p.is_file()}
inputs, excluded, rejected, rows = {}, {}, [], collections.defaultdict(list)

def source(p):
    return p.relative_to(ROOT).as_posix()

def add(va, name, note, src, priority, expected='', kind=''):
    assert re.fullmatch(r'(?:0x)?[0-9A-Fa-f]{6,8}', va), (va, src)
    va = int(va, 16)
    name = name.strip()
    note = re.sub(r'\s+', ' ', note.strip())
    if va == 0 and kind == 'comment':
        excluded[f'{src}:{va:08X}'] = 'Non-address renderer field-map note; retained in source; not an ELF site.'
        return
    if name in ('-', '(unnamed)'):
        name = ''
    assert not name or re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]*', name), (name, src, hex(va))
    rows[va].append(dict(name=name, comment=note, source=src, priority=priority, expected=expected.strip().lower(), kind=kind))

def table(p, priority):
    src = source(p)
    with p.open(encoding='utf-8-sig', newline='') as f:
        records = list(csv.reader(f, delimiter='\t', quoting=csv.QUOTE_NONE))
    keys = records.pop(0)
    if re.fullmatch(r'(?:0x)?[0-9A-Fa-f]{6,8}', keys[0]):
        records.insert(0, keys)
        keys = ['va', 'name', 'kind', 'comment']
    count = 0
    for raw in records:
        if not raw or not any(raw):
            continue
        assert len(raw) == len(keys), (src, raw)
        r = dict(zip(keys, raw))
        va = next(r[k] for k in ('va','address','ea','elf_va') if k in r)
        if va == 'struct':
            excluded[f'{src}:{r["name"]}'] = 'Layout note, not a VA/name proposal; no type mutation in this batch.'
        else:
            add(va, r['name'], r.get('comment', r.get('repeatable_comment', '')), src, priority,
                r.get('expected_hex',''), r.get('kind',''))
        count += 1
    inputs[src] = count

renderer = ROOT / 'docs/engine/renderer-decomp/names-queue.tsv'
alloc = ROOT / 'target/wk-allocmap/names.tsv'
table(renderer, 20)
table(alloc, 10)
for p in sorted(work_queues - {alloc}):
    local = p.relative_to(ROOT / 'target').as_posix()
    if local.replace('/', '_') in prior or p.name in prior:
        excluded[source(p)] = 'Earlier applied queue receipt'
    elif p.parent.name == 'wk-r108-docs':
        excluded[source(p)] = 'Prior batch output, not a proposal queue'
    else:
        table(p, 30)

# These ledgers have no proposed-name field. Take only explicit named roles at their
# own address, not names of containing functions stamped on interior instruction rows.
ledger_names = {
    'ps5-smh-instance-pool-sites.tsv': {
        '0647E7C0': 'RecreateHairResourceTails', '025242C0': 'WarmRetailSmhDrawRecipeTechniques',
    },
    'ps5-vehicle-2lyr-compute-c25-sites.tsv': {
        '000B55E0': 'RunRetailRegularPostAdmissionOwner', '000AF2A0': 'EmitRetailComputeDispatchStateFlush_AF2A0',
        '000B4DF0': 'DcbIf_PublishTransientConstantRecord', '00090520': 'PublishTransientShaderConstantRecord',
        '00920B80': 'RecordScheduledItemComputeDispatch', '002E08E0': 'EmitRetailComputeDispatchStateFlush_2E08E0',
        '016707F0': 'BindC25TechniqueResourceSlotsForRingIndex',
    },
}
for file, names in ledger_names.items():
    p = ROOT / 'docs/engine' / file
    seen = set()
    for r in csv.DictReader(p.open(encoding='utf-8-sig'), delimiter='\t', quoting=csv.QUOTE_NONE):
        va = r['address']
        if va in names:
            assert r['function'].split()[0] == names[va], r
            add(va, names[va], r['evidence'], source(p), 25, r['bytes'] if re.fullmatch(r'[0-9a-fA-F]+', r['bytes']) else '')
            seen.add(va)
    assert seen == names.keys()
    inputs[source(p)] = len(seen)
for p in (ROOT / 'docs/engine/scaleform-draw-audit').glob('*.tsv'):
    excluded[source(p)] = 'No explicit address/proposed-name columns'

orchestrator = {
    '0004FA10': ('MainHeapSlabClassAllocate', 'main heap slab size-class pop; hazard slots + per-page lock-free free list; docs/engine/ps5-main-heap-slab.md'),
    '00121380': ('MainHeapSlabRetirePage', ''),
    '00121560': ('MainHeapFree', ''),
    '0534ABD0': ('LookupScaleformDynamicTextureProvider', 'registry 0AFA9FB0/0AFA9FB8, entry callback at +0x68'),
    '030260C0': ('RegisterScaleformDynamicTextureProviders', ''),
    '0523EB20': ('ScaleformProviderSceneDepthSampled', '[[0BF1A428]+8]+0x28'),
    '0523EB50': ('ScaleformProviderDeferredTarget9Sampled', '[[0D6FABD8]+8]+0x28'),
    '02F37410': ('ScaleformHalPushUserData', 'DepthOccluded/StencilOccluded/Swatch_/LiveRenderer; HAL vtable 0A3E60E0 +0x1E8'),
    '02F373E0': ('ScaleformHalPopUserData', '+0x1F0'),
    '02F373C0': ('ScaleformUserDataItemEmit', ''),
    '02F37840': ('CreateScaleformDynamicTextureWrapper', ''),
    '00933580': ('BindCpuStructuredBufferCompute', ''),
    '00936560': ('EncodeContextInlineRawBufferDescriptor', ''),
    '002F2630': ('', 'tests [aux+0x11]&2: set = separately allocated record freed via 003A4C90'),
}
for va, (name, note) in orchestrator.items():
    add(va, name, note, 'orchestrator-2026-12-09', 0)
inputs['orchestrator-2026-12-09'] = len(orchestrator)

# Keep the renderer queue's evidence-ranked primary unless a later, more specific
# source wins. Keep the alternatives in the supplied note, not as label candidates.
# Retain known negative evidence in the receipt even for already-rejected r108 rows.
known_bad = {
    (0x011E6BB0, 'BeginRenderPhaseJob'): (0x011F6070, 'Stock frame/phase callbacks call the scope begin separately before the default-state helper; see 011E6B57/011E6B66 and 011ED75F/011ED794.'),
    (0x0A3E5720, 'ScaleformHalFramePendingVtable'): (0x0A3E56C0, 'r108 receipt: later r78-sfhal round 17 tracker vtable'),
    (0x0050A620, 'ScaleformHalFramePendingBeginFrame'): (0x0050A610, 'r108 receipt: later r78-sfhal round 17 tracker slot +18'),
    (0x01A239B0, 'g_uiMaterialEffectIndex'): (0x09EBBF90, 'table reader, not the table'),
    (0x01A24287, 'g_uiMaterialTechniqueKeys'): (0x09EB9368, 'table reader, not the table'),
}
for (va, name), (other, reason) in known_bad.items():
    matching = [r for r in rows[va] if r['name'] == name]
    for r in matching:
        rejected.append([f'{va:08X}', name, f'{other:08X}', r['source'], reason])
        rows[va].remove(r)
inherited = [[f'{va:08X}', name, f'{other:08X}', reason] for (va,name),(other,reason) in known_bad.items()]

manifest = []
for va, group in sorted(rows.items()):
    if not group:
        continue
    row = locate(va)
    wants = {}
    max_bytes = 8
    for r in sorted(group, key=lambda x: x['priority']):
        expected = r['expected']
        if expected:
            assert row['kind'] == 'file' and re.fullmatch(r'(?:[0-9a-f]{2})+', expected), (hex(va), r)
            n = len(expected)//2
            got = DATA[row['offset']:row['offset']+n].hex()
            assert got == expected, (hex(va), r['source'], expected, got)
            max_bytes = max(max_bytes, n)
        name, comment = r['name'], r['comment']
        entry = wants.setdefault((name,comment), dict(name=name,comment=comment,sources=[],only=''))
        if r['source'] not in entry['sources']:
            entry['sources'].append(r['source'])
    if row['kind'] == 'file':
        row['stock'] = DATA[row['offset']:row['offset']+min(max_bytes,row.pop('avail'))].hex()
    else:
        row['stock'] = ''
    manifest.append(dict(row, va=f'{va:08X}', requests=list(wants.values())))

WORK.mkdir(parents=True, exist_ok=True)
result = dict(sha256=ELF_SHA, rows=manifest, inputs=inputs, excluded=excluded, rejected=rejected, inherited_rejections=inherited)
(WORK/'manifest.json').write_text(json.dumps(result, indent=2, ensure_ascii=False)+'\n', encoding='utf-8')
print(f'{sum(inputs.values())} input rows, {len(manifest)} anchored addresses, {len(rejected)} rejected')
print(json.dumps(dict(inputs=inputs, excluded=excluded), indent=2))
