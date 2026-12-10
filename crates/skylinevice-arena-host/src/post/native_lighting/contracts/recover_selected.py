"""Read-only ELF/FXDB selected lighting evidence. Never executes shaders/title/tests.
Raw inputs and ISA listings stay below --out (this worktree's target). Derived
TSVs/receipt go beside this script with --publish. Requires capstone, pyelftools.
"""
from __future__ import annotations
import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'tools/census/r30_w4_programs.py').exists())
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/census')]
from dump_path import map_readonly
from r30_w4_programs import Cursor, parse, fnv

EFFECTS = ('deferred_lighting', 'deferred_tiled', 'cascadeshadows_classify',
           'cascadeshadows_processing', 'cascadeshadows_rendering')
SEMANTICS = {0x738C9838: 'light_records', 0x4A536606: 'depth_bins',
             0xD539CE53: 'indirect_arguments', 0x7BBDA276: 'classification_list'}
REGIONS = {'sort': (0x062FBA30, 0x062FCD7A),
           'median3': (0x062FD320, 0x062FD7F6),
           'adjust_heap': (0x062FD800, 0x062FDBA8),
           'gather': (0x062F6D30, 0x062F72D7),
           'packer': (0x00C90510, 0x00C933B6),
           'classifier_constructor': (0x02996430, 0x02996ADE),
           'reveal': (0x0643D350, 0x0643D6FF),
           'async_finalize': (0x036BA9B9, 0x036BAFB2),
           'rt_directional_init': (0x0299DE70, 0x0299E213)}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def tsv(path, fields, rows):
    with path.open('w', newline='', encoding='utf-8') as f:
        w = csv.DictWriter(f, fieldnames=fields, delimiter='\t', lineterminator='\n')
        w.writeheader()
        w.writerows(rows)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--archive', type=Path, required=True)
    ap.add_argument('--elf', type=Path, required=True)
    ap.add_argument('--reflection', type=Path, required=True)
    ap.add_argument('--disasm', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--publish', action='store_true')
    args = ap.parse_args()
    out = args.out.resolve()
    if not out.is_relative_to((ROOT / 'target').resolve()):
        ap.error('--out must be below private worktree target')
    out.mkdir(parents=True, exist_ok=True)
    pub = Path(__file__).resolve().parent if args.publish else out
    from capstone import Cs, CS_ARCH_X86, CS_MODE_64
    from elftools.elf.elffile import ELFFile
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    receipt = {'baseline': '7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542',
               'tests_run': False, 'gpu_run': False, 'title_run': False,
               'elf': str(args.elf), 'elf_regions': {},
               'reflection_sha256': sha(args.reflection.read_bytes()),
               'reflection_is_preexisting_offline_report': True}
    branches = []
    with args.elf.open('rb') as f:
        elf = ELFFile(f)
        for name, (start, end) in REGIONS.items():
            segment = next(s for s in elf.iter_segments()
                           if s['p_vaddr'] <= start and end <= s['p_vaddr'] + s['p_filesz'])
            offset = segment['p_offset'] + start - segment['p_vaddr']
            f.seek(offset)
            data = f.read(end - start)
            ins = list(md.disasm(data, start))
            (out / (name + '.asm')).write_text('\n'.join(
                f'{i.address:08X} {i.bytes.hex()} {i.mnemonic} {i.op_str}' for i in ins) + '\n')
            receipt['elf_regions'][name] = {'start': f'{start:08X}', 'end': f'{end:08X}',
                'file_offset': offset, 'sha256': sha(data), 'instructions': len(ins)}
            if name in ('sort', 'median3', 'adjust_heap'):
                for k, i in enumerate(ins):
                    if i.mnemonic == 'vucomiss':
                        j = ins[k + 1]
                        assert j.mnemonic in ('ja', 'jbe')
                        branches.append(dict(function=name, compare=f'{i.address:08X}',
                            operands=i.op_str, branch=f'{j.address:08X}', condition=j.mnemonic,
                            target=j.op_str, equal_taken=j.mnemonic == 'jbe',
                            unordered_taken=j.mnemonic == 'jbe'))
    tsv(pub / 'sort-branches.tsv', list(branches[0]), branches)
    # Full ELF identity: stream, not one large read.
    h = hashlib.sha256()
    with args.elf.open('rb') as f:
        for block in iter(lambda: f.read(1024 * 1024), b''):
            h.update(block)
    receipt['elf_sha256'] = h.hexdigest()
    stages = {}
    effects = {}
    dependent_effects = {}
    outside = []
    with map_readonly(args.archive) as data:
        inv = parse(data, 0x40000, dict.fromkeys(EFFECTS))
        rt_inv = parse(data, 0x40000, {'rtdirectionalshadows': {'RTDistantShadow'},
                                     'rtdirectionalshadows_bvh8': {'RTDistantShadow'}})
        r = Cursor(data, 0x40000)
        assert r.get(4) == b'SGD5'
        r.get(8)
        shared = [r.sized() for _ in range(r.u32())]
        shared_by_key = {int.from_bytes(s[16:20], 'little'): s for s in shared}
        r.sized()
        for fam in range(6):
            for ordinal in range(r.u32()):
                name = r.name()
                r.get(1)
                n = r.u32()
                start = r.at
                r.at += n
                r.get(8)
                metadata = r.get(0x90)
                r.sized()
                stages[fam, ordinal] = (name, start, n, metadata)
        for _ in range(r.u32()):
            name = r.name()
            r.u32()
            refs = [tuple(x[0] for x in struct.iter_unpack('<I', r.array(4))) for _ in range(6)]
            r.get(0x50)
            for stride in (0x10, 0x18, 0x44, 0x24):
                r.array(stride)
            r.array(4)
            passes = r.array(24)
            r.array(4)
            n = r.u32()
            if n != 0x80000000:
                r.get(n)
            r.sized()
            r.sized()
            sides = []
            for _ in range(r.u32() & 0xFFFFFF):
                n = r.u32()
                side = r.get(4 if n == 0x80000000 else n)
                sides.append(shared_by_key[int.from_bytes(side, 'little')] if len(side) == 4 else side)
            r.sized()
            declared = set()
            for side in sides:
                at = 24
                for count in (side[10], side[11], side[12], side[13], side[15]):
                    for _ in range(count):
                        sem = int.from_bytes(side[at:at+4], 'little')
                        at += 8
                        if sem in SEMANTICS:
                            declared.add(f'{sem:08X}')
            if name in EFFECTS:
                effects[name] = (refs, passes, sides)
            elif name in ('rtdirectionalshadows', 'rtdirectionalshadows_bvh8'):
                dependent_effects[name] = (refs, passes, sides)
            if name not in EFFECTS and declared:
                outside.append({'effect': name, 'declarations': ','.join(sorted(declared)),
                                'claim': 'outside selected five-effect load-liveness census'})
        rows = []
        blobs = {}
        fields = 'effect effect_ordinal technique selector variation pass family ordinal program key header_fnv code_fnv code_len local'.split()
        for values in inv:
            row = dict(zip(fields, map(str, values)))
            rows.append(row)
            key = int(row['family']), int(row['ordinal'])
            if key not in blobs:
                _, start, n, _ = stages[key]
                blob = data[start:start+n]
                assert blob[:8] == b'sgaProg\0'
                hl, cl = struct.unpack_from('<II', blob, 8)
                assert fnv(blob[16+hl:]) == row['code_fnv']
                assert len(blob) == 16 + hl + cl
                dest = out / f'{key[0]}-{key[1]}.sga'
                dest.write_bytes(blob)
                blobs[key] = {'sga_sha256': sha(blob), 'header_sha256': sha(blob[16:16+hl]),
                              'code_sha256': sha(blob[16+hl:]), 'archive_offset': start,
                              'code_len': cl, 'code_fnv': row['code_fnv']}
        rt_rows = [dict(zip(fields, map(str, values))) for values in rt_inv if values[4] in (4,5)]
        rt_blobs = {}
        rt_routes = []
        for row in rt_rows:
            fam, ordinal = int(row['family']), int(row['ordinal'])
            _, start, n, metadata = stages[fam, ordinal]
            blob = data[start:start+n]
            hl, cl = struct.unpack_from('<II', blob, 8)
            assert fnv(blob[16+hl:]) == row['code_fnv']
            (out / f'{fam}-{ordinal}.sga').write_bytes(blob)
            rt_blobs[str(ordinal)] = {'sga_sha256':sha(blob), 'header_sha256':sha(blob[16:16+hl]),
                'code_sha256':sha(blob[16+hl:]), 'archive_offset':start, 'code_len':cl}
            user = 2 if int.from_bytes(metadata[8:16], 'little') >> 62 else 0
            for table, selector in enumerate(metadata[0x58:0x5C]):
                if selector == 255:
                    continue
                side = dependent_effects[row['effect']][2][selector]
                at = 24
                for kind, count in zip('ABCDF', (side[10],side[11],side[12],side[13],side[15])):
                    for _ in range(count):
                        entry = side[at:at+8]
                        at += 8
                        offset = (int.from_bytes(entry[6:8],'little') & 0x3FF) * 8
                        rt_routes.append(dict(effect=row['effect'], variation=row['variation'], stage=ordinal,
                            table=table, kind=kind, semantic=f'{int.from_bytes(entry[:4],"little"):08X}',
                            path=f'USER[{user}]+{offset:#x}', claim='declaration; see exact original ISA loads'))
                user += 2
    tsv(pub / 'async-finalize-inventory.tsv', fields, rt_rows)
    tsv(pub / 'async-finalize-routes.tsv', list(rt_routes[0]), rt_routes)
    receipt['async_finalize_stage_identities'] = rt_blobs
    for ordinal in rt_blobs:
        result = subprocess.run([str(args.disasm), str(out / f'5-{ordinal}.sga')],
                                capture_output=True, text=True, check=True)
        (out / f'5-{ordinal}.isa').write_text(result.stdout)
    tsv(pub / 'inventory.tsv', fields, rows)
    tsv(pub / 'outside-selected.tsv', ['effect', 'declarations', 'claim'], outside)
    report = list(csv.DictReader(args.reflection.open(encoding='utf-8'), delimiter='\t'))
    reflected = {(r['effect'], r['stage'], r['ordinal']): r for r in report}
    routes = []
    for row in rows:
        effect, fam, ordinal = row['effect'], int(row['family']), int(row['ordinal'])
        refs, passes, sides = effects[effect]
        if fam == 5:
            flag = int.from_bytes(stages[fam, ordinal][3][8:16], 'little')
            selectors = stages[fam, ordinal][3][0x58:0x5C]
        else:
            p = passes[int(row['pass'])*24:(int(row['pass'])+1)*24]
            flag = 0
            for family in range(5):
                if p[family]:
                    flag |= int.from_bytes(stages[family, refs[family][p[family]-1]][3][8:16], 'little')
            selectors = p[18:22]
        user = 2 if flag >> 62 else 0
        lower = reflected[effect, {0:'VS', 1:'PS', 5:'CS'}[fam], str(ordinal)]
        assert lower['key'] == row['key'] and lower['code_len'] == row['code_len']
        prior_blob = args.reflection.parent / 'in' / f'40000-{fam}-{ordinal}-{row["key"]}.sga'
        assert sha(prior_blob.read_bytes()) == blobs[fam, ordinal]['sga_sha256'], prior_blob
        for table, selector in enumerate(selectors):
            if selector == 255:
                continue
            side = sides[selector]
            at = 24
            for kind, count in zip('ABCDF', (side[10], side[11], side[12], side[13], side[15])):
                for _ in range(count):
                    e = side[at:at+8]
                    at += 8
                    sem = int.from_bytes(e[:4], 'little')
                    offset = (int.from_bytes(e[6:8], 'little') & 0x3FF) * 8
                    path = f'USER[{user}]+{offset:#x}'
                    loaded = bool(re.search(re.escape(':'+path) + r'(?=[:,\]])', lower['reflection']))
                    routes.append(dict(effect=effect, technique=row['technique'], variation=row['variation'],
                        family=fam, ordinal=ordinal, table=table, kind=kind, semantic=f'{sem:08X}',
                        role=SEMANTICS.get(sem, ''), path=path, reflected_descriptor=loaded,
                        lower=lower['lower']))
            user += 2
    tsv(pub / 'semantic-routes.tsv', list(routes[0]), routes)
    # Tool output is for local analysis only. Full disassembly is not published.
    for (fam, ordinal), blob in sorted(blobs.items()):
        if not (fam == 5 and 137 <= ordinal <= 154) and (fam, ordinal) not in {
            (1,343),(1,344),(5,121),(5,122),(5,123),(5,124),(5,125),(5,126),(5,127),(5,273)
        }:
            continue
        result = subprocess.run([str(args.disasm), str(out / f'{fam}-{ordinal}.sga')],
                                capture_output=True, text=True, check=True)
        (out / f'{fam}-{ordinal}.isa').write_text(result.stdout)
    light_loads = []
    # These are manually traced descriptor live intervals, not a naive register
    # grep across a whole function: PS344 reuses s4 for a different descriptor.
    for fam, ordinal, descriptor, stop in ((1,344,4,0x1028),(5,124,56,0x23FC),(5,273,24,0x100)):
        lines = (out / f'{fam}-{ordinal}.isa').read_text().splitlines()
        for line in lines:
            parts = line.split()
            pc = int(parts[1], 16)
            if pc >= stop or not parts[2].startswith('buffer_load_'):
                continue
            if f'sr[{descriptor},{descriptor+1},{descriptor+2},{descriptor+3},' not in line:
                continue
            w0, w1 = int(parts[3], 16), int(parts[4], 16)
            op = parts[2]
            width = {'buffer_load_dword':4,'buffer_load_dwordx2':8,
                     'buffer_load_dwordx3':12,'buffer_load_dwordx4':16}[op]
            light_loads.append(dict(family=fam, ordinal=ordinal, pc=f'{pc:05X}', operation=op,
                source='C036AA8', field_offset=f'0x{w0 & 0xFFF:x}', bytes=width,
                vaddr=w1 & 0xFF, vdata=(w1 >> 8) & 0xFF,
                indexed=bool(w0 & 0x2000), vector_offset=bool(w0 & 0x1000),
                extra_offset='32 * plane' if fam == 1 and pc == 0x1020 else '0'))
    assert len(light_loads) == 18
    tsv(pub / 'light-loads.tsv', list(light_loads[0]), light_loads)
    reveal = []
    for ordinal in range(137,155):
        lines = (out / f'5-{ordinal}.isa').read_text().splitlines()
        aliases = [l for l in lines if 's_load_dwordx16' in l and 's[2], off 0x640 ' in l]
        assert len(aliases) == 1
        pc = int(aliases[0].split()[1],16)
        stores = [l for l in lines if int(l.split()[1],16) > pc and 'image_store' in l]
        expected = 4 if ordinal in (139,140,142,148,149,151) else 2
        assert len(stores) == expected
        stage = next(r for r in rows if r['family'] == '5' and int(r['ordinal']) == ordinal)
        reflection = reflected['cascadeshadows_rendering','CS',str(ordinal)]['reflection']
        reveal.append(dict(variation=ordinal-137, stage=ordinal, local=stage['local'],
            outputs_load_pc=f'{pc:05X}',
            outputs_first_register=aliases[0].split('s_load_dwordx16')[1].strip().split(',')[0],
            image_store_pcs=','.join(l.split()[1] for l in stores),
            classification_list_store_pcs=','.join(l.split()[1] for l in lines if 'buffer_store_format' in l),
            CPU_quad_payload_live='USER[4]+0x30' in reflection, code_fnv=stage['code_fnv']))
    tsv(pub / 'reveal-storage.tsv', list(reveal[0]), reveal)
    # All preexisting reflected bindings are preserved, not reclassified as parity proof.
    keep = [r for r in report if (r['effect'], r['stage'], r['ordinal']) in reflected]
    tsv(pub / 'selected-reflection.tsv', list(keep[0]), keep)
    receipt.update(archive=str(args.archive), archive_bytes=args.archive.stat().st_size,
        archive_member_offset='0x40000',
        selected_fx_metadata_sha256={name: sha(b''.join(struct.pack('<I', x) for family in refs for x in family)
            + passes + b''.join(sides)) for name, (refs, passes, sides) in effects.items()},
        prior_extracted_blobs_equal_fresh_sha256=True,
        stage_identities={f'{a}:{b}': v for (a,b),v in sorted(blobs.items())},
        pass_stage_links=len(rows), unique_stages=len(blobs), semantic_routes=len(routes),
        bounded_light_bin_routes=sum(r['role'] in ('light_records','depth_bins') for r in routes),
        bounded_live_light_bin_routes=sum(r['role'] in ('light_records','depth_bins') and r['reflected_descriptor'] for r in routes),
        outside_selected_effects=len(outside), sort_float_branch_sites=len(branches),
        tools={'capstone': __import__('capstone').__version__, 'disasm': str(args.disasm)},
        scope='Original base FXDB member; selected five effects. Outside declarations are not liveness.')
    (pub / 'evidence.json').write_text(json.dumps(receipt, indent=2) + '\n')
    print(json.dumps({k:v for k,v in receipt.items() if k not in ('stage_identities','elf_regions')}, indent=2))


if __name__ == '__main__':
    main()
