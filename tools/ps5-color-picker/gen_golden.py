"""Writes golden vectors of CS_Reduction phase 3 executed from the original ISA words.
Usage: STAGE0_CODE=<stage0.code> py -3.12 gen_golden.py <out.txt>
Line: sums(4 f32 bits) fallback min(3) max(3) flags has packed   (all hex u32 except has/flags)"""
import os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import isa_sim as I
f32 = np.float32
K255 = I.bf(0x3b808081)
random.seed(5)
lines = []
for _ in range(400):
    cnt = random.choice([1, 3, 64, 200, 256])
    base = [random.random() * random.choice([0.3, 1, 3]) for _ in range(3)]
    sums = [f32(b * cnt) for b in base] + [f32(cnt)]
    fbc = random.getrandbits(24)
    mn = [f32(random.choice([0, 0, 0.05, 0.3])), f32(random.choice([0, 0.1, 0.6, 0.97])), f32(random.choice([0, 0.2, 0.5]))]
    mx = [f32(random.choice([0.3, 1, 8])), f32(random.choice([0.5, 1, 8])), f32(random.choice([0.4, 0.9, 8]))]
    flags = random.choice([0, 1])
    fb = [f32((fbc >> (8 * k)) & 0xff) * K255 for k in range(3)]
    rec = [0, fbc] + [I.fb(x) for x in mn + mx] + [flags]
    for has in (True, False):
        s = I.final(sums, has, rec, fb)
        fields = [I.fb(x) for x in sums] + [fbc] + [I.fb(x) for x in mn + mx]
        lines.append(' '.join(f'{x:08x}' for x in fields) + f' {flags} {int(has)} {s.out:08x}')
open(sys.argv[1], 'w').write('\n'.join(lines) + '\n')
print(len(lines), 'vectors')
