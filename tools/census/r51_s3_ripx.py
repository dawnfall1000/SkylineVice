"""r51-s3: rip-relative xrefs to ELF data VAs. Usage: r51_s3_ripx.py VA [VA..]"""
import sys, struct
sys.path.insert(0, "D:/SkylineVice-wt/r51-s3/tools/census")
from r51_s3_dis import *
def ripx(targets):
    out = {t: [] for t in targets}
    for s, e, off in LOADS:
        d = bytes(m[off:off+(e-s)])
        for t in targets:
            for k in (0, 1, 2, 4):
                # disp = t - (p + 4 + k) with p = va of disp
                # scan all p is expensive; instead scan for candidate disps via arithmetic on find()
                pass
        # brute: for every 4-byte aligned-any position is too slow; use per-target find for each k via computing disp for each p is impossible,
        # so scan with struct over all offsets using numpy
    return out
try:
    import numpy as np
except ImportError:
    np = None
def ripx_np(targets):
    out = {t: [] for t in targets}
    for s, e, off in LOADS:
        d = np.frombuffer(bytes(m[off:off+(e-s)]) + b"\0\0\0\0", dtype=np.uint8)
        n = e - s
        v = (d[:n].astype(np.uint32) | (d[1:n+1].astype(np.uint32) << 8) | (d[2:n+2].astype(np.uint32) << 16) | (d[3:n+3].astype(np.uint32) << 24)).view(np.int32).astype(np.int64)
        pos = np.arange(n, dtype=np.int64) + s
        for t in targets:
            for k in (0, 1, 2, 4):
                hit = np.nonzero(v == (t - (pos + 4 + k)))[0]
                for h in hit:
                    p = int(pos[h])
                    for back in range(2, 8):
                        a = p - back
                        ins = next(cs.disasm(read(a, 16), a), None)
                        if ins and ins.address + ins.size == p + 4 + k and "rip" in ins.op_str:
                            out[t].append(ins); break
    return out
if __name__ == "__main__":
    r = ripx_np([int(a, 16) for a in sys.argv[1:]])
    for t, l in r.items():
        print(f"== {t:08X} n={len(l)}")
        for i in l[:60]: print(f"  {i.address:08X} {i.mnemonic} {i.op_str}")
