# GPU-free byte check for the r34-a1 NGG passthrough lowering model (mirror of crates/sv-shader/src/ngg.rs).
# usage: python -I tools/census/r34_a1_ngg_check.py <dir with *-0-*.code ISA blobs extracted from target/shader-cache/r31/in/*.sga> external/AnyPS5/tools/gfx1013_isa_forms.txt
# Byte check only (no GPU, no title): prologue match + conservative dead-register proof per family-0 stage.
import struct, sys, glob, os

forms = {}
for line in open(sys.argv[2], encoding='utf-8'):
    if not line.strip() or line.startswith('#'): continue
    p = line.split()
    if len(p) != 4 or not p[3].isdigit(): continue
    forms.setdefault((p[1], p[2]), {})[int(p[3])] = p[0].lower()

def classify(w, w1):
    t9 = w >> 23
    if t9 == 0x17d: enc, op = 'SOP1', (w >> 8) & 0xff
    elif t9 == 0x17e: enc, op = 'SOPC', (w >> 16) & 0x7f
    elif t9 == 0x17f: enc, op = 'SOPP', (w >> 16) & 0x7f
    elif w >> 28 == 0xb: enc, op = 'SOPK', (w >> 23) & 0x1f
    elif w >> 30 == 2: enc, op = 'SOP2', (w >> 23) & 0x7f
    elif w >> 31 == 0:
        if w >> 25 == 0x3f: enc, op = 'VOP1', (w >> 9) & 0xff
        elif w >> 25 == 0x3e: enc, op = 'VOPC', (w >> 17) & 0xff
        else: enc, op = 'VOP2', (w >> 25) & 0x3f
    else:
        m = {0x35: 'VOP3', 0x33: 'VOP3P', 0x3d: 'SMEM', 0x38: 'MUBUF', 0x3a: 'MTBUF', 0x3c: 'MIMG', 0x36: 'DS', 0x37: 'FLAT', 0x3e: 'EXP', 0x32: 'VINTRP'}
        enc = m.get(w >> 26)
        if enc is None: return None
        op = {'VOP3': (w >> 16) & 0x3ff, 'VOP3P': (w >> 16) & 0x7f, 'SMEM': (w >> 18) & 0xff, 'MUBUF': (w >> 18) & 0xff,
              'MTBUF': (w >> 16) & 7, 'MIMG': ((w >> 18) & 0x7f) | ((w & 1) << 7), 'DS': (w >> 18) & 0xff,
              'FLAT': (w >> 18) & 0x7f, 'EXP': 0, 'VINTRP': (w >> 16) & 3}[enc]
    base = 2 if enc in ('SMEM', 'MUBUF', 'MTBUF', 'MIMG', 'DS', 'FLAT', 'EXP', 'VOP3', 'VOP3P') else 1
    s0 = w & 0x1ff
    if enc == 'SOP1': ex = int(w & 0xff == 255)
    elif enc in ('SOPC', 'SOP2'): ex = int(w & 0xff == 255 or (w >> 8) & 0xff == 255)
    elif enc == 'SOPK': ex = int(op == 0x14)
    elif enc in ('VOP1', 'VOPC'): ex = int(s0 in (255, 250, 249, 233, 234))
    elif enc == 'VOP2': ex = int(s0 in (255, 250, 249, 233, 234)) + int(op in (0x20, 0x21, 0x2c, 0x2d))
    elif enc in ('VOP3', 'VOP3P'): ex = int(any((w1 >> (9 * k)) & 0x1ff == 255 for k in range(3)))
    elif enc == 'MIMG': ex = (w >> 1) & 3
    else: ex = 0
    return enc, op, base + ex

FORMNAME = {'SOP1': ('SOP1', 'base'), 'SOP2': ('SOP2', 'base'), 'SOPK': ('SOPK', 'base'), 'SOPC': ('SOPC', 'base'), 'SOPP': ('SOPP', 'base'),
            'SMEM': ('SMEM', 'base'), 'VOP1': ('VOP1', 'base'), 'VOP2': ('VOP2', 'base'), 'VOPC': ('VOPC', 'base'), 'VOP3': ('VOP3', 'base'),
            'VOP3P': ('VOP3P', 'base'), 'DS': ('DS', 'base'), 'MUBUF': ('MUBUF', 'base'), 'MTBUF': ('MTBUF', 'base'), 'MIMG': ('MIMG', 'base'),
            'FLAT': ('FLAT', 'base'), 'EXP': ('EXP', 'base'), 'VINTRP': ('VINTRP', 'base')}

def name_of(enc, op, w):
    if enc == 'EXP': return 'exp'
    if enc == 'FLAT':
        seg = (w >> 14) & 3
        for f in (('FLAT', 'base'), ('FLAT', 'global'), ('FLAT', 'scratch')):
            pass
    if enc == 'VOP3':
        keys = [('VOP3', 'base'), ('VOP2', 'vop3'), ('VOP1', 'vop3'), ('VOPC', 'vop3')]
    elif enc == 'FLAT':
        keys = [(('FLAT', 'SCRATCH', 'GLOBAL', 'FLAT')[(w >> 14) & 3], 'base')]
    else:
        keys = [k for k in forms if k[0] == enc and k[1] == 'base']
    for k in keys:
        n = forms[k].get(op)
        if n: return n
    return None

def decode(code):
    ws = struct.unpack('<%dI' % (len(code) // 4), code)
    out = []; at = 0
    while at < len(ws):
        c = classify(ws[at], ws[at + 1] if at + 1 < len(ws) else 0)
        if not c: break
        enc, op, n = c
        nm = name_of(enc, op, ws[at])
        if nm is None: break
        if at + n > len(ws): break
        out.append(dict(pc=at * 4, enc=enc, op=op, name=nm, w=list(ws[at:at + n]) + [0] * 5))
        at += n
    return out

PROLOGUE = [
    (0x93ebff03, 0x00080008),  # s_bfe_u32 vcc_hi, s3, 0x80008
    (0x8700ff03, 0x000000ff),  # s_and_b32 s0, s3, 0xff
    (0x8f6a8c6b, None),        # s_lshl_b32 vcc_lo, vcc_hi, 12
    (0x887c6a00, None),        # s_or_b32 m0, s0, vcc_lo
    (0xbf800000, None),        # s_nop 0
    (0xbf900009, None),        # s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)
    (0x81ea6bc0, None),        # s_sub_i32 vcc_lo, 64, vcc_hi
    (0x90fe6ac1, None),        # s_lshr_b64 exec, -1, vcc_lo
    (0xf8000941, 0x00000000),  # exp prim v0, off, off, off done
    (0x81ea00c0, None),        # s_sub_i32 vcc_lo, 64, s0
    (0xbf8cff0f, None),        # s_waitcnt expcnt(0)  (lgkm/vm untouched)
    (0x90fe6ac1, None),        # s_lshr_b64 exec, -1, vcc_lo
]

def match_prologue(ins):
    k = 0
    if ins and ins[0]['name'] == 's_inst_prefetch': k = 1
    for j, (a, b) in enumerate(PROLOGUE):
        i = ins[k + j] if k + j < len(ins) else None
        if i is None or i['w'][0] != a or (b is not None and i['w'][1] != b): return None
    return k + len(PROLOGUE) - 1  # index of the last prologue instruction

WIDE = lambda n: n.endswith('_b64') or n.endswith('_u64') or n.endswith('_i64') or n.endswith('_f64')
ALL = 'ALL'

def sgpr_src(raw, n=1):
    if raw < 128 and raw != 125: return set(range(raw, raw + n))
    return set()

def vop3_nsrc(i):
    op = i['op']; n = i['name']
    if i['enc'] == 'VOP3P':
        return 2 if n.startswith('v_pk_') and not ('mad' in n or 'fma' in n) else 3
    if op < 0x100: return 2
    if op < 0x140: return 3 if n in ('v_cndmask_b32', 'v_add_co_ci_u32', 'v_sub_co_ci_u32', 'v_subrev_co_ci_u32', 'v_mac_f32', 'v_fmac_f32', 'v_mac_legacy_f32', 'v_fmac_legacy_f32', 'v_mac_f16', 'v_fmac_f16') else 2
    if 0x180 <= op < 0x200: return 1
    TWO = ('v_readlane_b32', 'v_writelane_b32', 'v_ldexp_f32', 'v_bfm_b32', 'v_bcnt_u32_b32', 'v_mbcnt_lo_u32_b32', 'v_mbcnt_hi_u32_b32',
           'v_lshlrev_b64', 'v_lshrrev_b64', 'v_ashrrev_i64', 'v_mul_lo_u32', 'v_mul_hi_u32', 'v_mul_hi_i32', 'v_cvt_pk_u16_u32', 'v_cvt_pk_i16_i32',
           'v_cvt_pknorm_i16_f32', 'v_cvt_pknorm_u16_f32', 'v_cvt_pknorm_i16_f16', 'v_cvt_pknorm_u16_f16', 'v_add_nc_u16', 'v_sub_nc_u16', 'v_mul_lo_u16',
           'v_lshlrev_b16', 'v_lshrrev_b16', 'v_ashrrev_i16', 'v_max_u16', 'v_max_i16', 'v_min_u16', 'v_min_i16', 'v_add_nc_i16', 'v_sub_nc_i16',
           'v_add_nc_i32', 'v_sub_nc_i32', 'v_pack_b32_f16', 'v_trig_preop_f64', 'v_ldexp_f64', 'v_add_f64', 'v_mul_f64', 'v_min_f64', 'v_max_f64',
           'v_add_co_u32', 'v_sub_co_u32', 'v_subrev_co_u32', 'v_readfirstlane_b32')
    return 2 if n in TWO else 3

PARTIAL_DST = ('v_mac_f32', 'v_fmac_f32', 'v_mac_legacy_f32', 'v_fmac_legacy_f32', 'v_mac_f16', 'v_fmac_f16', 'v_writelane_b32', 'v_dot2c_f32_f16', 'v_dot4c_i32_i8')

def access(i):
    """(sgpr_reads, vgpr_reads, sgpr_writes, vgpr_writes[full], writes_exec, scc_read, scc_write). reads may be ALL."""
    e, n, w = i['enc'], i['name'], i['w']
    w0, w1 = w[0], w[1]
    sr, vr, sw, vw = set(), set(), set(), set()
    scc_r = scc_w = False
    if e == 'SOP1':
        wide_src = WIDE(n)
        if n == 's_getpc_b64': sw |= {(w0 >> 16) & 0x7f, ((w0 >> 16) & 0x7f) + 1}
        elif n in ('s_movrels_b32', 's_movrels_b64', 's_movreld_b32', 's_movreld_b64', 's_movrelsd_2_b32'): return None
        else:
            sr |= sgpr_src(w0 & 0xff, 2 if wide_src else 1)
            if 'saveexec' in n or n.startswith('s_andn1_wrexec') or n.startswith('s_andn2_wrexec'): sr |= {126, 127}
            if n.startswith('s_cmov'): scc_r = True
            d = (w0 >> 16) & 0x7f
            if not n.startswith('s_cmov') and n not in ('s_setpc_b64', 's_rfe_b64'):
                dw = 2 if n in ('s_mov_b64', 's_not_b64', 's_wqm_b64', 's_brev_b64', 's_swappc_b64', 's_quadmask_b64', 's_bitreplicate_b64_b32') else 1
                if 'saveexec' in n: dw = 2; sw |= {126, 127}
                if d != 125: sw |= set(range(d, d + dw))
            scc_w = n.startswith(('s_not', 's_wqm', 's_quadmask', 's_bcnt', 's_abs', 's_and_saveexec', 's_or_saveexec', 's_xor_saveexec', 's_andn2_saveexec', 's_orn2_saveexec', 's_nand_saveexec', 's_nor_saveexec', 's_xnor_saveexec'))
    elif e in ('SOP2', 'SOPC'):
        a, b = w0 & 0xff, (w0 >> 8) & 0xff
        wa = 2 if WIDE(n) else 1
        wb = 1 if (n.startswith(('s_lshl_b64', 's_lshr_b64', 's_ashr_i64', 's_bfe_u64', 's_bfe_i64', 's_bitcmp')) or not WIDE(n)) else 2
        if n == 's_bfm_b64': wa = wb = 1
        sr |= sgpr_src(a, wa) | sgpr_src(b, wb)
        if n.startswith(('s_cselect', 's_addc', 's_subb')): scc_r = True
        if e == 'SOP2':
            d = (w0 >> 16) & 0x7f
            dw = 2 if (WIDE(n) and not n.startswith('s_bfm_b64') ) or n == 's_bfm_b64' else 1
            if d != 125: sw |= set(range(d, d + dw))
            scc_w = n.startswith(('s_add', 's_sub', 's_and', 's_or', 's_xor', 's_andn2', 's_orn2', 's_nand', 's_nor', 's_xnor', 's_lshl', 's_lshr', 's_ashr', 's_bfe', 's_min', 's_max', 's_absdiff'))
        else:
            scc_w = True
    elif e == 'SOPK':
        d = (w0 >> 16) & 0x7f
        if n == 's_movk_i32': sw.add(d)
        elif n == 's_cmovk_i32': scc_r = True
        elif n in ('s_addk_i32', 's_mulk_i32'): sr |= sgpr_src(d); sw.add(d); scc_w = n == 's_addk_i32'
        elif n == 's_getreg_b32': sw.add(d)
        elif n == 's_call_b64': sw |= {d, d + 1}
        else:
            sr |= sgpr_src(d)
            if n.startswith('s_cmpk'): scc_w = True
    elif e == 'SOPP':
        if n in ('s_cbranch_vccz', 's_cbranch_vccnz'): sr |= {106, 107}
        elif n in ('s_cbranch_execz', 's_cbranch_execnz'): sr |= {126, 127}
        elif n in ('s_cbranch_scc0', 's_cbranch_scc1'): scc_r = True
        elif n in ('s_sendmsg', 's_sendmsghalt', 's_ttracedata'): sr.add(124)
    elif e == 'SMEM':
        op = (w0 >> 18) & 0xff
        sbase = (w0 & 0x3f) * 2; sdata = (w0 >> 6) & 0x7f; soff = (w1 >> 25) & 0x7f
        nb = 4 if 0x08 <= op <= 0x0c or 0x40 <= op <= 0x6f else 2
        sr |= set(range(sbase, sbase + nb))
        if soff != 125: sr |= sgpr_src(soff)
        if op <= 0x04: sw |= set(range(sdata, sdata + [1, 2, 4, 8, 16][op]))
        elif 0x08 <= op <= 0x0c: sw |= set(range(sdata, sdata + [1, 2, 4, 8, 16][op - 8]))
        elif op in (0x10, 0x11, 0x12, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a) or 0x40 <= op <= 0x6f: sr |= set(range(sdata, sdata + 4))
    elif e in ('VOP1', 'VOP2', 'VOPC'):
        s0 = w0 & 0x1ff; vsrc1 = (w0 >> 9) & 0xff; vdst = (w0 >> 17) & 0xff
        sdwa = s0 == 249; dpp = s0 in (250, 233, 234)
        if n.startswith(('v_movrel', 'v_swaprel')): return None
        if sdwa:
            d = w[1]
            if (d >> 23) & 1: sr |= sgpr_src(d & 0xff)
            else: vr.add(d & 0xff)
            if e != 'VOP1':
                if (d >> 31) & 1: sr |= sgpr_src(vsrc1)
                else: vr.add(vsrc1)
        elif dpp:
            vr.add(w[1] & 0xff)
            if e != 'VOP1': vr.add(vsrc1)
        else:
            if s0 >= 256: vr.add(s0 - 256)
            else: sr |= sgpr_src(s0, 2 if WIDE(n) else 1)
            if e != 'VOP1': vr.add(vsrc1)
        if WIDE(n) and not sdwa and not dpp:
            if s0 >= 256: vr.add(s0 - 255)
            if e != 'VOP1': vr.add(vsrc1 + 1)
        if e == 'VOP2' and n in ('v_cndmask_b32', 'v_add_co_ci_u32', 'v_sub_co_ci_u32', 'v_subrev_co_ci_u32'): sr |= {106, 107}
        sr |= {126, 127}
        if e == 'VOPC':
            if n.startswith('v_cmpx'): sw |= {126, 127}
            elif sdwa and (w[1] >> 15) & 1: sw |= sgpr_src((w[1] >> 8) & 0x7f, 2)
            else: sw |= {106, 107}
        elif n == 'v_readfirstlane_b32':
            sw.add(vdst)
        else:
            sdwa_partial = sdwa and ((w[1] >> 8) & 7) != 6
            partial = sdwa_partial or dpp or n in PARTIAL_DST or n.endswith(('16', '_f16', '_u16', '_i16', '_b16')) or 'pk' in n
            if e == 'VOP2' and n in ('v_add_co_ci_u32', 'v_sub_co_ci_u32', 'v_subrev_co_ci_u32'): sw |= {106, 107}
            if partial: vr.add(vdst)
            else:
                vw.add(vdst)
                if WIDE(n): vw.add(vdst + 1)
    elif e in ('VOP3', 'VOP3P'):
        ns = vop3_nsrc(i)
        lit = None
        for k in range(ns):
            raw = (w1 >> (9 * k)) & 0x1ff
            width = 2 if (WIDE(n) or (k == 2 and n in ('v_cndmask_b32', 'v_add_co_ci_u32', 'v_sub_co_ci_u32', 'v_subrev_co_ci_u32', 'v_div_fmas_f32', 'v_div_fmas_f64'))) else 1
            if raw >= 256: vr |= set(range(raw - 256, raw - 256 + width))
            else: sr |= sgpr_src(raw, width)
        if n in ('v_div_fmas_f32', 'v_div_fmas_f64'): sr |= {106, 107}
        if n.startswith(('v_movrel', 'v_swaprel', 'v_interp')): return None
        sr |= {126, 127}
        vdst = w0 & 0xff
        if i['enc'] == 'VOP3' and i['op'] < 0x100:
            if n.startswith('v_cmpx'): sw |= {126, 127}
            elif vdst != 125: sw |= {vdst, vdst + 1}
        elif n in ('v_readlane_b32', 'v_readfirstlane_b32'):
            sw.add(vdst)
        else:
            if n in ('v_add_co_u32', 'v_sub_co_u32', 'v_subrev_co_u32', 'v_add_co_ci_u32', 'v_sub_co_ci_u32', 'v_subrev_co_ci_u32', 'v_div_scale_f32', 'v_div_scale_f64', 'v_mad_u64_u32', 'v_mad_i64_i32'):
                sd = (w0 >> 8) & 0x7f
                if sd != 125: sw |= {sd, sd + 1}
            opsel = (w0 >> 11) & 0xf
            partial = n in PARTIAL_DST or n.endswith(('16', '_f16', '_u16', '_i16', '_b16')) or 'pk' in n or 'mix' in n or opsel & 8 or i['enc'] == 'VOP3P'
            if partial: vr.add(vdst)
            else:
                vw.add(vdst)
                if WIDE(n) or n in ('v_mad_u64_u32', 'v_mad_i64_i32'): vw.add(vdst + 1)
    elif e in ('MUBUF', 'MTBUF'):
        offen = (w0 >> 12) & 1; idxen = (w0 >> 13) & 1; lds = (w0 >> 16) & 1 if e == 'MUBUF' else 0
        vaddr = w1 & 0xff; vdata = (w1 >> 8) & 0xff; srsrc = ((w1 >> 16) & 0x1f) * 4; soff = (w1 >> 24) & 0xff
        sr |= set(range(srsrc, srsrc + 4)) | sgpr_src(soff) | {126, 127}
        if lds: sr.add(124)
        if offen or idxen: vr |= set(range(vaddr, vaddr + (2 if offen and idxen else 1)))
        store = 'store' in n or 'atomic' in n
        cnt = 4
        for suf, c in (('_xyzw', 4), ('_xyz', 3), ('_xy', 2), ('_x', 1), ('dwordx4', 4), ('dwordx3', 3), ('dwordx2', 2), ('dword', 1)):
            if n.endswith(suf): cnt = c; break
        if store: vr |= set(range(vdata, vdata + cnt))
        elif 'd16' in n or 'byte' in n or 'short' in n or (w1 >> 23) & 1 or lds: vr |= set(range(vdata, vdata + cnt))  # partial / tfe
        else: vw |= set(range(vdata, vdata + cnt))
    elif e == 'MIMG':
        srsrc = ((w1 >> 16) & 0x1f) * 4; ssamp = ((w1 >> 21) & 0x1f) * 4
        sr |= set(range(srsrc, srsrc + (4 if (w0 >> 15) & 1 else 8))) | {126, 127}
        if any(k in n for k in ('sample', 'gather', 'get_lod')): sr |= set(range(ssamp, ssamp + 4))
        vaddr0 = w1 & 0xff
        vr |= set(range(vaddr0, vaddr0 + 13))
        for k in range((w0 >> 1) & 3):
            vr |= {(w[2 + k] >> s) & 0xff for s in (0, 8, 16, 24)}
        vdata = (w1 >> 8) & 0xff
        vr |= set(range(vdata, vdata + 5))  # conservative (stores/partial/tfe)
    elif e == 'DS':
        sr |= {124, 126, 127}
        vr |= {w1 & 0xff, (w1 >> 8) & 0xff, (w1 >> 16) & 0xff}
        vr |= {(w1 & 0xff) + 1, ((w1 >> 8) & 0xff) + 1, ((w1 >> 16) & 0xff) + 1}
    elif e == 'FLAT':
        seg = (w0 >> 14) & 3; saddr = (w1 >> 16) & 0x7f
        if seg != 0 and saddr not in (125, 127): sr |= {saddr, saddr + 1}
        sr |= {126, 127}
        a = w1 & 0xff
        vr |= {a, a + 1}
        d = (w1 >> 8) & 0xff
        vr |= set(range(d, d + 4))
    elif e == 'EXP':
        en = w0 & 0xf; compr = (w0 >> 10) & 1
        srcs = [(w1 >> s) & 0xff for s in (0, 8, 16, 24)]
        sr |= {126, 127}
        if compr:
            if en & 3: vr.add(srcs[0])
            if en & 12: vr.add(srcs[1])
        else:
            for k in range(4):
                if en >> k & 1: vr.add(srcs[k])
    else:
        return None
    return sr, vr, sw, vw, scc_r, scc_w

def blocks_of(ins):
    idx = {x['pc']: k for k, x in enumerate(ins)}
    lead = {0}
    for k, x in enumerate(ins):
        if x['enc'] == 'SOPP' and (x['name'] == 's_branch' or x['name'].startswith('s_cbranch')):
            t = x['pc'] + 4 + 4 * (((x['w'][0] & 0xffff) ^ 0x8000) - 0x8000)
            if t in idx: lead.add(idx[t])
            lead.add(k + 1)
        elif x['name'] in ('s_endpgm',):
            lead.add(k + 1)
    starts = sorted(s for s in lead if s < len(ins))
    return [(s, (starts[j + 1] if j + 1 < len(starts) else len(ins)) - 1) for j, s in enumerate(starts)]

def reachable(ins):
    idx = {x['pc']: k for k, x in enumerate(ins)}
    seen = set(); work = [0]
    while work:
        k = work.pop()
        if k >= len(ins) or k in seen: continue
        seen.add(k)
        x = ins[k]
        if x['name'] == 's_endpgm': continue
        if x['enc'] == 'SOPP' and (x['name'] == 's_branch' or x['name'].startswith('s_cbranch')):
            t = x['pc'] + 4 + 4 * (((x['w'][0] & 0xffff) ^ 0x8000) - 0x8000)
            work.append(idx[t])
            if x['name'] == 's_branch': continue
        work.append(k + 1)
    return seen

DEAD_S = [0, 1, 2, 3, 4, 5, 6, 7, 106, 107, 124]

def check(ins, es_cnt=3):
    last = match_prologue(ins)
    if last is None: return 'no-prologue', None
    reach = reachable(ins)
    dead_v = [0, 1, 2, 3, 4, 6, 7] + ([] if es_cnt >= 3 else [8])
    blk = next(b for b in blocks_of(ins) if b[0] <= last <= b[1])
    pending_s = set(DEAD_S); pending_v = set(dead_v); fails = []
    scc_pending = False  # SCC := 1 is exact (exec = live != 0)
    exec_full = True
    for k in range(last + 1, blk[1] + 1):
        a = access(ins[k])
        if a is None:
            fails.append(('unknown', ins[k]['pc'], ins[k]['name'])); break
        sr, vr, sw, vw, _, _ = a
        for r in sorted(pending_s & sr): fails.append(('s%d' % r, ins[k]['pc'], ins[k]['name']))
        pending_s -= sr
        pending_s -= sw
        for r in sorted(pending_v & vr): fails.append(('v%d' % r, ins[k]['pc'], ins[k]['name']))
        pending_v -= vr
        if exec_full: pending_v -= vw
        if 126 in sw or 127 in sw: exec_full = False
    # rest of the program
    rest = [k for k in sorted(reach) if k > last and not (blk[0] <= k <= blk[1])]
    for k in rest:
        a = access(ins[k])
        if a is None:
            if pending_s or pending_v: fails.append(('unknown', ins[k]['pc'], ins[k]['name']))
            continue
        sr, vr = a[0], a[1]
        for r in sorted(pending_s & sr): fails.append(('s%d' % r, ins[k]['pc'], ins[k]['name']))
        for r in sorted(pending_v & vr): fails.append(('v%d' % r, ins[k]['pc'], ins[k]['name']))
    # user SGPR window and system values read later
    uses_v8 = any((access(ins[k]) or (set(), set()))[1] & {8} for k in reach if k > last)
    return ('ok' if not fails else 'FAIL'), dict(fails=fails, uses_v8=uses_v8)

if __name__ == '__main__':
    res = {}
    for p in sorted(glob.glob(os.path.join(sys.argv[1], '*-0-*.code'))):
        code = open(p, 'rb').read()
        ins = decode(code)
        st, info = check(ins)
        nm = os.path.basename(p)[:-5]
        res[nm] = (st, info)
        print(st, nm, info['fails'][:4] if info else '', 'v8' if info and info['uses_v8'] else '')
    print('summary', {s: sum(1 for v in res.values() if v[0] == s) for s in set(v[0] for v in res.values())})
