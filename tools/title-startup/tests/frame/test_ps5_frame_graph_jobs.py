"""Offline byte checks for the S5 render-job consumer cut (r362). No GPU, no boot.

    py -3.12 test_ps5_frame_graph_jobs.py <eboot.elf> [<stock retail.exe>]

The optional baseline (default ``SKYLINEVICE_BASELINE_PE``) runs the whole arena
installer chain and checks both windows became the thunk jumps.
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

import installers.frame.attach_ps5_frame_graph_jobs as m
from installers.symbols import sym

SCENE, IAT = 0x10010000, 0x10020000
PE = 0x10000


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


def rel_targets(code, base, limit=None):
    """Every e8/e9/0f8x rel32 target in the thunk (byte scan, like the siblings)."""
    out = set()
    end = len(code) if limit is None else min(limit, len(code))
    for i in range(end):
        if code[i] in (0xE8, 0xE9) and i + 5 <= len(code):
            out.add(base + i + 5 + struct.unpack_from("<i", code, i + 1)[0])
        if code[i] == 0x0F and i + 6 <= len(code) and 0x80 <= code[i + 1] <= 0x8F:
            out.add(base + i + 6 + struct.unpack_from("<i", code, i + 2)[0])
    return out


def pe_reader(pe):
    nt, = struct.unpack_from("<I", pe, 0x3C)
    count, = struct.unpack_from("<H", pe, nt + 6)
    opt, = struct.unpack_from("<H", pe, nt + 20)
    sections = [struct.unpack_from("<III", pe, nt + 24 + opt + 40 * i + 12) for i in range(count)]

    def read(rva, n):
        for start, raw, off in sections:
            if start <= rva and rva + n <= start + raw:
                return bytes(pe[off + rva - start:off + rva - start + n])
        raise ValueError(f"unbacked RVA {rva:08X}")
    return read


def attached(baseline):
    """Whole installer chain on the stock PE: both windows are retargeted, the
    rest of each window is NOP padding, and the export names are imported."""
    from installers.abi.attach_ps5_arena import attach
    stock = baseline.read_bytes()
    stock_read = pe_reader(stock)
    for elf, raw in m.WINDOWS:
        assert stock_read(elf + PE, len(raw) // 2) == bytes.fromhex(raw), f"stock PE {elf:08X}"
    staged = bytes(attach(bytearray(stock)))
    read = pe_reader(staged)
    for elf, raw in m.WINDOWS:
        got = read(elf + PE, len(raw) // 2)
        assert got[0] == 0xE9 and got[5:] == b"\x90" * (len(raw) // 2 - 5), f"attached {elf:08X}: {got.hex()}"
    for name in m.EXPORTS:
        assert name + b"\0" in staged, name
    print("attached PE: both consumer windows retargeted; exports imported")


def main(path, baseline=None):
    rd = elf_reader(Path(path).read_bytes())

    # 1. Windows match the stock ELF, are disjoint, and the static receipts hold.
    m.check_static()
    spans = sorted((e, e + len(w) // 2) for e, w in m.WINDOWS)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlap"
    for e, w in m.WINDOWS:
        assert rd(e, len(w) // 2) == bytes.fromhex(w), hex(e)

    # 2. The dispatch window is the only rec.fn call of the inline path: r12 is
    #    the record popped at 08BD1B77 (mov r12,[rcx+rax*8+50h]) and the type
    #    test reads [r12+1Ch] with the table at [queue+530h].
    pop = sym("RenderJobConsumerPop")
    assert rd(pop, 6) == bytes.fromhex("ff8958040000")          # dec [rcx+458h]  (count)
    assert rd(pop + 6, 6) == bytes.fromhex("8b8154040000")      # mov eax,[rcx+454h] (read)
    assert rd(0x08BD1B77, 5) == bytes.fromhex("4c8b64c150")      # mov r12,[rcx+rax*8+50h] (ring)
    assert rd(0x08BD1BC7, 5) == bytes.fromhex("418b44241c")      # mov eax,[r12+1Ch] (type)
    assert rd(0x08BD1BCC, 7) == bytes.fromhex("488b8930050000")  # mov rcx,[rcx+530h] (type table)
    assert m.FANOUT[0] == 0x08BD1BD3 and m.DISPATCH[0] == 0x08BD23B0
    # Completion tail after the call: span-active byte, worker flags, freelist return.
    assert rd(0x08BD2402, 4) == bytes.fromhex("418a5e0c")         # mov bl,[r14+0Ch]
    assert rd(0x08BD24DA, 8) == bytes.fromhex("41c6866590040001")  # mov byte [r14+49065h],1
    # Buffer-index flip after the drain (worker+5Ch = 1 - worker+5Ch), unchanged.
    assert rd(0x08BD1756, 10) == bytes.fromhex("412b44245c4189442" "45c")

    # 3. Producer layout the Rust model mirrors (EnqueueRenderJob 08BBCEA0).
    enq = sym("EnqueueRenderJobHelper")
    assert rd(enq, 8) == bytes.fromhex("4883bf8004000000")        # cmp qword [rdi+480h],0 (free)
    assert rd(enq + 10, 2) == bytes.fromhex("cd41")
    assert rd(enq + 12, 8) == bytes.fromhex("4883bf880400002f")    # cmp qword [rdi+488h],2Fh (pool)
    assert rd(enq + 0x16, 7) == bytes.fromhex("488b8790040000")    # mov rax,[rdi+490h] (freelist)
    assert rd(enq + 0x40, 3) == bytes.fromhex("8b4f10")            # mov ecx,[rdi+10h] (serial)
    assert rd(enq + 0x49, 3) == bytes.fromhex("894820")            # mov [rax+20h],ecx
    assert rd(enq + 0x77, 5) == bytes.fromhex("488944d750")       # mov [rdi+rdx*8+50h],rax
    assert sym("RenderJobQueue") == 0x0E6B70A0

    # 4. Install against a reader that serves the ELF at PE RVAs.
    scene, patches, iats = bytearray(), {}, {}

    def read_pe(rva, n):
        return rd(rva - PE, n)

    def patch(site, original, base, opcode):
        assert opcode == b"\xe9" and site not in patches
        assert read_pe(site, len(bytes.fromhex(original))) == bytes.fromhex(original)
        patches[site] = base

    n = m.install_frame_graph_jobs(
        scene, SCENE, lambda name: iats.setdefault(name, IAT + 8 * len(iats)), patch, read_pe)
    assert n == 2 and set(patches) == {m.DISPATCH[0] + PE, m.FANOUT[0] + PE}
    assert set(iats) == set(m.EXPORTS)

    # Dispatch thunk: stock replay + handled resume both land on 08BD23BF; the
    # stock replay carries the original three instructions verbatim.
    site = m.DISPATCH[0] + PE
    other = patches[m.FANOUT[0] + PE]
    code = bytes(scene[patches[site] - SCENE:other - SCENE if other > patches[site] else None])
    assert bytes.fromhex(m.DISPATCH[1]) in code
    assert m.DISPATCH_RESUME + PE in rel_targets(code, patches[site])
    assert code.count(bytes.fromhex("0f0b")) >= 1, "named stop"
    assert bytes.fromhex("4c89e6") in code, "record in rsi"
    # Fan-out thunk: armed resumes inline, disarmed replays cmp + jno fan-out.
    site = m.FANOUT[0] + PE
    start = patches[site] - SCENE
    end = patches[m.DISPATCH[0] + PE] - SCENE if patches[m.DISPATCH[0] + PE] > patches[site] else len(scene)
    code = bytes(scene[start:end])
    targets = rel_targets(code, patches[site])
    assert m.FANOUT_INLINE + PE in targets and m.FANOUT_TARGET + PE in targets
    assert bytes.fromhex("3b1481") in code
    # Both IAT slots are referenced RIP-relative from the thunks.
    for name, slot in iats.items():
        found = False
        for i in range(len(scene) - 6):
            for prefix in (b"\x48\x8b\x05", b"\xff\x15"):
                if scene[i:i + len(prefix)] == prefix:
                    at = i + len(prefix)
                    if SCENE + at + 4 + struct.unpack_from("<i", scene, at)[0] == slot:
                        found = True
        assert found, name
    print("ok: 2 windows match ELF; queue layout and producer receipts hold; thunks resolve;",
          len(scene), "thunk bytes")
    if baseline is not None and Path(baseline).is_file():
        attached(Path(baseline))
    else:
        print("skip: no stock baseline PE")


if __name__ == "__main__":
    import os
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else os.environ.get("SKYLINEVICE_BASELINE_PE"))
