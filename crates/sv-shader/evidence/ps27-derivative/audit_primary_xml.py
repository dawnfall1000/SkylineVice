"""Audit the newer official AMD RDNA2 XML, without compiling or executing shaders.

Download the pinned public archive to target/amd-isa.zip, then run from repo root:
  py -3.12 -B crates/sv-shader/evidence/ps27-derivative/audit_primary_xml.py
Outputs metadata only; no source shader payload or reference content is emitted.
"""
from pathlib import Path
import hashlib
import io
import json
import re
import struct
import subprocess
# Parse only the exact SHA-pinned AMD public XML, checked before ET.fromstring.
# No untrusted/variable XML document is accepted by this evidence collector.
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
ZIP_SHA = '82404f1126761b7877595b622afa7e1f311f2f41e89a3abe9aaf8ad045c082e2'
XML_SHA = 'd671ecbc36543674ab59e9b2feffd56718fd2137e7ad913c314f2e2508b9f4f7'
SOURCE_COMMIT = '676dc2f4e9cc359a54f6fe8b18eb61ace13251d8'
PREFIX = 'crates/sv-shader/evidence/ps27-source-closure/'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git_blob(path):
    return subprocess.check_output(['git', 'show', SOURCE_COMMIT + ':' + PREFIX + path], cwd=ROOT)


archive = (ROOT / 'target/amd-isa.zip').read_bytes()
assert sha(archive) == ZIP_SHA, 'Changed public reference ZIP'
with zipfile.ZipFile(io.BytesIO(archive)) as z:
    data = z.read('amdgpu_isa_rdna2.xml')
assert sha(data) == XML_SHA, 'Changed public RDNA2 reference'
text = data.decode('utf-8')
lines = text.splitlines()
root = ET.fromstring(data)
assert root.findtext('ISA/Architecture/ArchitectureName') == 'AMD RDNA 2'
enc = next(e for e in root.findall('ISA/Encodings/Encoding') if e.findtext('EncodingName') == 'ENC_MIMG')
fields = {f.findtext('FieldName'): f for f in enc.findall('MicrocodeFormat/BitMap/Field')}

# Read the actual pinned archive member directly, without another worktree's outputs.
source_archive = Path('F:/GTAVIPS5/shaders.rpf')
with source_archive.open('rb') as f:
    assert hashlib.file_digest(f, 'sha256').hexdigest() == 'c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788'
    f.seek(0x315cd29)
    blob = f.read(1248)
assert sha(blob) == 'c7b447ee7fea1cd58913b28411364cc12d4a1400398b2afbd8fe2dda8c104e91'
assert blob[:8] == b'sgaProg\0'
header_length, code_length = struct.unpack_from('<II', blob, 8)
header, code = blob[16:16+header_length], blob[16+header_length:]
assert (header_length, code_length, len(code)) == (352, 880, 880)
assert sha(header) == '99db6f837a0d06090917e056fc63981c9d6ec538eb2fbeaeb9cd741bfa167d36'
assert sha(code) == 'ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c'
raw = int.from_bytes(code[0x1d0:0x1d8], 'little')


def field_value(field):
    value, shift = 0, 0
    for rr in sorted(field.findall('BitLayout/Range'), key=lambda r: int(r.get('Order'))):
        width, offset = int(rr.findtext('BitCount')), int(rr.findtext('BitOffset'))
        value |= ((raw >> offset) & ((1 << width) - 1)) << shift
        shift += width
    return value


values = {name: field_value(f) for name, f in fields.items()}
assert values['OP'] == 0xa0
assert values['A16'] == values['D16'] == values['NSA'] == 0
rows = []
for instruction in root.findall('ISA/Instructions/Instruction'):
    for encoding in instruction.findall('InstructionEncodings/InstructionEncoding'):
        if encoding.findtext('EncodingName') == 'ENC_MIMG':
            opcode = encoding.find('Opcode')
            name = instruction.findtext('InstructionName')
            assert opcode is not None and opcode.text is not None and name is not None
            radix = opcode.get('Radix')
            assert radix is not None
            rows.append({'name': name,
                         'opcode': int(opcode.text, int(radix)),
                         'condition': encoding.findtext('EncodingCondition')})
assert len(rows) == 130, 'Reference schema/walk changed'
assert not any(row['opcode'] == 0xa0 for row in rows)
assert not any('IMAGE_SAMPLE_A' in str(row['name']) for row in rows)


def all_mimg_variants(document):
    result = {}
    for encoding_name in ('ENC_MIMG', 'MIMG_NSA1', 'MIMG_NSA2', 'MIMG_NSA3'):
        entries = []
        for instruction in document.findall('ISA/Instructions/Instruction'):
            for encoding in instruction.findall('InstructionEncodings/InstructionEncoding'):
                if encoding.findtext('EncodingName') == encoding_name:
                    opcode = encoding.find('Opcode')
                    assert opcode is not None and opcode.text is not None
                    radix = opcode.get('Radix')
                    assert radix is not None
                    entries.append((instruction.findtext('InstructionName'), int(opcode.text, int(radix))))
        assert not any(op == 0xa0 for _, op in entries)
        assert not any('IMAGE_SAMPLE_A' in str(name) for name, _ in entries)
        result[encoding_name] = {'entries': len(entries), 'opcode_0xa0_entries': 0,
                                 'opcode_0xa2_names': [name for name, op in entries if op == 0xa2]}
    return result


rdna2_variants = all_mimg_variants(root)
with zipfile.ZipFile(io.BytesIO(archive)) as z:
    rdna1_data = z.read('amdgpu_isa_rdna1.xml')
rdna1_sha = 'f60248605e8c4cb9ae29130ce3114142467d953a3f1c57a1b0ca6d8de014e722'
assert sha(rdna1_data) == rdna1_sha
rdna1_root = ET.fromstring(rdna1_data)
assert rdna1_root.findtext('ISA/Architecture/ArchitectureName') == 'AMD RDNA 1'
rdna1_variants = all_mimg_variants(rdna1_root)
assert all(r['entries'] == 130 for r in rdna2_variants.values())
assert all(r['entries'] == 128 for r in rdna1_variants.values())

# Exact source lines for positive references, not an invented span for an absence.
def spans(pattern):
    return [i for i, line in enumerate(lines, 1) if re.search(pattern, line)]


contract_bytes = git_blob('contract.json')
contract = json.loads(contract_bytes)
assert contract['shader_acceptance'] is False
assert contract['stage']['key'] == '734c34ed9656097d'
assert contract['stage']['opcode'] == '0xa0' and contract['stage']['sample_site'] == '0x1d0'
prerequisite_blobs = {p: sha(git_blob(p)) for p in
    ('README.md', 'contract.json', 'selected-producers.tsv', 'source-receipt.json', 'local-reference-receipt.json')}
receipt = {
    'schema': 'skylinevice.ps27-primary-xml-audit.v1',
    'status': 'INCOMPLETE_PRIMARY_PS5_TEXTURE_CONTRACT_REFUSAL_REQUIRED',
    'shader_acceptance': False,
    'public_reference': {
        'publisher_page': 'https://gpuopen.com/machine-readable-isa/',
        'pinned_url': 'https://gpuopen.com/download/AMD_GPU_MR_ISA_XML_2026_08_06.zip',
        'zip_sha256': ZIP_SHA, 'zip_bytes': len(archive),
        'member': 'amdgpu_isa_rdna2.xml', 'member_sha256': XML_SHA,
        'member_bytes': len(data), 'member_lines': len(lines),
        'document_release': root.findtext('Document/ReleaseDate'),
        'schema_version': root.findtext('Document/SchemaVersion'),
        'architecture': root.findtext('ISA/Architecture/ArchitectureName'),
        'base_mimg_entries': len(rows),
        'all_mimg_variants': rdna2_variants,
        'opcode_0xa0_entries': [row for row in rows if row['opcode'] == 0xa0],
        'opcode_0xa2_entries': [row for row in rows if row['opcode'] == 0xa2],
        'scope_limit': 'Public RDNA2, not a PS5 gfx1013 ISA contract. Missing entry is a bounded negative result, not proof of hardware illegality.',
        'positive_spans': {
            'document': '2..8',
            'architecture': '9..13',
            'mimg_field_definitions': '3020..3223',
            'split_opcode_field': '3122..3133',
            'image_sample_definition': '28568..28711',
            'image_sample_d_g16_name': spans(r'<InstructionName>IMAGE_SAMPLE_D_G16</InstructionName>'),
        },
        'not_applicable': {'DPP16_FI': {
            'description_lines': spans(r'reads GPRs when fetching data from an inactive lane'),
            'scope': 'VOP1_VOP_DPP16 and VOP2_VOP_DPP16 VALU fetch only; not MIMG texture inactive-lane semantics and not SDWA at PS27 PC0x188.'}},
    },
    'rdna1_crosscheck': {
        'zip_sha256': ZIP_SHA, 'member': 'amdgpu_isa_rdna1.xml',
        'member_sha256': rdna1_sha, 'member_bytes': len(rdna1_data),
        'release': rdna1_root.findtext('Document/ReleaseDate'),
        'all_mimg_variants': rdna1_variants,
        'scope_limit': 'Public RDNA1 only, not a PS5 gfx1013 opcode contract. Complete parsed MIMG inventory, not a positive execution-semantics span.'},
    'actual_stage': {'key': '734c34ed9656097d', 'code_sha256': sha(code),
                     'sample_pc': '0x1d0', 'xml_field_values': values,
                     'layout_limit': 'Public encoding field extraction only; absent opcode means no authoritative operand list, execution semantics or return layout follows.'},
    'source_prerequisite': {'task': 't_0570989b', 'tip': SOURCE_COMMIT,
                            'blob_sha256': prerequisite_blobs,
                            'status': contract['status'],
                            'shader_acceptance': contract['shader_acceptance'],
                            'remaining_gaps': contract['remaining_gaps']},
    'disposition': {
        'source_pairing_proven': False, 'ps5_adjust_semantics_proven': False,
        'source_only_independence_proven': False,
        'preserve_existing_fullquad_refusal': True,
        'blocker_kind': 'capability',
        'unblock_requires': [
            'Available authorized PS5 opcode0xa0 compiler/SDK description establishing operand layout, lane pairing and inactive/disabled-adjust semantics.',
            'Or an explicitly authorized PS5 hardware result contract of equivalent authority, covering defined parked-lane and never-written/nonfinite operands.',
            'Or a new source-pinned producer invariant eliminating every missing dependency, not just finite mip selection.'],
        'blocked_on': 'Unavailable authoritative PS5 opcode0xa0 operand/derivative/inactive/disabled-adjust contract; source-only prerequisite did not close it.',
        'not_a_user_decision': True,
        'not_authorized': ['fixed LOD', 'default-zero operands', 'recompute parked lanes', 'skip config8', 'blanket seed-check relaxation'],
        'followup_without_new_evidence': 'No repeat producer task until new evidence arrives. Do not spawn another copy of the exhausted one-mip producer search or repeat the same ordinary-RDNA2/PAL/Scarlett comparisons.',
    },
    'tests_executed': False, 'build_executed': False, 'gpu_executed': False,
    'title_executed': False, 'lowering_changed': False,
}
(OUT / 'primary-xml-audit.json').write_text(json.dumps(receipt, indent=2) + '\n', encoding='utf-8', newline='\n')
print(json.dumps({'base_mimg_entries': len(rows), 'opcode_0xa0_entries': 0,
                  'decoded_source_opcode': hex(values['OP']),
                  'source_prerequisite_tip': SOURCE_COMMIT,
                  'shader_acceptance': False, 'tests_executed': False,
                  'build_executed': False, 'gpu_executed': False}))
