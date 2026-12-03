import struct, sys
forms = {}
for line in open(__import__('os').environ.get('GFX1013_FORMS', 'external/AnyPS5/tools/gfx1013_isa_forms.txt'), encoding='utf-8'):
    if not line.strip() or line.startswith('#'): continue
    p = line.split()
    if len(p) != 4 or not p[3].isdigit(): continue
    forms.setdefault((p[1], p[2]), {})[int(p[3])] = p[0].lower()

def nm(enc, form, op):
    return forms.get((enc, form), {}).get(op, f'{enc}.{form}#{op}')

def src(v, lit=None):
    if v <= 105: return f's{v}'
    if v == 106: return 'vcc_lo'
    if v == 107: return 'vcc_hi'
    if v == 124: return 'm0'
    if v == 126: return 'exec_lo'
    if v == 127: return 'exec_hi'
    if 128 <= v <= 192: return str(v - 128)
    if 193 <= v <= 208: return str(-(v - 192))
    fl = {240: '0.5', 241: '-0.5', 242: '1.0', 243: '-1.0', 244: '2.0', 245: '-2.0', 246: '4.0', 247: '-4.0', 248: '1/2pi'}
    if v in fl: return fl[v]
    if v == 255: return f'lit({lit:#x})' if lit is not None else 'lit'
    if v >= 256: return f'v{v-256}'
    return f'?{v}'

import struct as _st
def bf(u): return _st.unpack('<f',_st.pack('<I',u))[0]
def sdw(d):
    if d is None: return ''
    return f'  SDWA[src0=v{d&0xff} dst_sel={(d>>8)&7} dst_u={(d>>11)&3} clamp={(d>>13)&1} omod={(d>>14)&3} s0sel={(d>>16)&7} s0sext={(d>>19)&1} s0neg={(d>>20)&1} s0abs={(d>>21)&1} s1sel={(d>>24)&7} s1sext={(d>>27)&1} s1neg={(d>>28)&1} s1abs={(d>>29)&1} s0={(d>>23)&1}/s1={(d>>31)&1} VOPC-sdst={(d>>8)&0x7f}]'

def dis(code, base=0):
    w = struct.unpack('<%dI' % (len(code) // 4), code)
    i = 0
    out = []
    while i < len(w):
        a = w[i]; n = 1
        pc = base + i * 4
        def nxt():
            nonlocal n
            x = w[i + n]; n += 1; return x
        t = ''
        if a >> 23 == 0x17f:
            op = (a >> 16) & 0x7f; imm = a & 0xffff
            t = f'{nm("SOPP","base",op)} {imm:#x}'
        elif a >> 23 == 0x17d:
            op = (a >> 8) & 0xff
            s0 = a & 0xff
            lit = nxt() if s0 == 255 else None
            t = f'{nm("SOP1","base",op)} s{(a>>16)&0x7f}, {src(s0,lit)}'
        elif a >> 23 == 0x17e:
            op = (a >> 16) & 0x7f; s0 = a & 0xff; s1 = (a >> 8) & 0xff
            lit = nxt() if 255 in (s0, s1) else None
            t = f'{nm("SOPC","base",op)} {src(s0,lit)}, {src(s1,lit)}'
        elif a >> 28 == 0xb:
            op = (a >> 23) & 0x1f
            t = f'{nm("SOPK","base",op)} s{(a>>16)&0x7f}, {a&0xffff:#x}'
        elif a >> 30 == 2:
            op = (a >> 23) & 0x7f; s0 = a & 0xff; s1 = (a >> 8) & 0xff
            lit = nxt() if 255 in (s0, s1) else None
            t = f'{nm("SOP2","base",op)} s{(a>>16)&0x7f}, {src(s0,lit)}, {src(s1,lit)}'
        elif a >> 31 == 0 and (a >> 25) < 0x3e:
            op = (a >> 25) & 0x3f; s0 = a & 0x1ff
            lit = nxt() if s0 == 255 else None
            sd = nxt() if s0 == 249 else None
            if op in (32, 33): lit = nxt()
            t = f'{nm("VOP2","base",op)} v{(a>>17)&0xff}, {src(s0,lit) if op not in (32,33) else src(s0)}, v{(a>>9)&0xff}' + (f' K={lit:#010x}/{bf(lit)}' if op in (32,33) else '') + sdw(sd)
            if op in (24, 25) : t += '  ;(madmk/madak literal)'
        elif a >> 25 == 0x3f:
            op = (a >> 9) & 0xff; s0 = a & 0x1ff
            lit = nxt() if s0 == 255 else None
            sd = nxt() if s0 == 249 else None
            t = f'{nm("VOP1","base",op)} v{(a>>17)&0xff}, {src(s0,lit)}' + sdw(sd)
        elif a >> 25 == 0x3e:
            op = (a >> 17) & 0xff; s0 = a & 0x1ff
            lit = nxt() if s0 == 255 else None
            sd = nxt() if s0 == 249 else None
            t = f'{nm("VOPC","base",op)} {src(s0,lit)}, v{(a>>9)&0xff}' + sdw(sd)
        elif a >> 26 == 0x35:
            b = nxt()
            op = (a >> 16) & 0x3ff
            s = [b & 0x1ff, (b >> 9) & 0x1ff, (b >> 18) & 0x1ff]
            neg = b >> 29; om = (b >> 27) & 3
            name = nm('VOP3', 'base', op) if (('VOP3','base') in forms and op in forms[('VOP3','base')]) else (nm('VOPC','vop3',op) if op < 0x100 else (nm('VOP2','vop3',op) if op < 0x180 else nm('VOP1','vop3',op)))
            if op < 0x100: name = nm('VOPC', 'vop3', op)
            t = f'{name}_e64 d={a&0xff} abs={(a>>8)&7:x} clamp={(a>>15)&1} opsel={(a>>11)&15:x} ' + ', '.join(src(x) for x in s) + f' neg={neg:x} omod={om}'
        elif a >> 26 == 0x3d:
            b = nxt()
            op = (a >> 18) & 0xff
            t = f'{nm("SMEM","base",op)} sdata=s{(a>>6)&0x7f}, sbase=s{(a&0x3f)*2}, off={b&0x1fffff:#x} soff={src(b>>25)} glc={(a>>16)&1}'
        elif a >> 26 == 0x36:
            b = nxt()
            op = (a >> 18) & 0xff
            t = f'{nm("DS","base",op)} vdst=v{b>>24} addr=v{b&0xff} d0=v{(b>>8)&0xff} d1=v{(b>>16)&0xff} off0={a&0xff} off1={(a>>8)&0xff} gds={(a>>17)&1}'
        elif a >> 26 == 0x38:
            b = nxt()
            op = (a >> 18) & 0x7f
            t = f'{nm("MUBUF","base",op)} vdata=v{(b>>8)&0xff} vaddr=v{b&0xff} srsrc=s{((b>>16)&31)*4} soff={src(b>>24)} off={a&0xfff:#x} offen={(a>>12)&1} idxen={(a>>13)&1} glc={(a>>14)&1} dlc={(a>>15)&1} slc={(b>>22)&1} tfe={(b>>23)&1}'
        elif a >> 26 == 0x3c:
            b = nxt()
            op = ((a >> 18) & 0x7f) | ((a & 1) << 7)
            nsa = (a >> 1) & 3
            extra = ''
            if nsa:
                extra = f' nsa_ext={w[i+n]:#x}'
                n += 1
            t = f'{nm("MIMG","base",op)} vdata=v{(b>>8)&0xff} vaddr=v{b&0xff} srsrc=s{((b>>16)&31)*4} ssamp=s{((b>>21)&31)*4} dmask={(a>>8)&15:#x} dim={(a>>3)&7} unorm={(a>>12)&1} glc={(a>>13)&1} dlc={(a>>7)&1} slc={(a>>25)&1} r128={(a>>15)&1} a16={(a>>16)&1} d16={(a>>17)&1} lwe={(a>>17)&1} nsa={nsa}{extra} d16b={(b>>31)&1}'
        elif a >> 26 == 0x3e:
            b = nxt()
            t = f'exp en={a&15:x} tgt={(a>>4)&63} v{b&0xff},v{(b>>8)&0xff},v{(b>>16)&0xff},v{(b>>24)&0xff}'
        else:
            t = f'??? {a:08x}'
        raw = ' '.join(f'{w[i+k]:08x}' for k in range(n))
        out.append(f'{pc:04x}: {raw:<20} {t}')
        i += n
    return out

if __name__ == '__main__':
    code = open(sys.argv[1], 'rb').read()
    end = int(sys.argv[2], 16) if len(sys.argv) > 2 else len(code)
    print('\n'.join(dis(code[:end])))
