"""Static source audit only: read original SGA/ELF, check pins; never run title/shaders/tests.
Usage: python audit_reveal_indices.py --stages <original-selected-joins/fresh> --elf <eboot.elf>
No binary is modified or emitted. The proposed adapter remains implementation work.
"""
from pathlib import Path
import argparse
import hashlib
import json
import struct

HERE = Path(__file__).resolve().parent

def sha(data):
    return hashlib.sha256(data).hexdigest()

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--stages', type=Path, required=True)
    p.add_argument('--elf', type=Path, required=True)
    args = p.parse_args()
    census = json.loads((HERE / 'reveal-index-census.json').read_text())
    evidence = json.loads((HERE / 'reveal-source-evidence.json').read_text())
    expected = json.loads((HERE / 'evidence.json').read_text())
    if [s['ordinal'] for s in census['stages']] != list(range(137, 155)):
        raise ValueError('incomplete or duplicated reveal stage census')
    totals = {'stages': 0, 'fetches': 0, 'samples': 0, 'edit_sites': 0, 'indexed_numeric_reads': 0}
    for s in census['stages']:
        blob = (args.stages / f"5-{s['ordinal']}.sga").read_bytes()
        if blob[:8] != b'sgaProg\0':
            raise ValueError('not SGA')
        hl, cl = struct.unpack_from('<II', blob, 8)
        header, code = blob[16:16+hl], blob[16+hl:]
        if len(code) != cl or hl != s['header_len']:
            raise ValueError('SGA section sizes differ')
        pins = expected['stage_identities'][f"5:{s['ordinal']}"]
        for k, data in [('sga_sha256',blob), ('header_sha256',header), ('code_sha256',code)]:
            if sha(data) != pins[k] or sha(data) != s['identity'][k]:
                raise ValueError(f"CS{s['ordinal']} {k} mismatch")
        def check_instruction_pins(node):
            if isinstance(node, dict):
                if 'pc' in node and 'words_le32' in node:
                    at = int(node['pc'], 16)
                    raw = b''.join(struct.pack('<I', int(w, 16)) for w in node['words_le32'])
                    if code[at:at+len(raw)] != raw:
                        raise ValueError(f"CS{s['ordinal']} evidence instruction differs at {node['pc']}")
                for value in node.values():
                    check_instruction_pins(value)
            elif isinstance(node, list):
                for value in node:
                    check_instruction_pins(value)
        check_instruction_pins(s)
        listing = (args.stages / f"5-{s['ordinal']}.isa").read_bytes()
        if sha(listing) != s['isa_sha256']:
            raise ValueError('original ISA listing differs')
        decoded = []
        for line in listing.decode().splitlines():
            parts = line.split()
            if len(parts) < 3:
                continue
            decoded.append((int(parts[1], 16), parts[2]))
            if parts[2] == 's_endpgm':
                break
        actual_branches = {pc for pc, op in decoded if op == 's_branch' or op.startswith('s_cbranch_')}
        if actual_branches != {int(pc, 16) for pc in s['branch_pcs']}:
            raise ValueError('original branch census differs')
        actual_mimg = {pc for pc, op in decoded if op.startswith('image_')}
        if actual_mimg != {int(v['instruction']['pc'], 16) for v in s['mimg_operands']}:
            raise ValueError('original MIMG census differs')
        patched = bytearray(code)
        covered = set()
        for pc, edit in s['proposed_edits'].items():
            at = int(pc, 16)
            before = b''.join(struct.pack('<I',int(w,16)) for w in edit['before_words_le32'])
            after = b''.join(struct.pack('<I',int(w,16)) for w in edit['after_words_le32'])
            span = set(range(at, at+len(before)))
            if len(before) != len(after) or span & covered or code[at:at+len(before)] != before:
                raise ValueError(f"CS{s['ordinal']} invalid edit at {pc}")
            covered |= span
            patched[at:at+len(before)] = after
            totals['edit_sites'] += 1
        if sha(patched) != s['proposed_patched_code_sha256']:
            raise ValueError('proposed adapter fingerprint differs')
        for pc in s['branch_pcs']:
            at = int(pc,16)
            if any(x in covered for x in range(at,at+4)):
                raise ValueError('adapter edits source control flow')
        for path in s['dynamic_image_paths']:
            totals['fetches'] += 1
            totals['samples'] += len(path['samples'])
            for sample in path['samples']:
                at = int(sample['pc'],16)
                width = 4 * len(sample['words_le32'])
                if any(x in covered for x in range(at,at+width)):
                    raise ValueError('adapter edits source sample')
        totals['indexed_numeric_reads'] += len(s['other_smem_register_offset_paths'])
        totals['stages'] += 1
    producer = evidence['content_stage']
    blob = (args.stages / '5-280.sga').read_bytes()
    hl, cl = struct.unpack_from('<II', blob, 8)
    code = blob[16+hl:]
    for key, raw in [('sga_sha256',blob), ('header_sha256',blob[16:16+hl]), ('code_sha256',code)]:
        if sha(raw) != producer['identity'][key]:
            raise ValueError('CS280 content producer pin differs')
    at = int(producer['descriptor_load_pc'], 16)
    if struct.unpack_from('<II', code, at) != (0xF40C0201, 0xFA000130):
        raise ValueError('CS280 source descriptor load differs')
    for pc in producer['stores']:
        w0,w1 = struct.unpack_from('<II', code, int(pc,16))
        if w0 != 0xF0200108 or ((w1 >> 16) & 31) != 2:
            raise ValueError('CS280 content store is not x channel through s8')
    from elftools.elf.elffile import ELFFile
    with args.elf.open('rb') as f:
        elf = ELFFile(f)
        for pin in evidence['elf_regions']:
            start,end = int(pin['start'],16),int(pin['end'],16)
            seg = next(s for s in elf.iter_segments() if s['p_type']=='PT_LOAD'
                       and s['p_vaddr']<=start and end<=s['p_vaddr']+s['p_filesz'])
            offset = seg['p_offset']+start-seg['p_vaddr']
            f.seek(offset)
            if sha(f.read(end-start)) != pin['sha256'] or offset != pin['file_offset']:
                raise ValueError('original ELF span differs: '+pin['role'])
    if totals != census['audit_totals']:
        raise ValueError(f'census totals differ: {totals}')
    print(json.dumps({'static_source_audit':'pass', **totals,
        'elf_regions':len(evidence['elf_regions']), 'content_stage':280,
        'content_stores':len(producer['stores']), 'direct_path':'USER[2]+0x10100',
        'lowering_executed':False,
        'tests_executed':False, 'gpu_executed':False, 'title_executed':False},indent=2))

if __name__ == '__main__':
    main()
