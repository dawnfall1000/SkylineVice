"""Read-only ELF/pseudo-C extraction for the continued constructor prerequisite.

This is evidence collection, not a title/runtime test. Writes only the explicitly
selected output. Spans are evidence fingerprints, NOT authorized patch windows.
"""
from pathlib import Path
import argparse
import bisect
import csv
import hashlib
import importlib.util
import json
import re
import struct

SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
SPANS = {
    'deletion_reader_writer': [
        (0x06274260, 0x062742DD), (0x011BC2B0, 0x011BC331),
        (0x08BD486D, 0x08BD49A0), (0x053D0287, 0x053D02A3),
        (0x01BD8663, 0x01BD8678), (0x0604A194, 0x0604A1B7),
        (0x042E0166, 0x042E0188), (0x042E8AFD, 0x042E8B28),
        (0x042EE041, 0x042EE06C), (0x06A6E562, 0x06A6E58C),
        (0x06A6E62E, 0x06A6E635), (0x0071BFD6, 0x0071C004),
        (0x028A8F18, 0x028A8F2C), (0x01848F43, 0x01848F86),
    ],
    'type30_writer_resource': [
        (0x06738BD0, 0x06738BD9), (0x00CCB442, 0x00CCB480),
        (0x00CCB4B9, 0x00CCB4F6), (0x00CCE9C9, 0x00CCE9F2),
        (0x0650A36A, 0x0650A441), (0x0382848B, 0x0382849C),
        (0x014C9A5A, 0x014C9A79), (0x064DA4E5, 0x064DA4F0),
        (0x0699E9E3, 0x0699EA66), (0x0699E909, 0x0699E946),
    ],
    'profile_publication': [
        (0x00329E30, 0x00329E94), (0x0032AC35, 0x0032ACA5),
        (0x0851FCC0, 0x0851FDDB), (0x06547360, 0x06547385),
        (0x0654D285, 0x0654D2B0), (0x0851BF2E, 0x0851BF68),
        (0x00329E30, 0x00329E3A), (0x0851FDDB, 0x0851FDF6),
        (0x03797D19, 0x03797D51), (0x04246387, 0x042464AA),
    ],
}
SOURCES = '''06274260 06047BC0 06047E50 011BC2B0 011BC160 011BC7B0
08BD4040 053D01E0 053D0300 06A9B270 06A9BDA0 042CE490 06A5C770
00CCB2C0 00CCDFC0 00CCFAC0 00CD1A60 06733030 064D9FF0 03828380
03507B50 0699D430 064D9620 04090E10 00329E30 00329DB0 00329C50
0032AF00 003324B0 0322A1F0 06542BA0 0654D070 08547EE0 03948FC0'''.split()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--source-root', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--hook-plan', type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[3]
    module = repo / 'tools/census/r52_u4/elf.py'
    spec = importlib.util.spec_from_file_location('frontier_elf', module)
    if spec is None or spec.loader is None:
        raise RuntimeError(f'Cannot load ELF helper {module}')
    elf = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(elf)
    if Path(elf.ELF).resolve() != (args.source_root / '_decomp/ps5-retail/eboot.elf').resolve():
        raise ValueError('ELF source does not match the explicit source root')
    digest = hashlib.sha256(elf.m).hexdigest()
    if digest != SHA:
        raise ValueError(f'Unsupported image {digest}; no version translation guessed')
    # This pinned ELF uses sdata4 pcrel FDE starts and datarel search entries.
    # Check the table start against each FDE instead of treating adjacent exports
    # or the next known caller as the missing function's end.
    eh = next(p for p in elf.PH if p[0] == 0x6474E550)
    eh_va, eh_off = eh[3], eh[2]
    if elf.m[eh_off:eh_off+4] != b'\x01\x1b\x03\x3b':
        raise ValueError('Unsupported EH frame header encoding')
    count = struct.unpack_from('<I', elf.m, eh_off+8)[0]
    fdes = {}
    for i in range(count):
        pc, rel = struct.unpack_from('<ii', elf.m, eh_off+12+8*i)
        fde_va = eh_va+rel
        start = eh_va+pc
        begin, size = struct.unpack('<iI', elf.read(fde_va+8, 8))
        if fde_va+8+begin != start:
            raise ValueError(f'FDE/table start mismatch at {start:08X}')
        fdes[start] = start+size
    fde_starts = sorted(fdes)

    def containing(va):
        idx = bisect.bisect_right(fde_starts, va)-1
        if idx >= 0:
            start = fde_starts[idx]
            if va < fdes[start]:
                return start, fdes[start]
        raise ValueError(f'No containing FDE at {va:08X}')

    result = {
        'kind': 'read-only-static-frontier-evidence', 'elf_sha256': digest,
        'runtime_observed': False, 'full_consumer_contract_closed': False,
        'spans': {}, 'source_sha256': {}, 'missing_sources': [],
        'extractor_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
    }
    for group, spans in SPANS.items():
        rows = []
        for a, b in spans:
            start, end = containing(a)
            decoded = elf.dis(start, min(b+16,end)-start)
            aligned = max(i.address for i in decoded if i.address <= a)
            rows.append({'requested_start': f'{a:08X}',
                         'start': f'{aligned:08X}', 'end': f'{b:08X}',
                         'function_start': f'{start:08X}', 'function_end': f'{end:08X}',
                         'bytes': elf.read(aligned,b-aligned).hex(),
                         'instructions': [elf.fmt(i) for i in elf.dis(aligned,b-aligned)]})
        result['spans'][group] = rows
    for va in SOURCES:
        p = args.source_root / f'target/pseudoc/{va[:2]}/{va}.c'
        key = f'pseudoc/{va[:2]}/{va}.c'
        if p.exists():
            result['source_sha256'][key] = hashlib.sha256(p.read_bytes()).hexdigest()
        else:
            result['missing_sources'].append(key)
    sample = args.source_root / 'target/rmap/shader/dec/0851E830.c'
    if sample.exists():
        result['source_sha256']['rmap/shader/dec/0851E830.c'] = hashlib.sha256(sample.read_bytes()).hexdigest()
    # Byte-scan candidates are accepted only at decoded instruction boundaries
    # inside the enclosing exported function range. Failed/unexported functions
    # remain candidates, not claimed authoritative caller coverage.
    exports = sorted((int(p.stem, 16), p) for p in (args.source_root / 'target/pseudoc').glob('*/*.c')
                     if re.fullmatch('[0-9A-Fa-f]{8}', p.stem))
    starts = [a for a, _ in exports]
    edges = []
    for site, is_call in elf.calls_to(0x00329E30):
        row = {'site': f'{site:08X}', 'op': 'call' if is_call else 'jmp', 'state': 'unproved-byte-candidate'}
        idx = bisect.bisect_right(starts, site)-1
        if idx >= 0:
            start, p = exports[idx]
            with p.open(encoding='utf-8', errors='replace') as f:
                header = f.readline()
            match = re.search(r'function ([0-9A-Fa-f]+)\.\.([0-9A-Fa-f]+)', header)
            if match and start <= site < int(match[2],16):
                instructions = elf.dis(start, int(match[2],16)-start)
                ins = next((i for i in instructions if i.address == site), None)
                if ins and ins.mnemonic in ('call','jmp') and ins.op_str.lower() == '0x329e30':
                    row.update(state='decoded-export-boundary', owner=f'{start:08X}', source=str(p.relative_to(args.source_root)))
                    result['source_sha256'][str(p.relative_to(args.source_root))] = hashlib.sha256(p.read_bytes()).hexdigest()
        if row['state'] == 'unproved-byte-candidate':
            # Missing/failed bulk exports: entry identities recovered from original
            # ELF FDEs by the focused RE pass, not guessed adjacent address points.
            start, end = containing(site)
            if start not in (0x063540A0, 0x0637DDB0, 0x063DFB60, 0x064801E0, 0x0650C910):
                raise ValueError(f'Unexpected missing-export registrar owner {start:08X}')
            ins = next((i for i in elf.dis(start, end-start) if i.address == site), None)
            if ins and ins.mnemonic == 'call' and ins.op_str.lower() == '0x329e30':
                row.update(state='decoded-ELF-entry', owner=f'{start:08X}',
                           function_end=f'{end:08X}',
                           proof='linear instruction boundary from checked original ELF FDE entry')
        edges.append(row)
    result['registrar_direct_edges'] = edges
    result['registrar_direct_relocations'] = [f'{a:08X}' for a in elf.BY_ADDEND.get(0x00329E30, [])]
    hook_specs = [
        ('LookupOrRegisterRetailTechniqueGroup','shared-cpu-primitive',0x00329E30,10,
         'one original-body trampoline under the common registry owner; no caller arms'),
        ('BootstrapProfile0','original-call-evidence',0x0851BF33,5,'seed F3136C1C; replay CPU operation at existing native device-success seam'),
        ('BootstrapProfile1','original-call-evidence',0x0851BF41,5,'seed 74CE311E; replay after profile0'),
        ('BootstrapProfile2Draw','original-call-evidence',0x0851BF4F,5,'seed FD37C39E; replay after profile1'),
        ('BootstrapProfile3','original-call-evidence',0x0851BF5D,5,'seed BA24D58E; replay after profile2 and before mode0'),
        ('FxdbEffectProfileSample','source-event-evidence',0x0851FCD6,7,'per-effect event; not a new stock console continuation; native loader callback required'),
        ('BillboardParameterBufferMap','global',0x0D6FF2D8,0,'primary structured-buffer map; synchronized hit/miss and root acquisition'),
        ('BillboardParameterBufferDefault','global',0x0D6FF2C8,0,'default root cell contents, not cell address'),
        ('BillboardParameterBufferSemantic','global',0x0D6FF2D0,0,'u16 semantic; zero disables binding'),
        ('BillboardImageMapCount','global',0x0CC65B38,0,'u32 count; NOT root cell CC65B30'),
        ('BillboardImageMapStorage','global',0x0CC65B40,0,'storage pointer; 0x190-byte groups/0x18-byte entries'),
        ('BillboardImageDefaultRoot','global',0x0CC65B20,0,'second output default root'),
        ('BillboardImageSemantic','global',0x0CC65B58,0,'u16 semantic; independent of primary buffer'),
    ]
    result['hook_requests'] = [dict(name=name,kind=kind,va=f'{va:08X}',
                                    bytes=elf.read(va,n).hex() if n else '',requirement=note)
                               for name,kind,va,n,note in hook_specs]
    result['limits'] = [
        'Whole-instruction span ends are not asserted; fingerprints do not authorize a detour.',
        'Decoded exported direct callers do not prove scheduler ordering or eliminate indirect/unexported callers.',
        'Ordinary CPU writes require a real producer exclusion/publication protocol, not an acquire fence alone.',
    ]
    if args.hook_plan:
        args.hook_plan.parent.mkdir(parents=True, exist_ok=True)
        with args.hook_plan.open('w',encoding='utf-8',newline='') as f:
            writer = csv.DictWriter(f,fieldnames=['name','kind','va','bytes','requirement'],delimiter='\t',lineterminator='\n')
            writer.writeheader()
            writer.writerows(result['hook_requests'])
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps({'spans': sum(map(len,result['spans'].values())),
                      'source_files':len(result['source_sha256']),
                      'registrar_edges':len(edges),
                      'decoded_edges':sum(r['state'].startswith('decoded-') for r in edges),
                      'registrar_owners':len({r['owner'] for r in edges if 'owner' in r}),
                      'unproved_edges':[r for r in edges if not r['state'].startswith('decoded-')],
                      'missing_sources':result['missing_sources']}, indent=2))


if __name__ == '__main__':
    main()
