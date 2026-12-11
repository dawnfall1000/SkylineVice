"""Offline staging checks for the type-64 head cuts (06F705E0). No GPU, no window, no boot.

    py -3.12 test_ps5_third_head.py [eboot.elf]   (default: <repo>/_decomp/ps5-retail/eboot.elf)
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import re
import struct
import sys
from pathlib import Path

import installers.frame.attach_ps5_third_head as m
import installers.frame.attach_ps5_third_finish as finish

SCENE = 0x10010000
PE = 0x10000
BODY = (0x06F705E0, 0x06F70EDD)


def elf_reader(data):
    segs = []
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    ent, num = struct.unpack_from("<HH", data, 0x36)
    for i in range(num):
        t, fl, off, va, pa, fs, ms, al = struct.unpack_from("<IIQQQQQQ", data, phoff + i * ent)
        if t == 1:
            segs.append((va, off, fs))

    def read(va, n):
        for v, o, fs in segs:
            if v <= va and va + n <= v + fs:
                return data[o + va - v:o + va - v + n]
        raise KeyError(hex(va))
    return read


def rel_targets(code, base, limit):
    """(opcode, target) of every e8/e9/0f84/0f85 rel32 and lea rax,[rip] in the first `limit` bytes."""
    out = []
    i = 0
    while i < min(limit, len(code)):
        if code[i] in (0xE8, 0xE9) and i + 5 <= len(code):
            out.append((code[i], base + i + 5 + struct.unpack_from("<i", code, i + 1)[0]))
        elif code[i] == 0x0F and code[i + 1] in (0x84, 0x85):
            out.append((code[i + 1], base + i + 6 + struct.unpack_from("<i", code, i + 2)[0]))
        elif code[i:i + 3] == b"\x48\x8d\x05":
            out.append(("lea", base + i + 7 + struct.unpack_from("<i", code, i + 3)[0]))
        i += 1
    return out


def main(path):
    data = Path(path).read_bytes()
    rd = elf_reader(data)
    # 1. every [reg+0x12124] store in the head body is either cut here or behind the copy/flush sites.
    body = rd(BODY[0], BODY[1] - BODY[0])
    stores = {BODY[0] + x.start() for x in re.finditer(re.escape(bytes.fromhex(m.CTX_BYTE)), body)}
    cut = {site for site, _ in m.MARKS} | set(m.FLUSHES)
    assert stores == cut, sorted(hex(s) for s in stores ^ cut)
    # 2. windows: stock, disjoint, outside the third-finish windows
    spans = sorted((e, e + len(w) // 2) for e, w in m.windows())
    spans += sorted((e, e + len(w) // 2) for e, w in finish.WINDOWS)
    spans.sort()
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlap"
    m.check_windows(lambda rva, n: rd(rva - PE, n))
    # 3. install; thunks resume at the stock continuation and reach the stated owners.
    scene, patches = bytearray(), {}

    def patch(site, original, base, opcode):
        assert opcode == b"\xe9" and site not in patches
        assert rd(site - PE, len(bytes.fromhex(original))) == bytes.fromhex(original)
        patches[site] = (base, len(bytes.fromhex(original)))
    n = m.install_third_head(scene, SCENE, patch, lambda rva, n: rd(rva - PE, n))
    assert n == 7 == len(patches)
    for site, _ in m.MARKS:
        base, size = patches[site + PE]
        code = scene[base - SCENE:]
        assert code[:3] == bytes.fromhex("4885db")
        t = rel_targets(code, base, 3 + 6 + 7 + 5)
        assert t == [(0x84, site + PE + 7), (0xE9, site + PE + 7)], (hex(site), t)
        assert code[9:16] == bytes.fromhex(m.CTX_BYTE)
    for site in m.FLUSHES:
        base, size = patches[site + PE]
        assert size == 12
        code = scene[base - SCENE:]
        assert code[:3] == bytes.fromhex("4885ff")
        t = rel_targets(code, base, 80)
        resume = site + PE + 12
        assert len(t) == 5, t
        live, null = t[1:3], t[3:5]
        assert ("lea", resume) in live and (0xE9, m.FLUSH + PE) in live, (hex(site), t)
        assert ("lea", resume) in null and (0xE9, m.FLUSH_NO_CHILD + PE) in null, (hex(site), t)
        assert t[0][0] == 0x84
        # the stock code after the resume jumps back into the body
        back = rd(resume - PE, 5)
        if back[0] == 0xEB:
            dest = resume - PE + 2 + struct.unpack_from("<b", back, 1)[0]
        else:
            assert back[0] == 0xE9, back.hex()
            dest = resume - PE + 5 + struct.unpack_from("<i", back, 1)[0]
        assert BODY[0] <= dest < BODY[1], hex(dest)
    # 4. the null arm is the stock jne target of 08534EA0 and ends in WaitForRendererStamp.
    arm = rd(m.FLUSH_NO_CHILD, 0x17)
    assert arm[:16] == bytes.fromhex(m.FLUSH_ARM)
    assert arm[0x12] == 0xE9
    tail = m.FLUSH_NO_CHILD + 0x17 + struct.unpack_from("<i", arm, 0x13)[0]
    assert tail == 0x00255CC0, hex(tail)
    print("ok:", n, "cuts;", len(stores), "context stores covered; thunks resume stock;", len(scene), "thunk bytes")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else _SV_START.parents[1] / "_decomp/ps5-retail/eboot.elf")
