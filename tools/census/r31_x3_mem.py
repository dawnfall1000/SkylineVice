"""r31 x3: memory/resource instruction census of the r30-w4 menu-path shader inventory.

Reads the local retail FXDB (`shaders.rpf`), decodes only the *memory and resource* instructions of each mounted
stage (SMEM, MUBUF, MTBUF, MIMG, DS, FLAT/GLOBAL/SCRATCH) with an independent Python decoder that mirrors the
field layout of `crates/sv-shader/src/mem/model.rs`, and writes counts/forms. Emits no shader bytes and no raw
descriptor words (static sampler constants are reported as decoded fields only).

    py -3.12 -B tools/census/r31_x3_mem.py $SKYLINEVICE_DUMP/shaders.rpf D:/SkylineVice/target/census/r31-x3-mem.tsv \
        D:/SkylineVice/target/census/r31-x3-mem-forms.tsv

The linear sweep stops at `s_code_end` (padding after the program) or at the first word that is not an instruction;
the stop reason is reported per program. Heuristics (no dataflow) are labelled in the column names.
"""

import importlib.util
import mmap
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location('r30_w4_programs', HERE / 'r30_w4_programs.py')
r30 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(r30)

# ------------------------------------------------------------------------------------------ opcode tables
SMEM = {0: 's_load_dword', 1: 's_load_dwordx2', 2: 's_load_dwordx4', 3: 's_load_dwordx8', 4: 's_load_dwordx16',
        5: 's_scratch_load_dword', 6: 's_scratch_load_dwordx2', 7: 's_scratch_load_dwordx4',
        8: 's_buffer_load_dword', 9: 's_buffer_load_dwordx2', 10: 's_buffer_load_dwordx4',
        11: 's_buffer_load_dwordx8', 12: 's_buffer_load_dwordx16', 0x1f: 's_gl1_inv', 0x20: 's_dcache_inv',
        0x24: 's_memtime', 0x25: 's_memrealtime'}
MUBUF = {0: 'buffer_load_format_x', 1: 'buffer_load_format_xy', 2: 'buffer_load_format_xyz',
         3: 'buffer_load_format_xyzw', 4: 'buffer_store_format_x', 5: 'buffer_store_format_xy',
         6: 'buffer_store_format_xyz', 7: 'buffer_store_format_xyzw', 8: 'buffer_load_ubyte',
         9: 'buffer_load_sbyte', 10: 'buffer_load_ushort', 11: 'buffer_load_sshort', 12: 'buffer_load_dword',
         13: 'buffer_load_dwordx2', 14: 'buffer_load_dwordx4', 15: 'buffer_load_dwordx3',
         0x18: 'buffer_store_byte', 0x19: 'buffer_store_byte_d16_hi', 0x1a: 'buffer_store_short',
         0x1b: 'buffer_store_short_d16_hi', 0x1c: 'buffer_store_dword', 0x1d: 'buffer_store_dwordx2',
         0x1e: 'buffer_store_dwordx4', 0x1f: 'buffer_store_dwordx3', 0x20: 'buffer_load_ubyte_d16',
         0x21: 'buffer_load_ubyte_d16_hi', 0x22: 'buffer_load_sbyte_d16', 0x23: 'buffer_load_sbyte_d16_hi',
         0x24: 'buffer_load_short_d16', 0x25: 'buffer_load_short_d16_hi', 0x26: 'buffer_load_format_d16_hi_x',
         0x27: 'buffer_store_format_d16_hi_x', 0x71: 'buffer_gl0_inv', 0x72: 'buffer_gl1_inv',
         0x80: 'buffer_load_format_d16_x', 0x81: 'buffer_load_format_d16_xy', 0x82: 'buffer_load_format_d16_xyz',
         0x83: 'buffer_load_format_d16_xyzw', 0x84: 'buffer_store_format_d16_x', 0x85: 'buffer_store_format_d16_xy',
         0x86: 'buffer_store_format_d16_xyz', 0x87: 'buffer_store_format_d16_xyzw'}
ATOM = ['swap', 'cmpswap', 'add', 'sub', 'csub', 'smin', 'umin', 'smax', 'umax', 'and', 'or', 'xor', 'inc', 'dec',
        'fcmpswap', 'fmin', 'fmax']
for k, n in enumerate(ATOM):
    MUBUF[0x30 + k] = 'buffer_atomic_' + n
    MUBUF[0x50 + k] = 'buffer_atomic_' + n + '_x2'
MTBUF = {0: 'tbuffer_load_format_x', 1: 'tbuffer_load_format_xy', 2: 'tbuffer_load_format_xyz',
         3: 'tbuffer_load_format_xyzw', 4: 'tbuffer_store_format_x', 5: 'tbuffer_store_format_xy',
         6: 'tbuffer_store_format_xyz', 7: 'tbuffer_store_format_xyzw'}
IMG_ATOM = {0x0f: 'swap', 0x10: 'cmpswap', 0x11: 'add', 0x12: 'sub', 0x14: 'smin', 0x15: 'umin', 0x16: 'smax',
            0x17: 'umax', 0x18: 'and', 0x19: 'or', 0x1a: 'xor', 0x1b: 'inc', 0x1c: 'dec', 0x1d: 'fcmpswap',
            0x1e: 'fmin', 0x1f: 'fmax'}


# opcode|0x80 forms: `_a` ("adjust": changes only how dword 3 of the S# is read, not the address; r31 x3 witness:
# external/AnyPS5/docs/dev/debt/shader.md, KytyPS5 ImageOps.cpp). Valid for the plain/cl/b/b_cl x c x o bases.
A_BASE = {base + low + cc + oo for base in (0x20, 0x40) for low in (0, 1, 5, 6) for cc in (0, 8) for oo in (0, 0x10)}


def mimg_name(op):
    fixed = {0: 'image_load', 1: 'image_load_mip', 2: 'image_load_pck', 3: 'image_load_pck_sgn',
             4: 'image_load_mip_pck', 5: 'image_load_mip_pck_sgn', 8: 'image_store', 9: 'image_store_mip',
             10: 'image_store_pck', 11: 'image_store_mip_pck', 14: 'image_get_resinfo', 0x60: 'image_get_lod',
             0x80: 'image_msaa_load', 0xe6: 'image_bvh_intersect_ray', 0xe7: 'image_bvh64_intersect_ray'}
    if op in fixed:
        return fixed[op]
    if op in IMG_ATOM:
        return 'image_atomic_' + IMG_ATOM[op]
    if 0x20 <= op <= 0x5f:
        gather = op >= 0x40
        base = op & 7
        names = ['', '_cl', '_d', '_d_cl', '_l', '_b', '_b_cl', '_lz']
        if gather and base in (2, 3):
            return None
        mods = names[base]
        c = '_c' if op & 8 else ''
        o = '_o' if op & 16 else ''
        # mnemonic order: c before the lod/derivative modifier, o last
        head = 'image_gather4' if gather else 'image_sample'
        return head + c + mods + o
    if 0x80 <= op <= 0xdf and (op & 0x7f) in A_BASE:
        return (mimg_name(op & 0x7f) or '?') + '_a'
    if 0x68 <= op <= 0x6f:
        return 'image_sample' + ('_c' if op & 2 else '') + '_cd' + ('_cl' if op & 1 else '') + ('_o' if op & 4 else '')
    if op in (0xa2, 0xa3, 0xaa, 0xab, 0xb2, 0xb3, 0xba, 0xbb):
        return (mimg_name(op - 0x80) or '?') + '_g16'
    return None


DS = {0x0d: 'ds_write_b32', 0x0e: 'ds_write2_b32', 0x0f: 'ds_write2st64_b32', 0x10: 'ds_cmpst_b32',
      0x11: 'ds_cmpst_f32', 0x12: 'ds_min_f32', 0x13: 'ds_max_f32', 0x14: 'ds_nop', 0x15: 'ds_add_f32',
      0x1e: 'ds_write_b8', 0x1f: 'ds_write_b16', 0x2d: 'ds_wrxchg_rtn_b32', 0x30: 'ds_cmpst_rtn_b32',
      0x31: 'ds_cmpst_rtn_f32', 0x32: 'ds_min_rtn_f32', 0x33: 'ds_max_rtn_f32', 0x35: 'ds_swizzle_b32',
      0x36: 'ds_read_b32', 0x37: 'ds_read2_b32', 0x38: 'ds_read2st64_b32', 0x39: 'ds_read_i8',
      0x3a: 'ds_read_u8', 0x3b: 'ds_read_i16', 0x3c: 'ds_read_u16', 0x3d: 'ds_consume', 0x3e: 'ds_append',
      0x3f: 'ds_ordered_count', 0x4d: 'ds_write_b64', 0x4e: 'ds_write2_b64', 0x4f: 'ds_write2st64_b64',
      0x55: 'ds_add_rtn_f32', 0x76: 'ds_read_b64', 0x77: 'ds_read2_b64', 0x78: 'ds_read2st64_b64',
      0xa0: 'ds_write_b8_d16_hi', 0xa1: 'ds_write_b16_d16_hi', 0xa2: 'ds_read_u8_d16', 0xa3: 'ds_read_u8_d16_hi',
      0xa4: 'ds_read_i8_d16', 0xa5: 'ds_read_i8_d16_hi', 0xa6: 'ds_read_u16_d16', 0xa7: 'ds_read_u16_d16_hi',
      0xb0: 'ds_write_addtid_b32', 0xb1: 'ds_read_addtid_b32', 0xb2: 'ds_permute_b32', 0xb3: 'ds_bpermute_b32',
      0xde: 'ds_write_b96', 0xdf: 'ds_write_b128', 0xfe: 'ds_read_b96', 0xff: 'ds_read_b128'}
for k, n in enumerate(['add_u32', 'sub_u32', 'rsub_u32', 'inc_u32', 'dec_u32', 'min_i32', 'max_i32', 'min_u32',
                       'max_u32', 'and_b32', 'or_b32', 'xor_b32', 'mskor_b32']):
    DS[k] = 'ds_' + n
    DS[0x20 + k] = 'ds_' + n.split('_')[0] + '_rtn_' + n.split('_', 1)[1]
FLAT = {8: 'load_ubyte', 9: 'load_sbyte', 10: 'load_ushort', 11: 'load_sshort', 12: 'load_dword',
        13: 'load_dwordx2', 14: 'load_dwordx4', 15: 'load_dwordx3', 0x16: 'load_dword_addtid',
        0x17: 'store_dword_addtid', 0x18: 'store_byte', 0x19: 'store_byte_d16_hi', 0x1a: 'store_short',
        0x1b: 'store_short_d16_hi', 0x1c: 'store_dword', 0x1d: 'store_dwordx2', 0x1e: 'store_dwordx4',
        0x1f: 'store_dwordx3', 0x20: 'load_ubyte_d16', 0x21: 'load_ubyte_d16_hi', 0x22: 'load_sbyte_d16',
        0x23: 'load_sbyte_d16_hi', 0x24: 'load_short_d16', 0x25: 'load_short_d16_hi'}
for k, n in enumerate(ATOM):
    FLAT[0x30 + k] = 'atomic_' + n
    FLAT[0x50 + k] = 'atomic_' + n + '_x2'
SEG = {0: 'flat', 1: 'scratch', 2: 'global'}
DIMS = ['1d', '2d', '3d', 'cube', '1darray', '2darray', 'msaa2d', 'msaa2darray']
# AGC header register numbers are SH-relative (reg - 0x2c00): COMPUTE_NUM_THREAD_X 0x2e07 is stored as 0x207.
USER_BASES = {0x00c: 'PS', 0x04c: 'VS', 0x08c: 'GS', 0x0cc: 'ES', 0x10c: 'HS', 0x14c: 'LS', 0x240: 'CS'}

# ----------------------------------------------------------------------------------------------- decoder


def classify(w, w1):
    """(enc, opcode, dwords) or None (mirrors decode::classify, plus VINTRP so PS programs sweep through)."""
    t9 = w >> 23
    if t9 == 0x17d:
        enc, op = 'SOP1', (w >> 8) & 0xff
    elif t9 == 0x17e:
        enc, op = 'SOPC', (w >> 16) & 0x7f
    elif t9 == 0x17f:
        enc, op = 'SOPP', (w >> 16) & 0x7f
    elif w >> 28 == 0xb:
        enc, op = 'SOPK', (w >> 23) & 0x1f
    elif w >> 30 == 2:
        enc, op = 'SOP2', (w >> 23) & 0x7f
    elif w >> 31 == 0:
        if w >> 25 == 0x3f:
            enc, op = 'VOP1', (w >> 9) & 0xff
        elif w >> 25 == 0x3e:
            enc, op = 'VOPC', (w >> 17) & 0xff
        else:
            enc, op = 'VOP2', (w >> 25) & 0x3f
    else:
        t6 = w >> 26
        table = {0x35: ('VOP3', (w >> 16) & 0x3ff), 0x33: ('VOP3P', (w >> 16) & 0x7f), 0x3d: ('SMEM', (w >> 18) & 0xff),
                 0x38: ('MUBUF', (w >> 18) & 0xff), 0x3a: ('MTBUF', None), 0x3c: ('MIMG', ((w >> 18) & 0x7f) | ((w & 1) << 7)),
                 0x36: ('DS', (w >> 18) & 0xff), 0x37: ('FLAT', (w >> 18) & 0x7f), 0x3e: ('EXP', 0), 0x32: ('VINTRP', 0)}
        if t6 not in table:
            return None
        enc, op = table[t6]
        if enc == 'MTBUF':
            op = ((w >> 16) & 7) | (((w1 >> 21) & 1) << 3)
    s0 = w & 0x1ff
    base = 2 if enc in ('SMEM', 'MUBUF', 'MTBUF', 'MIMG', 'DS', 'FLAT', 'EXP', 'VOP3', 'VOP3P') else 1
    extra = 0
    if enc == 'SOP1':
        extra = int(w & 0xff == 255)
    elif enc in ('SOPC', 'SOP2'):
        extra = int(w & 0xff == 255 or (w >> 8) & 0xff == 255)
    elif enc == 'SOPK':
        extra = int(op == 0x14)
    elif enc in ('VOP1', 'VOPC'):
        extra = int(s0 in (255, 250, 249, 233, 234))
    elif enc == 'VOP2':
        extra = int(s0 in (255, 250, 249, 233, 234)) + int(op in (0x20, 0x21, 0x2c, 0x2d))
    elif enc in ('VOP3', 'VOP3P'):
        extra = int(any(((w1 >> (9 * k)) & 0x1ff) == 255 for k in range(3)))
    elif enc == 'MIMG':
        extra = (w >> 1) & 3
    return enc, op, base + extra


def sample_flags(name):
    return ('c' if '_c' in name.replace('image_', '') else '-')


def decode_stage(code):
    """Memory-instruction records of the reachable code (see `sweep`)."""
    words, insts, seen, stop, reach_error = sweep(code)
    return records(words, insts, seen, stop, reach_error)


def sweep(code):
    """Linear sweep, then restrict to instructions reachable from pc 0 (the trailer after the last reachable
    `s_endpgm` holds shader metadata that merely looks like instructions)."""
    words = struct.unpack('<%dI' % (len(code) // 4), code)
    at = 0
    insts = []
    stop = 'end'
    while at < len(words):
        w0 = words[at]
        w1 = words[at + 1] if at + 1 < len(words) else 0
        c = classify(w0, w1)
        if c is None:
            stop = 'not-instruction'
            break
        enc, op, n = c
        if at + n > len(words):
            stop = 'truncated'
            break
        if enc == 'SOPP' and op == 0x1f:
            stop = 's_code_end'
            break
        insts.append((at, enc, op, n))
        at += n
    index = {pc: k for k, (pc, _, _, _) in enumerate(insts)}
    seen = [False] * len(insts)
    work = [0] if insts else []
    reach_error = ''
    while work:
        k = work.pop()
        while k < len(insts) and not seen[k]:
            seen[k] = True
            pc, enc, op, n = insts[k]
            if enc == 'SOPP':
                if op == 1:  # s_endpgm
                    break
                if op in (2, 4, 5, 6, 7, 8, 9):
                    off = words[pc] & 0xffff
                    off = off - 0x10000 if off & 0x8000 else off
                    t = index.get(pc + 1 + off)
                    if t is None:
                        reach_error = f'branch target {(pc + 1 + off) * 4:#x} not an instruction'
                    else:
                        work.append(t)
                    if op == 2:
                        break
            k += 1
    return words, insts, seen, stop, reach_error


def records(words, insts, seen, stop, reach_error):
    out = []
    sconst = {}
    for k, (pc, enc, op, n) in enumerate(insts):
        w = words[pc:pc + n]
        w0 = w[0]
        rec = None
        if enc == 'SMEM':
            rec = dict(enc=enc, name=SMEM.get(op) or f'smem_{op:#x}', sbase=(w0 & 0x3f) * 2, sdata=(w0 >> 6) & 0x7f)
        elif enc == 'MUBUF':
            rec = dict(enc=enc, name=MUBUF.get(op) or f'mubuf_{op:#x}', offen=(w0 >> 12) & 1, idxen=(w0 >> 13) & 1,
                       lds=(w0 >> 16) & 1, tfe=(w[1] >> 23) & 1, srsrc=((w[1] >> 16) & 0x1f) * 4)
        elif enc == 'MTBUF':
            rec = dict(enc=enc, name=MTBUF.get(op) or f'mtbuf_{op:#x}', offen=(w0 >> 12) & 1, idxen=(w0 >> 13) & 1,
                       fmt=(w0 >> 19) & 0x7f, tfe=(w[1] >> 23) & 1, srsrc=((w[1] >> 16) & 0x1f) * 4)
        elif enc == 'MIMG':
            name = mimg_name(op)
            rec = dict(enc=enc, name=name or f'mimg_{op:#x}', dim=(w0 >> 3) & 7, dmask=(w0 >> 8) & 0xf,
                       nsa=(w0 >> 1) & 3, unorm=(w0 >> 12) & 1, r128=(w0 >> 15) & 1, tfe=(w0 >> 16) & 1,
                       lwe=(w0 >> 17) & 1, a16=(w[1] >> 30) & 1, d16=(w[1] >> 31) & 1, srsrc=((w[1] >> 16) & 0x1f) * 4,
                       ssamp=((w[1] >> 21) & 0x1f) * 4)
            if name and ('sample' in name or 'gather' in name or 'get_lod' in name):
                words4 = [sconst.get(rec['ssamp'] + j) for j in range(4)]
                rec['static_samp'] = words4 if None not in words4 else None
        elif enc == 'DS':
            rec = dict(enc=enc, name=DS.get(op) or f'ds_{op:#x}', gds=(w0 >> 17) & 1)
        elif enc == 'FLAT':
            seg = (w0 >> 14) & 3
            nm = FLAT.get(op)
            rec = dict(enc=enc, name=(SEG.get(seg, 'seg3') + '_' + nm) if nm else f'flat_{op:#x}', seg=seg,
                       saddr_off=int(((w[1] >> 16) & 0x7f) in (125, 127)))
        # s_mov_b32 sN, const (SOP1 op 3) for static sampler quads; reset at control flow
        if enc == 'SOP1' and op == 3 and ((w0 >> 16) & 0x7f) < 106:
            src = w0 & 0xff
            val = None
            if src == 255 and n > 1:
                val = w[1]
            elif 128 <= src <= 192:
                val = src - 128
            elif 193 <= src <= 208:
                val = (-(src - 192)) & 0xffffffff
            d = (w0 >> 16) & 0x7f
            if val is None:
                sconst.pop(d, None)
            else:
                sconst[d] = val
        elif enc == 'SOPP' and op in (1, 2, 4, 5, 6, 7, 8, 9):
            sconst = {}
        elif enc in ('SOP1', 'SOP2', 'SOPK'):
            sconst.pop((w0 >> 16) & 0x7f, None)
        elif enc == 'SMEM':
            for j in range(16):
                sconst.pop(((w0 >> 6) & 0x7f) + j, None)
        if rec and seen[k]:
            rec['pc'] = pc * 4
            out.append(rec)
    last = max((insts[k][0] + insts[k][3] for k in range(len(insts)) if seen[k]), default=0)
    unreachable = sum(1 for k in range(len(insts)) if not seen[k])
    return out, f'{stop}{"; " + reach_error if reach_error else ""}; unreachable_decoded={unreachable}', last * 4


def decode_samp(w):
    clamp = [w[0] & 7, (w[0] >> 3) & 7, (w[0] >> 6) & 7]
    return dict(clamp=clamp, aniso=(w[0] >> 9) & 7, cmp=(w[0] >> 12) & 7, force_unorm=(w[0] >> 15) & 1,
                filter_mode=(w[0] >> 29) & 3, mag=(w[2] >> 20) & 3, min=(w[2] >> 22) & 3, z=(w[2] >> 24) & 3,
                mip=(w[2] >> 26) & 3, border=(w[3] >> 30) & 3, reserved_w3=(w[3] & 0x3fffffff) != 0 and (w[3] >> 12 & 0x3ffff) != 0)


# --------------------------------------------------------------------------------- model refusal mirror

def refusal(r):
    """Reason the sv-shader memory model/lowerer refuses this form, or '' when lowered. Mirrors lower.rs."""
    e, n = r['enc'], r['name']
    if n.startswith(('smem_', 'mubuf_', 'mtbuf_', 'mimg_', 'ds_0x', 'flat_')) and '_0x' in n:
        return 'unknown-opcode'
    if e == 'SMEM':
        return '' if n.startswith(('s_load', 's_buffer_load', 's_gl1_inv', 's_dcache')) else 'smem-' + n
    if e == 'MUBUF':
        if r['tfe']:
            return 'tfe'
        if r['lds']:
            return 'lds-direct'
        if '_x2' in n:
            return 'wide-atomic'
        if 'd16' in n and 'format' in n:
            return 'd16-typed'
        return ''
    if e == 'MTBUF':
        return 'tfe' if r['tfe'] else ''
    if e == 'MIMG':
        if r['a16']:
            return 'a16'
        if r['d16'] and ('atomic' in n or 'resinfo' in n):
            return 'd16-atomic/resinfo'
        if r['tfe'] or r['lwe']:
            return 'tfe/lwe'
        if r['r128']:
            return 'r128'
        if '_pck' in n:
            return 'pck'
        if 'bvh' in n:
            return 'bvh'
        if '_g16' in n:
            return 'g16'
        if ('_d' in n.replace('image_', '') and ('_d_' in n or n.endswith('_d') or '_cd' in n)) and DIMS[r['dim']] == 'cube':
            return 'cube-derivatives'
        if ('sample' in n or 'gather' in n) and 'msaa' in DIMS[r['dim']]:
            return 'msaa-sample'
        return ''
    if e == 'DS':
        if r['gds']:
            return 'gds'
        if any(k in n for k in ('gws', 'consume', 'append', 'ordered', 'src2', '_nop', '_x2', 'b64', 'u64', 'i64', 'f64')) and 'write_b64' not in n and 'read_b64' not in n:
            return 'ds-unmodelled'
        if any(k in n for k in ('swizzle', 'permute')):
            return 'cross-lane (wave.rs)'
        return ''
    if e == 'FLAT':
        if r['seg'] != 2:
            return SEG.get(r['seg'], 'seg3') + '-segment'
        if r['saddr_off']:
            return 'global-vgpr-address'
        if '_x2' in n:
            return 'wide-atomic'
        return ''
    return ''


def form_key(r):
    e, n = r['enc'], r['name']
    attrs = []
    if e == 'MUBUF' or e == 'MTBUF':
        attrs += [k for k in ('offen', 'idxen') if r[k]]
        if e == 'MTBUF':
            attrs.append(f"fmt={r['fmt']}")
    elif e == 'MIMG':
        attrs.append('dim=' + DIMS[r['dim']])
        attrs.append(f"dmask={r['dmask']:x}")
        attrs += [k for k in ('unorm', 'r128', 'a16', 'd16', 'tfe', 'lwe') if r[k]]
        if r['nsa']:
            attrs.append(f"nsa={r['nsa']}")
    return e, n, ','.join(attrs)


# ------------------------------------------------------------------------------------------------ driver


def stage_slices(data, offset, wanted):
    """Like r30_w4_programs.parse but also returns each link's code slice and header regs."""
    r = r30.Cursor(data, offset)
    assert r.get(4) == b'SGD5'
    r.get(8)
    for _ in range(r.u32()):
        r.sized()
    r.sized()
    stages = []
    for _ in range(6):
        family = []
        for _ in range(r.u32()):
            name = r.name()
            r.get(1)
            n = r.u32()
            start = r.at
            r.at += n
            end = r.at
            key = struct.unpack('<Q', r.get(8))[0]
            r.get(0x90)
            r.sized()
            family.append((name, key, start, end))
        stages.append(family)
    rows = []
    for effect in range(r.u32()):
        name = r.name()
        r.u32()
        refs = [tuple(x[0] for x in struct.iter_unpack('<I', r.array(4))) for _ in range(6)]
        r.get(0x50)
        for pitch in (0x10, 0x18, 0x44, 0x24):
            r.array(pitch)
        techniques = r.array(4)
        passes = r.array(24)
        r.array(4)
        n = r.u32()
        if n != 0x80000000:
            r.get(n)
        r.sized()
        r.sized()
        for _ in range(r.u32() & 0x00ffffff):
            n = r.u32()
            r.get(4 if n == 0x80000000 else n)
        names = r.sized()
        if name.lower() not in wanted:
            continue
        for i, (word,) in enumerate(struct.iter_unpack('<I', techniques)):
            name_at, first, count = word & 0x7fff, (word >> 15) & 0x1ff, word >> 24
            tech = names[name_at:names.index(b'\0', name_at)].decode('ascii')
            selected = wanted[name.lower()]
            if selected is not None and tech not in selected:
                continue
            for v in range(count):
                at = (first + v) * 24
                selectors = passes[at:at + 6]
                families = (5,) if selectors[5] else range(5)
                for family in families:
                    sel = selectors[family]
                    if not sel:
                        continue
                    ordinal = refs[family][sel - 1]
                    pname, key, start, end = stages[family][ordinal]
                    hl, cl = struct.unpack_from('<II', data, start + 8)
                    code_at = start + 16 + hl
                    header = bytes(data[start + 16:code_at])
                    rows.append(dict(effect=name, technique=tech, variation=v, family=family, ordinal=ordinal,
                                     program=pname, key=f'{key:016x}', code=bytes(data[code_at:end]), header=header))
    return rows


def user_layout(h):
    """(user_start, user_end, srt_user_dword or None, srt_dwords, direct) from the AGC header (mirrors
    sv-effects decode_program): user table at +0x08, specials at +0x28 (user range at +0x14/+0x16)."""
    try:
        user = 0x08 + struct.unpack_from('<q', h, 0x08)[0]
        spec = 0x28 + struct.unpack_from('<q', h, 0x28)[0]
        us, ue = struct.unpack_from('<HH', h, spec + 0x14)
        dstart = user + struct.unpack_from('<q', h, user)[0]  # AGC array pointers are self-relative
        direct = [struct.unpack_from('<H', h, dstart + 2 * i)[0] for i in range(11)]
        srt = struct.unpack_from('<H', h, user + 0x2a)[0]
        return us, ue, (direct[1] if direct[1] != 0xffff else None), srt, direct
    except Exception:
        return None


def user_regs(header):
    """Number of user-data registers set in the AGC header's shader register list (0x2c0c.. / 0x2e40..)."""
    try:
        count = header[0x5c]
        at = 0x20 + struct.unpack_from('<Q', header, 0x20)[0]
        regs = [struct.unpack_from('<II', header, at + i * 8)[0] for i in range(count)]
    except Exception:
        return None
    best = 0
    for base in USER_BASES:
        k = sum(1 for r in regs if base <= r < base + 16)
        best = max(best, k)
    return best


def main():
    archive, out_tsv, forms_tsv = sys.argv[1:4]
    wanted_a = {'shadowsmartblit': {'copyDepthBlit', 'computeDepthCopy'},
                'weathering': {'Weathering', 'TiledWeathering', 'heightMap_esmGaussianHorizontal9Compute',
                               'heightMap_esmGaussianVertical9Compute', 'weatheringvolume_draw'},
                'instanceculling': {'Prop', 'Slod'}, 'texturecompression': None}
    wanted_b = {'scaleform_shaders_base': {'SF_VertexEAlpha', 'SF_TexTGCxformEAlphaDither'},
                'scaleform_shaders_base2': {'SF_BatchVertexCxformEAlpha'}}
    with open(archive, 'rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        rows = stage_slices(data, 0x40000, wanted_a) + stage_slices(data, 0xe980000, wanted_b)
    print('links', len(rows))
    seen = {}
    for r in rows:
        seen.setdefault((r['family'], r['key']), r)
    print('distinct programs (family,key)', len(seen))
    prog_rows = []
    form_prog = defaultdict(set)
    form_count = Counter()
    form_refusal = {}
    stops = Counter()
    samp_stats = Counter()
    srsrc_user = Counter()
    nregs = {}
    for (family, key), r in sorted(seen.items()):
        recs, stop, nbytes = decode_stage(r['code'])
        stops[stop.split(';')[0]] += 1
        if 'branch target' in stop or 'unreachable_decoded=0' not in stop:
            stops['reach-note'] += 1
        ur = user_regs(r['header'])
        nregs[(family, key)] = ur
        counts = Counter()
        for rec in recs:
            fk = form_key(rec)
            counts[fk] += 1
            form_count[fk] += 1
            form_prog[fk].add((family, key))
            form_refusal[fk] = refusal(rec)
            if rec['enc'] in ('MUBUF', 'MTBUF', 'MIMG') and ur is not None:
                base = rec['srsrc']
                n = 8 if rec['enc'] == 'MIMG' else 4
                srsrc_user['direct-range' if base + n <= ur else 'beyond-user-range'] += 1
            if rec['enc'] == 'MIMG' and rec.get('static_samp'):
                d = decode_samp(rec['static_samp'])
                samp_stats[(tuple(d['clamp']), d['mag'], d['min'], d['mip'], d['cmp'], d['border'], d['filter_mode'], d['force_unorm'])] += 1
            elif rec['enc'] == 'MIMG' and ('sample' in rec['name'] or 'gather' in rec['name']):
                samp_stats['dynamic-or-unrecovered'] += 1
        for (e, n, a), c in sorted(counts.items()):
            prog_rows.append((f'{family}-{r["ordinal"]}', r['key'], r['program'], r['effect'], e, n, a, c, stop, nbytes, ur))
    with open(out_tsv, 'w', encoding='utf-8', newline='') as f:
        f.write('program\tkey\tname\teffect\tenc\tmnemonic\tattrs\tcount\tsweep_stop\tswept_bytes\tuser_regs_heuristic\n')
        for row in prog_rows:
            f.write('\t'.join(str(x) for x in row) + '\n')
    with open(forms_tsv, 'w', encoding='utf-8', newline='') as f:
        f.write('enc\tmnemonic\tattrs\tprograms\tcount\trefusal\n')
        for fk, c in sorted(form_count.items(), key=lambda kv: (-len(form_prog[kv[0]]), kv[0])):
            f.write('\t'.join([fk[0], fk[1], fk[2], str(len(form_prog[fk])), str(c), form_refusal[fk] or '-']) + '\n')
    refused = Counter()
    for fk, c in form_count.items():
        if form_refusal[fk]:
            refused[form_refusal[fk]] += len(form_prog[fk])
    print('sweep stops', dict(stops))
    print('forms', len(form_count), 'refused forms', sum(1 for fk in form_count if form_refusal[fk]))
    print('refusal -> programs (sum)', dict(refused))
    print('srsrc heuristic', dict(srsrc_user))
    print('static sampler stats (clamp,mag,min,mip,cmp,border,filter_mode,force_unorm)->uses', dict(samp_stats))
    by_enc = Counter()
    for fk, c in form_count.items():
        by_enc[fk[0]] += c
    print('instructions by encoding', dict(by_enc))


if __name__ == '__main__':
    main()
