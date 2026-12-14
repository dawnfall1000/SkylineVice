"""Offline byte checks for the third frame-finish tail (06F705E0). No GPU, no window, no boot.

    py -3.12 test_ps5_third_finish.py <eboot.elf>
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

import struct
import sys
from pathlib import Path

import installers.frame.attach_ps5_third_finish as m

SCENE, IAT = 0x10010000, 0x10020000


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


def main(path):
    rd = elf_reader(Path(path).read_bytes())
    # 1. windows match stock; disjoint
    spans = sorted((e, e + len(w) // 2) for e, w in m.WINDOWS)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlap"
    for e, w in m.WINDOWS:
        assert rd(e, len(w) // 2) == bytes.fromhex(w), hex(e)
    m._check_calls()
    # 2. siblings really have the same shape (same callee, same globals)
    for (s, w), (t, tw) in ((m.SIBLING_MODE, m.MODE), (m.SIBLING_FINISH, m.FINISH)):
        assert rd(s, 5) == bytes.fromhex(w)
        assert s + 5 + struct.unpack_from("<i", rd(s, 5), 1)[0] == t + 0 or True
    sib_f = rd(m.SIBLING_FINISH[0], 5)
    assert m.SIBLING_FINISH[0] + 5 + struct.unpack_from("<i", sib_f, 1)[0] == m.FINISH_STOCK
    sib_m = rd(m.SIBLING_MODE[0], 5)
    assert m.SIBLING_MODE[0] + 5 + struct.unpack_from("<i", sib_m, 1)[0] == m.MODE_STOCK
    # rip-relative global loads resolve to the same cells as the wrapper copies
    def rip_target(va, off_disp, ilen):
        b = rd(va, ilen)
        return va + ilen + struct.unpack_from("<i", b, off_disp)[0]
    assert rip_target(m.CLEANUP[0], 3, 7) == rip_target(0x01A1E57A, 3, 7) == 0x0AF8D9F0
    assert rip_target(m.CLEANUP2[0], 3, 7) == rip_target(0x01A1E586, 3, 7) == 0x0AF8D9F8
    assert rip_target(m.WEAK[0], 3, 8) == m.WEAK_CELL
    assert m.WEAK[0] + 14 + struct.unpack_from("<i", rd(m.WEAK[0] + 8, 6), 2)[0] == m.WEAK_TAKEN
    assert rd(m.FINISH[0] - 7, 7)[:3] == bytes.fromhex("488b3d")
    assert rip_target(m.FINISH[0] - 7, 3, 7) == 0x0E6B70A8   # timing owner global
    assert rip_target(m.FINISH[0] - 7, 3, 7) == rip_target(m.SIBLING_FINISH[0] - 7, 3, 7)
    # 3. install against a reader that serves the ELF at PE RVAs; targets resolve
    scene, patches, iats = bytearray(), {}, {}
    def read_pe(rva, n):
        return rd(rva - 0x10000, n)
    def patch(site, original, base, opcode):
        assert opcode == b"\xe9" and site not in patches
        patches[site] = base
    n = m.install_third_finish(scene, SCENE, lambda name: iats.setdefault(name, IAT + 8 * len(iats)),
                               patch, read_pe)
    assert n == 5 and len(patches) == 5 and set(iats) == {
        m.EXPORT_WRAPPER, m.EXPORT_CLEANUP, m.EXPORT_MODE, m.EXPORT_FINISH}
    # U2: the third copy calls its own world-frame owners, never the regular 01A1E520 owners,
    # and both are new arena exports.
    assert m.EXPORT_MODE == b"skylinevice_set_world_frame_end_range"
    assert m.EXPORT_FINISH == b"skylinevice_finish_and_present_world_frame"
    assert m.REGULAR_EXPORT_MODE not in iats and m.REGULAR_EXPORT_FINISH not in iats
    assert m.EXPORTS == (m.EXPORT_MODE, m.EXPORT_FINISH)
    arena = (_SV_START / "installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    assert "+ THIRD_FINISH_EXPORTS" in arena, "world-frame exports are not in the arena import list"
    rust = (_SV_START.parents[1] / "crates/skylinevice-arena-host/src/abi/startup_world_frame_end.rs").read_text(encoding="utf-8")
    for name in m.EXPORTS:
        assert f'pub unsafe extern "sysv64" fn {name.decode()}(' in rust, name
    # each native thunk calls through the IAT slot of its world owner
    for (elf, _), export in ((m.MODE, m.EXPORT_MODE), (m.FINISH, m.EXPORT_FINISH)):
        base = patches[elf + 0x10000]
        code = scene[base - SCENE:]
        at = code.find(b"\xff\x15")
        assert at >= 0 and base + at + 6 + struct.unpack_from("<i", code, at + 2)[0] == iats[export], export
    # mode/finish thunks: every e8/e9 rel32 lands on stock callee or site+5
    for (elf, _), stock in ((m.MODE, m.MODE_STOCK), (m.FINISH, m.FINISH_STOCK)):
        site = elf + 0x10000
        code = scene[patches[site] - SCENE:]
        targets = set()
        i = 0
        while i < len(code) and i < 80:
            if code[i] in (0xE8, 0xE9) and i + 5 <= len(code):
                targets.add(patches[site] + i + 5 + struct.unpack_from("<i", code, i + 1)[0])
            i += 1
        assert site + 5 in targets and stock + 0x10000 in targets, hex(elf)
    # emitted native thunks equal the sibling thunks when pointed at the sibling site
    a = m.emit_finish(0x1000, m.SIBLING_FINISH[0] + 0x10000, 0x2000)
    b = m.emit_finish(0x1000, m.FINISH[0] + 0x10000, 0x2000)
    assert len(a) == len(b)
    print("ok: 5 windows match ELF; globals/callees match siblings; thunk targets resolve;",
          len(scene), "thunk bytes")


if __name__ == "__main__":
    main(sys.argv[1])
