"""RDNA2 (gfx10.3) instruction-length walker and BVH/ray-query scanner (dev tool).
Reads dumped FXDB compute payloads; prints per-pass encoding histogram and MIMG details."""
import sys, struct, collections, glob, os

def length(w, nxt):
    """return (encoding, dwords) for instruction starting with dword w; nxt is following dword or None"""
    lit = 0
    top9 = w >> 23
    if top9 == 0x17D: # SOP1
        return 'SOP1', 1 + (1 if (w & 0xff) == 255 else 0)
    if top9 == 0x17E:
        return 'SOPC', 1 + (1 if (w & 0xff) == 255 or ((w >> 8) & 0xff) == 255 else 0)
    if top9 == 0x17F:
        return 'SOPP', 1
    if (w >> 28) == 0xB:
        return 'SOPK', 1 + (1 if ((w >> 23) & 0x1f) == 0x14 else 0)  # s_setreg_imm32_b32 has literal
    if (w >> 30) == 2:
        return 'SOP2', 1 + (1 if (w & 0xff) == 255 or ((w >> 8) & 0xff) == 255 else 0)
    if (w >> 25) == 0x3F:
        s0 = w & 0x1ff
        return 'VOP1', 1 + (1 if s0 in (255, 250, 249, 233, 234) else 0)
    if (w >> 25) == 0x3E:
        s0 = w & 0x1ff
        return 'VOPC', 1 + (1 if s0 in (255, 250, 249, 233, 234) else 0)
    if (w >> 31) == 0:
        s0 = w & 0x1ff
        op = (w >> 25) & 0x3f
        n = 1 + (1 if s0 in (255, 250, 249, 233, 234) else 0)
        if op in (0x17, 0x18, 0x37, 0x38):
            n += 1
        return 'VOP2', n
    t6 = w >> 26
    if t6 == 0x35 or t6 == 0x33:
        # VOP3 / VOP3P: second dword holds sources
        if nxt is None: return 'VOP3', 2
        s0 = nxt & 0x1ff; s1 = (nxt >> 9) & 0x1ff; s2 = (nxt >> 18) & 0x1ff
        return ('VOP3' if t6 == 0x35 else 'VOP3P'), 2 + (1 if 255 in (s0, s1, s2) else 0)
    if t6 == 0x32: return 'VINTRP', 1
    if t6 == 0x36: return 'DS', 2
    if t6 == 0x37: return 'FLAT', 2
    if t6 == 0x38: return 'MUBUF', 2
    if t6 == 0x3A: return 'MTBUF', 2
    if t6 == 0x3D: return 'SMEM', 2
    if t6 == 0x3E: return 'EXP', 2
    if t6 == 0x3C:
        return 'MIMG', 2 + ((w >> 1) & 3)
    return 'UNK', 1

def walk(code):
    words = struct.unpack('<%dI' % (len(code) // 4), code[:len(code) // 4 * 4])
    i = 0; out = []
    while i < len(words):
        enc, n = length(words[i], words[i + 1] if i + 1 < len(words) else None)
        out.append((i, enc, words[i:i + n]))
        i += n
    return out

def mimg_op(w):
    return ((w >> 18) & 0x7f) | ((w & 1) << 7)

BVH = {0xe6: 'image_bvh_intersect_ray', 0xe7: 'image_bvh64_intersect_ray'}

if __name__ == '__main__':
    for p in sorted(glob.glob(sys.argv[1])):
        code = open(p, 'rb').read()
        ins = walk(code)
        hist = collections.Counter(e for _, e, _ in ins)
        bvh = [(i, BVH[mimg_op(w[0])]) for i, e, w in ins if e == 'MIMG' and mimg_op(w[0]) in BVH]
        unk = hist.get('UNK', 0)
        print(os.path.basename(p)[:90], len(code), 'ins', len(ins), 'UNK', unk, 'MIMG', hist.get('MIMG', 0), 'BVH', len(bvh), [f'{i*4:#x}:{n[12:20]}' for i, n in bvh][:4])
