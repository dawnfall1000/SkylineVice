"""Read-only PS27 source evidence collection; no shader execution or tests.

Run from this worktree. Only metadata and decoded CPU instructions (no encoded
ELF/shader bytes) are written to this evidence directory. Local proprietary
inputs are never copied. This is a static receipt, NOT a proof of runtime values.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86_const import X86_OP_MEM, X86_REG_RIP

P = argparse.ArgumentParser()
P.add_argument('--elf', type=Path, default=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf'))
P.add_argument('--archive', type=Path, default=Path('F:/GTAVIPS5/shaders.rpf'))
P.add_argument('--sga', type=Path, default=Path('D:/SkylineVice/.worktrees/ps27-derivative-proof/target/ps27-proof/stages/40000-1-27-734c34ed9656097d.sga'))
A = P.parse_args()
OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[3]

def sha_file(path):
    h = hashlib.sha256()
    with path.open('rb') as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()

b = A.elf.read_bytes()
assert hashlib.sha256(b).hexdigest() == '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
phoff = struct.unpack_from('<Q', b, 32)[0]
psz, pnum = struct.unpack_from('<HH', b, 54)
segments = []
for i in range(pnum):
    t, f, o, v, _, sz, _, _ = struct.unpack_from('<IIQQQQQQ', b, phoff + i * psz)
    if t == 1:
        segments.append((v, o, sz, f))

def data(va, size):
    for base, off, span, flags in segments:
        if base <= va and va + size <= base + span:
            return b[off + va - base:off + va - base + size]
    raise ValueError(f'not file backed: {va:08X}+{size:X}')

functions = [
    ('outer', 0x3837D00, 0x3859A8F),
    ('blur', 0x62A1300, 0x62A372E),
    ('blur_draw', 0x62A0980, 0x62A0E34),
    ('blur_layers', 0x62B3420, 0x62B3D3B),
    ('blur_prepare', 0x62B3070, 0x62B341C),
    ('post_targets', 0x3FCFED0, 0x3FD193A),
    ('scene_targets', 0x4236B30, 0x423A144),
    ('working_lifecycle', 0x3864D90, 0x3865228),
    ('working_pipeline', 0x3868C30, 0x3868D03),
    ('working_target', 0x3868D10, 0x3868DB5),
    ('keyed', 0x386A690, 0x386A9F1),
    ('backing', 0x1BC7E10, 0x1BC849A),
    ('transient', 0x40D4180, 0x40D494E),
    ('normalize', 0x1BCABF0, 0x1BCADAF),
    ('sampled', 0x1BCADB0, 0x1BCB399),
    ('initialize', 0x1BCC370, 0x1BCC4DB),
    ('output_banks', 0x851DEB0, 0x851E1E7),
    ('output_slot', 0x85218E0, 0x8521A91),
    ('format_description', 0x219770, 0x219989),
    ('sample_description', 0x8516CB0, 0x8516EBF),
    ('footage_blur', 0x62BC6C0, 0x62BC914),
    ('ui_blur', 0x18E4F80, 0x18E61E3),
]
# Full functions are decoded before taking excerpts, so no mid-instruction starts.
excerpts = [
    (0x38389B7, 0x3838A32), (0x384C289, 0x384C3E5),
    (0x384CF86, 0x384D049), (0x38524CD, 0x385255B),
    (0x3852EF1, 0x3852F84),
    (0x62A1330, 0x62A1347), (0x62A14F0, 0x62A157B), (0x62A1DAF, 0x62A1E70),
    (0x62A1EF0, 0x62A1FA4), (0x62A1FCA, 0x62A1FD1), (0x62A23D1, 0x62A24AF),
    (0x62A2A28, 0x62A2AF6), (0x62B343B, 0x62B3487),
    (0x62B3791, 0x62B37E7), (0x62B3934, 0x62B39A3), (0x62B3AF0, 0x62B3B7A),
    (0x3FD0BE8, 0x3FD0C0D), (0x3FD1069, 0x3FD1124), (0x3FD1253, 0x3FD140C),
    (0x3864DF8, 0x3864E33), (0x3868C82, 0x3868C8F),
    (0x4236C7B, 0x4236DB6), (0x4238ACE, 0x4238BBD), (0x4238C89, 0x4238D3D),
    (0x851DECF, 0x851DF92), (0x8521904, 0x85219A4),
    (0x3868D10, 0x3868DB5), (0x1BC819A, 0x1BC81F4),
    (0x40D45F7, 0x40D463D), (0x1BCABF0, 0x1BCAC43),
    (0x1BCAF80, 0x1BCAF8D), (0x1BCB047, 0x1BCB096), (0x1BCC370, 0x1BCC4DB),
    (0x219770, 0x219989),
    (0x62BC827, 0x62BC8CA), (0x18E574C, 0x18E57DD),
]
md = Cs(CS_ARCH_X86, CS_MODE_64)
md.detail = True
receipt = {'kind': 'static-source-receipt-not-runtime-proof', 'elf': {'path': str(A.elf), 'sha256': hashlib.sha256(b).hexdigest()}, 'functions': []}
lines, refs, raw_calls = [], [], []
roots = {0xBF1A3A0, 0xBF1A3A8, 0xBF0F148, 0xBF0F150, 0xCD4E250,
         0xBF1A620, 0xCD26080, 0xBF0F210, 0xB3D1240, 0xB3D1248,
         0xBF0E1D0, 0xBF0F220, 0xBF0F250, 0xBF0F2E0, 0xBF0F310,
         0xBF1A5B0, 0xE7BBB58, 0xE7BBB60}
for name, lo, hi in functions:
    body = list(md.disasm(data(lo, hi-lo), lo))
    assert body and body[-1].address + body[-1].size == hi, (name, 'incomplete decode')
    receipt['functions'].append({'name': name, 'start': f'{lo:08X}', 'end_exclusive': f'{hi:08X}', 'sha256': hashlib.sha256(data(lo, hi-lo)).hexdigest(), 'instructions': len(body)})
    for i, x in enumerate(body):
        if any(a <= x.address < z for a, z in excerpts):
            lines.append(f'{x.address:08X}: {x.mnemonic} {x.op_str}'.rstrip())
        if x.mnemonic == 'call' and x.op_str in ('0x62a1300', '0x62b3420', '0x62b3070'):
            raw_calls.append([name, f'{x.address:08X}', x.op_str, ' ; '.join(f'{y.address:08X} {y.mnemonic} {y.op_str}' for y in body[max(0, i-16):i])])
        for op in x.operands:
            if op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP:
                va = x.address + x.size + op.mem.disp
                if va in roots:
                    refs.append([name, f'{x.address:08X}', f'{va:08X}', op.size, op.access, f'{x.mnemonic} {x.op_str}'])
(OUT / 'cpu-excerpts.txt').write_text('\n'.join(lines) + '\n', encoding='utf-8', newline='\n')
for filename, header, rows in [
    ('root-references.tsv', ['function', 'site', 'global', 'size', 'capstone_access', 'instruction'], refs),
    ('blur-producer-calls.tsv', ['function', 'site', 'target', 'preceding_instructions_not_dataflow_proof'], raw_calls),
]:
    with (OUT / filename).open('w', newline='', encoding='utf-8') as f:
        writer = csv.writer(f, delimiter='\t', lineterminator='\n')
        writer.writerow(header)
        writer.writerows(rows)
sga = A.sga.read_bytes()
header = sga[16:368]
code = sga[368:]
assert hashlib.sha256(header).hexdigest() == '99db6f837a0d06090917e056fc63981c9d6ec538eb2fbeaeb9cd741bfa167d36'
assert hashlib.sha256(code).hexdigest() == 'ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c'
receipt['shader'] = {'archive': str(A.archive), 'archive_sha256': sha_file(A.archive), 'member_base': '0x40000', 'stage': 'PS27', 'key': '734c34ed9656097d', 'sga_sha256': hashlib.sha256(sga).hexdigest(), 'header_offset_in_sga': 16, 'header_length': len(header), 'header_sha256': hashlib.sha256(header).hexdigest(), 'code_offset_in_sga': 368, 'code_length': len(code), 'code_sha256': hashlib.sha256(code).hexdigest()}
receipt['numeric_literals'] = {f'{va:08X}': {'u32': list(struct.unpack('<4I', data(va, 16))), 'sha256': hashlib.sha256(data(va,16)).hexdigest()} for va in (0x9AB89A0, 0x9AB0C60)}
receipt['generated'] = {n: {'sha256': sha_file(OUT/n), 'rows': count} for n, count in [('cpu-excerpts.txt', len(lines)), ('root-references.tsv', len(refs)), ('blur-producer-calls.tsv', len(raw_calls))]}
(OUT / 'source-receipt.json').write_text(json.dumps(receipt, indent=2) + '\n', encoding='utf-8', newline='\n')
print(json.dumps({'functions': len(functions), 'decoded_excerpt_instructions': len(lines), 'root_references': len(refs), 'producer_calls': len(raw_calls), 'archive_sha256': receipt['shader']['archive_sha256'], 'shader_hashes_match': True}))
