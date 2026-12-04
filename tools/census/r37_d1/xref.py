"""xref.py TARGET... : direct E8/E9 rel32 callers of ELF VAs in the stock PE (cached index)."""
import sys, numpy as np
from pathlib import Path
OUT = Path(r'D:/SkylineVice/target/wk-r37-d1')
BIAS = 0x10000
idx = OUT / 'xref.npz'
if not idx.exists():
    sys.path.insert(0, r'D:/SkylineVice-wt/r37-d1/tools/title-startup')
    import census_join as cj
    pe = cj.Pe(Path(r'D:/SkylineVice/target/ps5-boot-current/retail.exe').read_bytes())
    T_, S_, K_ = [], [], []
    for name, rva, rawsz, raw, flags, vsz in pe.sections:
        if not flags & 0x20000000 or name == b'.svtext':
            continue
        lo = rva - BIAS
        buf = np.frombuffer(bytes(pe.data[raw:raw + rawsz]), dtype=np.uint8)
        pos = np.nonzero((buf[:-5] == 0xE8) | (buf[:-5] == 0xE9))[0]
        rel = (buf[pos + 1].astype(np.int64) | (buf[pos + 2].astype(np.int64) << 8) | (buf[pos + 3].astype(np.int64) << 16) | (buf[pos + 4].astype(np.int64) << 24))
        rel = np.where(rel >= 2**31, rel - 2**32, rel)
        T_.append(pos + lo + 5 + rel); S_.append(pos + lo); K_.append(buf[pos])
    tgt, site, kind = np.concatenate(T_), np.concatenate(S_), np.concatenate(K_)
    order = np.argsort(tgt, kind='stable')
    np.savez(idx, tgt=tgt[order], site=site[order], kind=kind[order])
d = np.load(idx)
T, S, K = d['tgt'], d['site'], d['kind']
for a in sys.argv[1:]:
    t = int(a, 16)
    i, j = np.searchsorted(T, t), np.searchsorted(T, t, 'right')
    print(f'{t:08X}:', ' '.join(f'{"c" if K[k]==0xE8 else "j"}{S[k]:08X}' for k in range(i, j)))
