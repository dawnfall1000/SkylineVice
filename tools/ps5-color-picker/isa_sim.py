"""Single-lane (lane 0, exec bit 0) simulator of CS_Reduction phase 3, ISA 0x4B8..0x7F8.
Independent ground truth for the Rust CPU reference: it executes the original instruction
words (SDWA, VOP3, SOP2 masks, branches). Inputs: v0..v2 = rgb sums, v3 = count total (after
the row-15 add), v4..v6 = fallback colour (as computed at 0x478..0x4A4), the 9-dword record.
"""
import struct, sys
import numpy as np
f32 = np.float32
np.seterr(all='ignore')
def fb(x): return struct.unpack('<I', struct.pack('<f', float(x)))[0]
def bf(u): return f32(struct.unpack('<f', struct.pack('<I', int(u) & 0xffffffff))[0])
import os
CODE = open(os.environ['STAGE0_CODE'], 'rb').read()
W = struct.unpack('<%dI' % (len(CODE) // 4), CODE)
M32 = 0xffffffff; M64 = (1 << 64) - 1

class S:
    def __init__(s, rec, sums, fallback_rgb):
        s.v = [0] * 256; s.s = [0] * 128; s.vcc = 0; s.exec = 1; s.scc = 0
        s.rec = rec; s.out = None; s.g = 0
        for i in range(3): s.v[i] = fb(sums[i])
        s.v[3] = fb(sums[3])
        for i in range(3): s.v[4 + i] = fb(fallback_rgb[i])
        s.s[2] = 0  # group id 0: record 0
        s.v[26] = 0
        # flags used by the 0x490 compare (sets vcc): v3 > -v15 handled by caller via vcc
    def fl(s, code, lit=None):
        if code <= 105: return bf(s.s[code])
        if code == 106: return bf(s.vcc & M32)
        if code == 107: return bf((s.vcc >> 32) & M32)
        if code == 126: return bf(s.exec & M32)
        if 128 <= code <= 192: return f32(code - 128)   # inline integer constants used as floats only for 0
        if 193 <= code <= 208: return f32(-(code - 192))
        fl = {240: .5, 241: -.5, 242: 1., 243: -1., 244: 2., 245: -2., 246: 4., 247: -4.}
        if code in fl: return f32(fl[code])
        if code == 255: return bf(lit)
        if code >= 256: return bf(s.v[code - 256])
        raise Exception(code)
    def raw(s, code, lit=None):
        if code <= 105: return s.s[code]
        if code == 106: return s.vcc & M32
        if code == 107: return (s.vcc >> 32) & M32
        if code == 126: return s.exec & M32
        if code == 127: return (s.exec >> 32) & M32
        if 128 <= code <= 192: return code - 128
        if 193 <= code <= 208: return (-(code - 192)) & M32
        if code == 255: return lit
        if code >= 256: return s.v[code - 256]
        fl = {240: .5, 241: -.5, 242: 1., 243: -1., 244: 2., 245: -2., 246: 4., 247: -4.}
        if code in fl: return fb(fl[code])
        raise Exception(code)
    def wsgpr(s, code, val):
        val &= M32
        if code <= 105: s.s[code] = val
        elif code == 106: s.vcc = (s.vcc & ~M32) | val
        elif code == 107: s.vcc = (s.vcc & M32) | (val << 32)
        elif code == 126: s.exec = (s.exec & ~M32) | val
        else: raise Exception(code)
    def r64(s, code):
        if code == 106: return s.vcc
        if code == 126: return s.exec
        if code <= 104: return s.s[code] | (s.s[code + 1] << 32)
        if 128 <= code <= 192: return code - 128
        raise Exception(code)
    def w64(s, code, val):
        val &= M64
        if code == 106: s.vcc = val
        elif code == 126: s.exec = val
        elif code <= 104: s.s[code] = val & M32; s.s[code + 1] = val >> 32
        else: raise Exception(code)

def sdwa_src(s, field_val, vgpr_flag_sgpr, selc, neg, ab, lit=None):
    pass

def run(s, pc=0x4b8):
    def vsrc_float(code, lit):
        return s.fl(code, lit)
    steps = 0
    while True:
        steps += 1
        a = W[pc // 4]; n = 1; i4 = pc // 4
        def nxt():
            nonlocal n
            x = W[i4 + n]; n += 1; return x
        if a >> 23 == 0x17f:
            op = (a >> 16) & 0x7f; imm = a & 0xffff; simm = imm - 0x10000 if imm & 0x8000 else imm
            if op == 1: return
            tgt = pc + 4 + simm * 4
            take = {0x04: not s.scc, 0x05: bool(s.scc), 0x06: s.vcc == 0, 0x07: s.vcc != 0, 0x08: s.exec == 0, 0x09: s.exec != 0, 0x02: True}.get(op, False)
            # note: vccz/vccnz are 64-bit tests; only lane 0 bits are ever set here
            pc = tgt if take else pc + 4
            continue
        if a >> 23 == 0x17d:   # SOP1
            op = (a >> 8) & 0xff; s0 = a & 0xff; d = (a >> 16) & 0x7f
            lit = nxt() if s0 == 255 else None
            if op == 3: s.wsgpr(d, s.raw(s0, lit))
            elif op == 4: s.w64(d, s.r64(s0))
            elif op == 8: r = (~s.r64(s0)) & M64; s.w64(d, r); s.scc = int(r != 0)
            else: raise Exception(f'SOP1 {op} @{pc:x}')
        elif a >> 23 == 0x17e:  # SOPC
            op = (a >> 16) & 0x7f; s0 = a & 0xff; s1 = (a >> 8) & 0xff
            x, y = s.raw(s0), s.raw(s1)
            if op == 11: s.scc = int(x <= y)
            else: raise Exception(f'SOPC {op} @{pc:x}')
        elif a >> 28 == 0xb: raise Exception('SOPK')
        elif a >> 30 == 2:
            op = (a >> 23) & 0x7f; s0 = a & 0xff; s1 = (a >> 8) & 0xff; d = (a >> 16) & 0x7f
            lit = nxt() if 255 in (s0, s1) else None
            if op == 0x0e: r = s.raw(s0, lit) & s.raw(s1, lit); s.wsgpr(d, r); s.scc = int(r != 0)
            elif op == 0x11: r = s.r64(s0) | s.r64(s1); s.w64(d, r); s.scc = int(r != 0)
            elif op == 0x15: r = s.r64(s0) & ~s.r64(s1) & M64; s.w64(d, r); s.scc = int(r != 0)
            elif op == 0x0a: s.wsgpr(d, s.raw(s0, lit) if s.scc else s.raw(s1, lit))
            elif op == 0x0b: s.w64(d, s.r64(s0) if s.scc else s.r64(s1))
            elif op == 0x26: s.wsgpr(d, (s.raw(s0, lit) * s.raw(s1, lit)) & M32)
            else: raise Exception(f'SOP2 {op:#x} @{pc:x}')
        elif a >> 26 == 0x3d:   # SMEM
            b = nxt(); op = (a >> 18) & 0xff
            sdata = (a >> 6) & 0x7f; off = b & 0x1fffff; soff = b >> 25
            # s_buffer_load_* from the record (rec dwords, record 0) -- byte offset = imm + (soffset reg ? sgpr*...)
            if op < 8: pc += 4 * n; continue   # s_load_*: descriptor loads, not modelled
            nd = {8: 1, 9: 2, 10: 4, 11: 8, 12: 16}.get(op)
            if nd is None: raise Exception(f'SMEM op {op} @{pc:x}')
            # soffset (when present) is s2*36 / s12 = group*36 => record 0 => 0
            byte = off
            for k in range(nd):
                dw = s.rec[(byte >> 2) + k]
                s.wsgpr(sdata + k, dw)
        elif a >> 26 == 0x38:    # MUBUF store: packed colour in v1
            n = 2; s.out = s.v[1]; return
        elif a >> 25 == 0x3f:    # VOP1
            op = (a >> 9) & 0xff; s0 = a & 0x1ff; d = (a >> 17) & 0xff
            lit = nxt() if s0 == 255 else None
            x = s.fl(s0, lit); xr = s.raw(s0, lit)
            if op == 1: s.v[d] = xr
            elif op == 42: s.v[d] = fb(f32(1) / x)       # v_rcp_f32
            elif op == 39: s.v[d] = fb(np.log2(x))        # v_log_f32 (0x27)
            elif op == 37: s.v[d] = fb(np.exp2(x))        # v_exp_f32 (0x25)
            elif op in (17, 18, 19, 20):  # cvt_f32_ubyte0..3
                s.v[d] = fb(f32((xr >> (8 * (op - 17))) & 0xff))
            else: raise Exception(f'VOP1 {op} @{pc:x}')
        elif a >> 25 == 0x3e:    # VOPC
            op = (a >> 17) & 0xff; s0 = a & 0x1ff; v1 = (a >> 9) & 0xff
            lit = nxt() if s0 == 255 else None
            sdw = nxt() if s0 == 249 else None
            if sdw is not None:
                src0 = sdw & 0xff
                a_f = s.fl(src0) if (sdw >> 23) & 1 else bf(s.v[src0])
                a_f = f32(a_f)
                if (sdw >> 21) & 1: a_f = abs(a_f)
                if (sdw >> 20) & 1: a_f = -a_f
                b_f = bf(s.v[v1]) if not (sdw >> 31) & 1 else s.fl(v1)
                if (sdw >> 29) & 1: b_f = abs(b_f)
                if (sdw >> 28) & 1: b_f = -b_f
                sd = (sdw >> 15) & 1; sdst = (sdw >> 8) & 0x7f
            else:
                a_f = s.fl(s0, lit); b_f = bf(s.v[v1]); sd = 0
            cmp = {1: a_f < b_f, 2: a_f == b_f, 3: a_f <= b_f, 4: a_f > b_f, 5: a_f != b_f, 6: a_f >= b_f}[op - 0] if 1 <= op <= 6 else None
            if cmp is None: raise Exception(f'VOPC {op:x} @{pc:x}')
            if sd: s.w64(sdst, int(bool(cmp)))
            else: s.vcc = int(bool(cmp))
        elif a >> 31 == 0:   # VOP2
            op = (a >> 25) & 0x3f; s0 = a & 0x1ff; v1 = (a >> 9) & 0xff; d = (a >> 17) & 0xff
            lit = nxt() if s0 == 255 else None
            sdw = nxt() if s0 == 249 else None
            if op in (32, 33): k = nxt()
            if sdw is not None:
                src0 = sdw & 0xff
                x = s.fl(src0) if (sdw >> 23) & 1 else bf(s.v[src0])
                x = f32(x)
                if (sdw >> 21) & 1: x = abs(x)
                if (sdw >> 20) & 1: x = -x
                y = s.fl(v1) if (sdw >> 31) & 1 else bf(s.v[v1])
                if (sdw >> 29) & 1: y = abs(y)
                if (sdw >> 28) & 1: y = -y
                clamp = (sdw >> 13) & 1
            else:
                x = s.fl(s0, lit); y = bf(s.v[v1]); clamp = 0
            if op == 1:  # cndmask: vcc ? src1 : src0
                r = y if (s.vcc & 1) else x
            elif op == 3: r = f32(x + y)
            elif op == 4: r = f32(x - y)
            elif op == 8: r = f32(x * y)
            elif op == 15: r = np.minimum(x, y) if not (np.isnan(x) or np.isnan(y)) else (y if np.isnan(x) else x)
            elif op == 16: r = np.maximum(x, y) if not (np.isnan(x) or np.isnan(y)) else (y if np.isnan(x) else x)
            elif op == 31:  # v_mac_f32: d = x*y + d
                r = f32(f32(x * y) + bf(s.v[d]))
            elif op == 32: r = f32(f32(x * bf(k)) + y)       # madmk: d = s0*K + s1
            elif op == 33: r = f32(f32(x * y) + bf(k))       # madak: d = s0*s1 + K
            else: raise Exception(f'VOP2 {op} @{pc:x}')
            if clamp:
                r = f32(0) if np.isnan(r) else f32(min(max(r, 0), 1))
            s.v[d] = fb(r)
        elif a >> 26 == 0x35:   # VOP3
            b = nxt(); op = (a >> 16) & 0x3ff; d = a & 0xff
            srcs = [b & 0x1ff, (b >> 9) & 0x1ff, (b >> 18) & 0x1ff]
            lit = None
            if 255 in srcs: lit = nxt()
            neg = b >> 29
            if op == 0x101:   # v_cndmask_b32_e64: mask in src2 (sgpr pair)
                m = s.r64(srcs[2]) & 1
                x = s.raw(srcs[0], lit); y = s.raw(srcs[1], lit)
                s.v[d] = y if m else x
            elif op == 0x141:   # v_mad_f32
                xs = [s.fl(c, lit) for c in srcs]
                r = f32(f32(xs[0] * xs[1]) + xs[2])
                s.v[d] = fb(r)
            elif op == 0x15e:   # v_cvt_pk_u8_f32
                x = s.fl(srcs[0], lit); sel = s.raw(srcs[1], lit) & 3; base = s.raw(srcs[2], lit)
                if np.isnan(x) or x <= 0: byte = 0
                elif x >= 255: byte = 255
                else: byte = int(np.rint(x))   # round half even
                s.v[d] = (base & ~(0xff << (8 * sel)) & M32) | (byte << (8 * sel))
            else: raise Exception(f'VOP3 {op:x} @{pc:x}')
        else:
            raise Exception(f'enc {a:08x} @{pc:x}')
        pc += 4 * n
        if steps > 5000: raise Exception('loop')
    return

def final(sums, has, rec, fallback_rgb):
    s = S(rec, sums, fallback_rgb)
    s.vcc = int(has)
    run(s, 0x4b8 if has else 0x780)
    return s
