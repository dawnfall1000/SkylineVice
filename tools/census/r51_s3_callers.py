"""r51-s3: rel32 call/jmp callers of ELF VAs. Usage: r51_s3_callers.py VA..."""
import sys, struct
sys.path.insert(0, "D:/SkylineVice-wt/r51-s3/tools/census")
from r51_s3_dis import *
def callers(tgts):
    res = {t: [] for t in tgts}
    for s, e, off in LOADS:
        d = bytes(m[off:off+(e-s)])
        for op in (b"\xe8", b"\xe9"):
            i = 0
            while True:
                i = d.find(op, i)
                if i < 0: break
                if i + 5 <= len(d):
                    t = s + i + 5 + struct.unpack_from("<i", d, i+1)[0]
                    if t in res: res[t].append((s+i, "call" if op == b"\xe8" else "jmp"))
                i += 1
    return res
if __name__ == "__main__":
    r = callers([int(a, 16) for a in sys.argv[1:]])
    for t, l in r.items():
        print(f"{t:08X} n={len(l)} " + " ".join(f"{a:08X}{'j' if k=='jmp' else ''}" for a, k in l[:40]))
