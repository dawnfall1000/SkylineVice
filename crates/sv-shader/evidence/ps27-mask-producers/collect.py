"""Read-only PS27 source collector. No extracted payloads are written."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import sys

import capstone
from capstone.x86_const import X86_OP_MEM, X86_REG_RIP

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / 'tools' / 'shader'))
from importlib import import_module

inventory = import_module('extract_inventory')
map_readonly = inventory.map_readonly
parse = inventory.parse
stage_tables = inventory.stage_tables

ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
ARCHIVE_SHA = 'c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788'
ORIGINAL = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
ARCHIVE = Path('F:/GTAVIPS5/shaders.rpf')


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Elf:
    def __init__(self, path):
        self.blob = path.read_bytes()
        if sha(self.blob) != ELF_SHA:
            raise ValueError('ELF SHA-256 mismatch')
        phoff, = struct.unpack_from('<Q', self.blob, 32)
        psz, pnum = struct.unpack_from('<HH', self.blob, 54)
        self.segments = []
        for i in range(pnum):
            typ, flags, off, va, _, size, _, _ = struct.unpack_from(
                '<IIQQQQQQ', self.blob, phoff + i * psz)
            if typ == 1:
                self.segments.append((va, size, off, flags))
        self.decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        self.decoder.detail = True

    def data(self, va, length):
        for base, size, off, _ in self.segments:
            if base <= va and va + length <= base + size:
                start = va - base + off
                return self.blob[start:start + length]
        raise ValueError(f'not file backed: {va:08X}+{length:X}')

    def decode(self, start, end):
        raw = self.data(start, end - start)
        insns = list(self.decoder.disasm(raw, start))
        if not insns or insns[-1].address + insns[-1].size != end:
            raise ValueError(f'incomplete decode {start:08X}..{end:08X}')
        return raw, insns


def render(inst):
    refs = [inst.address + inst.size + x.mem.disp for x in inst.operands
            if x.type == X86_OP_MEM and x.mem.base == X86_REG_RIP]
    suffix = ''.join(f' ; RIP={va:08X}' for va in refs)
    return f'{inst.address:08X} {inst.mnemonic} {inst.op_str}'.rstrip() + suffix


# Complete instruction streams bounded by the local IDA export / source closure.
# Only metadata, anchor instructions, and digests (never source bytes) are emitted.
SPANS = {
    'frame': (0x03837D00, 0x03859A8F),
    'ordered_ui': (0x018E4F80, 0x018E61E3),
    'composite': (0x06493D50, 0x06495662),
    'noise': (0x062BADF0, 0x062BB32E),
    'noise_constants': (0x062BABE0, 0x062BADE3),
    'noise_init': (0x03945D20, 0x0394630D),
    'lut_init': (0x029A0700, 0x029A0DE9),
    'entity_writer_job': (0x0645D930, 0x064621A8),
    'entity_filter': (0x06462240, 0x0646395B),
    'entity_rectangle': (0x06463960, 0x06464041),
    'entity_init': (0x029A0F70, 0x029A146E),
    'prepare_targets': (0x01989580, 0x0198C9C2),
    'entity_root_bank': (0x0386A0E0, 0x0386A644),
    'entity_fullscreen_reader': (0x0646CA00, 0x0646D2B3),
    'entity_footage_writer': (0x064A5730, 0x064A67E7),
    'working_root': (0x03868D10, 0x03868DB5),
    'post_root_bank': (0x03FCFED0, 0x03FD193A),
    'footage': (0x062BC6C0, 0x062BC914),
    'resolve': (0x062B3070, 0x062B341C),
    'layers': (0x062B3420, 0x062B3D3B),
    'raw': (0x062A1300, 0x062A372E),
}

# VA to semantic anchor expectations. The operands are independently re-decoded.
ANCHORS = {
    0x0383C527: 'RIP=0D6FF320', 0x0383C57D: 'RIP=0BF6DD28',
    0x0383C64B: 'mov qword ptr [rsp + 0xe0], 0',
    0x0383CB43: 'mov qword ptr [rsp + 0x40], r12',
    0x03840656: 'mov r12, qword ptr [rsp + 0x40]',
    0x0384072A: 'call 0x62b3070', 0x03840797: 'call 0x62b3070',
    0x0384074A: 'call 0x62b3420', 0x038407B7: 'call 0x62b3420',
    0x0384087B: 'call 0x1989580', 0x038408DF: 'call 0x64a5730',
    0x03841E80: 'call 0x6e830', 0x03842DD0: 'RIP=0BF6DF20',
    0x03842E26: 'RIP=0BF6DF30', 0x038458CA: 'mov qword ptr [rsp + 0xe0], rax',
    0x03846457: 'mov qword ptr [rsp + 0x40], r12',
    0x0384A1D3: 'RIP=0BF0E1D0', 0x0384A25F: 'call 0x11ebd40',
    0x0384A3DC: 'call 0x11de090', 0x0384A51A: 'call 0x6e830',
    0x0384A29E: 'RIP=09C7A2DC', 0x0384A2C1: 'RIP=09AC2430',
    0x0384A2C9: 'RIP=09AB42B0', 0x0384A314: 'call 0x90520',
    0x0384A344: 'r13', 0x0384A393: 'rcx',
    0x0645DB4B: 'RIP=0D6FF320', 0x0645DB52: 'RIP=0BF6DD28',
    0x0645DC0D: 'call 0x1989580', 0x0645DCA2: 'call 0x1989580',
    0x064607C5: 'call 0x6462240', 0x06460829: 'call 0x6463960',
    0x0645FCB9: 'call 0x6e830', 0x06461CAB: 'call 0x6e830',
    0x06462BD4: 'call 0x6e830', 0x064639C4: 'call 0x11ebd40',
    0x06463D72: 'call 0x11ed3a0', 0x06463EAA: 'call 0x11ed3a0',
    0x029A11CD: '0x4337bffe', 0x029A11EC: 'RIP=0BED1F04',
    0x0646CB40: 'qword ptr [r13 + 0x28]', 0x0646CBA4: 'qword ptr [r15 + 0x28]',
    0x0646CE8E: 'call 0x6e830',
    0x0384C21F: 'call 0x646ca00',
    0x0384CC11: 'RIP=0BF0E1D0', 0x0384CC9A: 'RIP=0BF0F208',
    0x0384CCC3: 'call 0x6493d50', 0x0384CCD4: 'mov r15, rax',
    0x0384CF75: 'call 0x62badf0', 0x0384CF7E: 'mov rax, qword ptr [rbx + 8]',
    0x0384CFB6: 'call 0x62b3070', 0x0384D044: 'call 0x62b3420',
    0x03852ACC: 'RIP=0BF0E1D0', 0x03852B55: 'RIP=0BF0F208',
    0x03852B7E: 'call 0x6493d50', 0x03852B8F: 'mov rbx, rax',
    0x03852E35: 'call 0x62badf0', 0x03852E3E: 'mov rax, qword ptr [rbx + 8]',
    0x03852EE2: 'RIP=0BF0E1D0', 0x03852EE9: 'mov rcx, qword ptr [rcx + 8]',
    0x03852F11: 'call 0x62b3070', 0x03852F7F: 'call 0x62b3420',
    0x018E5117: 'RIP=0BF0E1D0', 0x018E5131: 'qword ptr [rbp - 0xc28], rax',
    0x018E5360: 'RIP=0BF0E1D0', 0x018E5508: 'RIP=0BF0F340', 0x018E5536: 'call 0x6493d50',
    0x018E5543: 'mov rbx, rax', 0x018E5753: 'mov rdx, rbx',
    0x018E5770: 'call 0x62b3070', 0x018E57D8: 'call 0x62b3420',
    0x06493D84: 'mov r15, rcx', 0x06493EE9: 'call 0x1989580',
    0x064942C3: 'qword ptr [rbp - 0x1f0], r15', 0x064942D4: 'call 0x11ebd40',
    0x0649509A: 'call 0x197a7f0', 0x064951A0: 'call 0x6e830',
    0x064954BE: 'mov rax, qword ptr [r15 + 8]',
    0x064955EE: 'mov rax, qword ptr [rsi + 0x90]',
    0x029A093E: '0xdb66cc5f', 0x029A0951: 'byte ptr [rbx + 0x98c1], dl',
    0x03946197: '0xaddb8567', 0x039461B3: 'RIP=0CD28263',
    0x062BAE08: 'mov rbx, rsi', 0x062BAEC5: 'call 0x62babe0',
    0x062BAEF0: 'mov qword ptr [rdx], rbx', 0x062BAEFD: 'call 0x11ebd40',
    0x062BAF7C: 'RIP=0CD28263', 0x062BAF88: 'call 0x11de090',
    0x062BB0A3: 'call 0x6e830', 0x062BB1F8: 'mov r15b, 1',
    0x062BB237: 'call 0x23f890', 0x062BAD58: 'call 0x90520',
    0x062BC845: 'call 0x62b3070', 0x062BC8C5: 'call 0x62b3420',
    0x062B37CD: 'call 0x62a1300', 0x062B3B67: 'call 0x62a1300',
    0x062A154A: 'dword ptr [r9 + 0xbc]', 0x062A156A: 'qword ptr [r9 + 0xa8]',
    0x062A1571: 'qword ptr [rbp - 0x190], rax', 0x062A1996: 'dword ptr [r14 - 4]',
    0x062A19C8: 'dword ptr [r14 + 0x68]', 0x062A19D5: 'dword ptr [r14 + 0x6c]',
    0x062A1E52: 'call 0x90520', 0x062A1FCA: 'qword ptr [rbp - 0x190]',
    0x062A20A5: 'qword ptr [r15 + 0x28]', 0x062A2A9D: 'test r15, r15',
    0x062A2ABD: 'call 0x62a0980',
}


def joaat(text):
    n = 0
    for byte in text.lower().encode('ascii'):
        n = (n + byte) & 0xFFFFFFFF
        n = (n + (n << 10)) & 0xFFFFFFFF
        n ^= n >> 6
    n = (n + (n << 3)) & 0xFFFFFFFF
    n ^= n >> 11
    return (n + (n << 15)) & 0xFFFFFFFF


def shaders(data):
    banks = stage_tables(data, 0x40000)
    rows = parse(data, 0x40000, dict.fromkeys(
        ('blurfilters', 'entitymask', 'turbulentdisplace', 'postfx', 'postfx_lut')))
    selected = {}
    for r in rows:
        effect, _, technique, selector, _, pass_id, family, ordinal, program, *_ = r
        if not ((effect == 'BlurFilters' and technique == 'DirectionalWithMask')
                or (effect == 'TurbulentDisplace' and joaat(technique) == 0xADDB8567)
                or (effect == 'postfx_lut' and joaat(technique) == 0xDB66CC5F)
                or (effect == 'EntityMask' and (family, ordinal) in {
                    (1, 396), (1, 397), (1, 398), (1, 399), (1, 400),
                    (1, 405), (1, 406), (0, 3), (0, 270), (0, 271)})
                or (effect == 'postfx' and (family, ordinal) in {(0, 1814), (1, 1889)})):
            continue
        _, key, lo, hi = banks[family][ordinal]
        blob = data[lo:hi]
        hl, cl = struct.unpack_from('<II', blob, 8)
        if blob[:8] != b'sgaProg\0' or 16 + hl + cl != hi - lo:
            raise ValueError(f'bad SGA envelope: {effect}/{program}')
        head, code = blob[16:16+hl], blob[16+hl:]
        item = {'effect': effect, 'technique': technique, 'selector': selector,
                'pass': pass_id, 'family': family, 'ordinal': ordinal, 'program': program,
                'key': f'{key:016x}', 'archive_span': [lo, hi], 'sga_sha256': sha(blob),
                'header_length': hl, 'header_sha256': sha(head),
                'code_length': cl, 'code_sha256': sha(code)}
        # These are fingerprint windows, not payload copies or stand-alone decodes.
        if (effect, family, ordinal) == ('BlurFilters', 1, 27):
            if item['key'] != '734c34ed9656097d' or sha(code) != 'ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c':
                raise ValueError('PS27 code/key mismatch')
            windows = [(0x14, 0x34), (0x34, 0x8c), (0x8c, 0x118), (0x148, 0x1b8), (0x1b8, 0x1f0)]
            f0_literal, = struct.unpack_from('<I', code, 0xf4)
            mimg, = struct.unpack_from('<I', code, 0x84)
            sdwa, = struct.unpack_from('<I', code, 0xb4)
            mimg_op = ((mimg >> 18) & 0x7f) | ((mimg & 1) << 7)
            dmask = (mimg >> 8) & 0xf
            sdwa_clamp = bool(sdwa & (1 << 13))
            if (f0_literal, mimg_op, dmask, sdwa_clamp) != (0x38D1B717, 0x27, 7, True):
                raise ValueError('PS27 mask/predicate encoding mismatch')
            item['mask_decode'] = {'sample_pc': '0x84', 'mimg_op': f'0x{mimg_op:x}',
                                   'dmask': dmask, 'sdwa_clamp_at_0xb0': sdwa_clamp}
        elif (effect, family, ordinal) == ('TurbulentDisplace', 1, 6739):
            windows = [(0x8, 0x58), (0x744, 0x780)]
        elif (effect, family, ordinal) == ('postfx_lut', 1, 1935):
            windows = [(0x18, 0x64), (0x68, 0x9c)]
        elif (effect, family, ordinal) == ('BlurFilters', 0, 3):
            windows = [(0x40, 0x80)]
        else:
            windows = []
        item['code_windows'] = [{'start': lo, 'end_exclusive': hi, 'sha256': sha(code[lo:hi])}
                                for lo, hi in windows]
        selected[(effect, pass_id, family, ordinal)] = item
    expected_keys = {('BlurFilters', 0, 3): 'f15d9b9502a7bc2a', ('postfx_lut', 1, 1935): '190883a626d6cbbf', ('TurbulentDisplace', 1, 6739): '0a426aebd47211aa'}
    for (effect, family, ordinal), key in expected_keys.items():
        if not any(r['effect'] == effect and r['family'] == family and r['ordinal'] == ordinal and r['key'] == key for r in selected.values()):
            raise ValueError(f'writer stage key mismatch: {effect}/{ordinal}')
    names = {(r['effect'], r['technique'], r['family'], r['ordinal'], r['pass']) for r in selected.values()}
    required = {('BlurFilters', 'DirectionalWithMask', 1, 27, 2),
                ('BlurFilters', 'DirectionalWithMask', 0, 3, 2),
                ('TurbulentDisplace', 'NoiseOnly', 1, 6739, 27),
                ('TurbulentDisplace', 'NoiseOnly', 0, 3, 27)}
    if not required <= names or not any(x[0] == 'postfx_lut' for x in names):
        raise ValueError('incomplete archive stage joins')
    return list(selected.values()), f0_literal


def f32(bits):
    return struct.unpack('<f', struct.pack('<I', bits))[0]


def copy_mask_weights(elf):
    groups = [(0x09AC2430, 4), (0x09AB42B0, 4), (0x09C7A2DC, 1)]
    result = []
    for va, words in groups:
        raw = elf.data(va, words * 4)
        result.append({'va': f'{va:08X}', 'u32': list(struct.unpack(f'<{words}I', raw)),
                       'sha256': sha(raw)})
    if [r['u32'] for r in result] != [[1, 2, 3, 4], [5, 6, 0, 0], [0x3f800000]]:
        raise ValueError('copy-mask weight literals mismatch')
    result[1]['used_elements'] = 2
    return result


def compare_model(compare_bits):
    # Processed mask comparison only; not a producer/texture/quad simulator.
    candidates = [compare_bits - 1, compare_bits, compare_bits + 1]
    return {'threshold_bits': f'{compare_bits:08x}', 'threshold_f32': f32(compare_bits),
            'inputs_are_processed_predicate_not_title_texels': True,
            'nearby_inputs': [{'bits': f'{x:08x}', 'f32': f32(x),
                               'takes_bypass': f32(compare_bits) > f32(x)} for x in candidates],
            'copy_mask_conditioned_pair': {
                'hand_entered_analytical_assumptions_not_shader_emulation': True,
                'assumptions': ['kind3 selects the CopyEntityMask generation',
                                'selector 1 and finite sampled inputs',
                                'writer sees red samples 0 and 1 in neighboring output texels',
                                'PS27 samples each exact center in one quad',
                                'PS27 red mode, no invert, params.bc = 0.25'],
                'writer_grey': [0.0, 1.0], 'processed_inputs': [0.0, 0.25],
                'takes_bypass': [f32(compare_bits) > v for v in (0.0, 0.25)],
                'reachability': 'conditional only; does not establish neighboring writer inputs or quad footprint'},
            'reachability': 'not established'}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--elf', default=ORIGINAL, type=Path)
    p.add_argument('--archive', default=ARCHIVE, type=Path)
    p.add_argument('--inspect', nargs=2, metavar=('FUNCTION_START', 'END_EXCLUSIVE'))
    p.add_argument('--isa', type=Path, default=Path(
        'D:/SkylineVice/.worktrees/t_005990f5/target/post-diagnosis/isa/BlurFilters-1-27.txt'))
    p.add_argument('--check', action='store_true', help='compare exact generated LF receipt bytes without writing')
    p.add_argument('--write-receipt', action='store_true', help='write source-receipt.json in this directory')
    args = p.parse_args()
    elf = Elf(args.elf)
    if args.inspect:
        _, insts = elf.decode(*(int(s, 16) for s in args.inspect))
        print('\n'.join(map(render, insts)))
        return
    records = {}
    anchors = {}
    for name, (lo, hi) in SPANS.items():
        raw, instructions = elf.decode(lo, hi)
        records[name] = {'start_va': f'{lo:08X}', 'end_exclusive_va': f'{hi:08X}',
                         'sha256': sha(raw), 'decoded_instructions': len(instructions)}
        for inst in instructions:
            if inst.address in ANCHORS:
                text = render(inst)
                if ANCHORS[inst.address] not in text:
                    raise ValueError(f'anchor mismatch: {text}')
                anchors[inst.address] = {'function': name, 'instruction': text}
    if anchors.keys() != ANCHORS.keys():
        raise ValueError(f'missing anchors: {ANCHORS.keys() - anchors.keys()}')
    isa = args.isa.read_bytes()
    if sha(isa) != 'e85b43cf78b0248d31f3c27ab58efcdbdac2907b1b77f80e477cc7a7f3a87c2a':
        raise ValueError('ISA listing SHA mismatch')
    listing = {int(parts[1], 16): parts[2] for line in isa.decode().splitlines()
               if len(parts := line.split()) >= 3}
    for pc, op in {0x40: 's_wqm_b64', 0x84: 'image_sample_lz', 0xf0: 'v_cmpx_gt_f32',
                   0x114: 's_andn2_b64', 0x148: 'v_rcp_f32', 0x1b0: 'v_cmpx_le_i32',
                   0x1d0: 'image_sample_a'}.items():
        if listing.get(pc) != op:
            raise ValueError(f'local ISA listing mismatch at {pc:x}')
    with map_readonly(args.archive) as data:
        digest = sha(data)
        if digest != ARCHIVE_SHA:
            raise ValueError('archive SHA-256 mismatch')
        stages, literal = shaders(data)
    receipt = {'schema_version': 1, 'shader_acceptance': False,
               'quad_uniformity': 'unknown', 'counterexample': 'OPEN',
               'replay_scope': 'Identity pins and decoded anchors, not CFG dominance, shader arithmetic, texel coverage or generation closure',
               'elf_sha256': ELF_SHA, 'archive_sha256': ARCHIVE_SHA, 'archive_member': '0x40000',
               'capstone_version': capstone.__version__, 'cpu_spans': records,
               'cpu_anchors': list(anchors.values()), 'shader_stages': stages,
               'isa_listing_sha256': sha(isa), 'copy_mask_literals': copy_mask_weights(elf),
               'comparison_model': compare_model(literal)}
    encoded = json.dumps(receipt, indent=2) + '\n'
    if args.check:
        if (HERE / 'source-receipt.json').read_bytes() != encoded.encode('utf-8'):
            raise ValueError('receipt byte mismatch')
        print(json.dumps({'receipt_equal': True, 'cpu_spans': len(records), 'cpu_anchors': len(anchors), 'archive_pass_stage_joins': len(stages), 'shader_acceptance': False}))
    elif args.write_receipt:
        (HERE / 'source-receipt.json').write_text(encoded, encoding='utf-8', newline='\n')
        print(json.dumps({'cpu_spans': len(records), 'cpu_anchors': len(anchors),
                          'archive_pass_stage_joins': len(stages),
                          'predicate_threshold': f'0x{literal:08x}',
                          'counterexample': 'OPEN', 'shader_acceptance': False}))
    else:
        print(encoded, end='')


if __name__ == '__main__':
    main()
