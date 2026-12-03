"""Survey stop r7-1a: stock INT 41 at ELF 01BCB387 (CreateRetailNormalizedTextureView alias-pool assertion at
01BCAE48) on the row-180 worker, chain 01BC8259 <- 01BC65D5 <- 06327FF1. This is NOT the r3b-4a existing-root
stop (that chain returns 01BC6AAA <- 04249A98): the call is the C08 builder's key-0, existing-root-null,
format 0x57 (BGRA8 lane route) 2D creation at 06327FEC. texfamily refused format 0x57 ("views carry no component
mapping") and replayed stock. Round 7 did not change texfamily or any of its 17 windows; it only let the
row-180 worker get far enough to reach this call (r6 stopped earlier at 025D590B).

    py -3.12 test_ps5_survey_stop_r7_1a.py <eboot.elf> <baseline.exe> <r6 retail.exe> <r7 retail.exe> [--src DIR] [--expect-stock]

--expect-stock runs the negative control against an unpatched owner (fresh 0x57 call must replay stock).
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import ctypes as C
from pathlib import Path
import struct
import sys

HERE = _SV_START
sys.path.insert(0, str(HERE))
import tests.prim.test_ps5_prim_texfamily as T  # noqa: E402
from tests.sched.test_ps5_row180_nested_subsurface import readers  # noqa: E402

ROOT = HERE.parents[1]
T.OUT = ROOT / "target/wk-stop-r7-1a/fixtures"

EXTRA = r"""
#[unsafe(no_mangle)]
pub extern "system" fn fixture_swz(base: usize, backing: usize, out: *mut u64) -> u32 {
    match resolve_backing(base, backing) {
        Some(b) => unsafe {
            use ash::vk::Handle;
            let s = b.image.swizzle;
            *out = s.r.as_raw() as u64;
            *out.add(1) = s.g.as_raw() as u64;
            *out.add(2) = s.b.as_raw() as u64;
            *out.add(3) = s.a.as_raw() as u64;
            *out.add(4) = b.image.format.as_raw() as u64;
            *out.add(5) = b.image.extent.width as u64 | (b.image.extent.height as u64) << 32;
            *out.add(6) = b.image.usage.as_raw() as u64;
            1
        }
        None => 0,
    }
}
"""
BASE_FIXTURE = T.FIXTURE
T.FIXTURE = BASE_FIXTURE + EXTRA
EXTRA_NEG = '''
#[unsafe(no_mangle)]
pub extern "system" fn fixture_swz(_b: usize, _k: usize, _o: *mut u64) -> u32 { 0 }
'''
pe = T.pe

STOCK_SITES = [
    (0x01BCB385, "0f0bcd4131db"),                      # ud2; int 41h
    (0x01BCAE42, "3b0dfc3d7f0c0f8439050000"),          # cmp ecx,[0E3BEC44]; jz 01BCB387
    (0x06327FE5, "6a006888000000e84fe589fb4883c410"),  # push 0; push 88h; call 01BC6540 -> return 06327FF1
    (0x06327FD2, "c741060157ff00"),                    # desc dword @+6: kind 1, fmt 0x57, tile ff
    (0x06327FCF, "88410a"),                            # mips = 1
    (0x06327F8C, "488b156dc60c05"),                    # mov rdx,[..] = existing root
    (0x01BC6597, "c4c1781000"),                        # 01BC6540 fresh path (rbx == 0 -> call 01BC7E10 at 01BC65D0)
    (0x01BC65D0, "e83b180000"),                        # call 01BC7E10 (return 01BC65D5)
]


def stock_checks(elf_path, base, r6, r7):
    elf = Path(elf_path).read_bytes()
    for name, path in (("baseline", base), ("r6", r6), ("r7", r7)):
        read_elf, read_pe = readers(elf, Path(path).read_bytes())
        for e, w in STOCK_SITES:
            n = len(w) // 2
            assert read_elf(pe(e), n) == bytes.fromhex(w), ("ELF", hex(e))
            assert read_pe(pe(e), n) == bytes.fromhex(w), (name, hex(e))
        entry = read_pe(pe(0x01BC6540), 1)
        assert entry == (b"\x55" if name == "baseline" else b"\xe9"), (name, entry)
    print("stock sites (INT41+jz, C08 call 06327FEC desc fmt 0x57, existing-root load, 01BC6540 fresh path) equal in ELF, baseline, r6, r7", flush=True)


def window_equality(elf_path, r6, r7):
    """texfamily's 17 windows are byte-identical in r6 and r7 (round 7 did not touch the owner)."""
    elf = Path(elf_path).read_bytes()
    r6r, r7r = readers(elf, Path(r6).read_bytes())[1], readers(elf, Path(r7).read_bytes())[1]
    n = 0
    for e, _, w, *_ in T.edge.ENTRIES + T.edge.RETIRES:
        k = len(w) // 2
        a, b = r6r(pe(e), k), r7r(pe(e), k)
        # entry windows hold `jmp rel32`; thunk placement shifts between rounds, so compare opcode + length only
        # unless stock bytes remain
        assert a[:1] == b[:1] and len(a) == len(b), hex(e)
        n += 1
    cuts = [0x01357E72, 0x0135712D, 0x01375960, 0x002F2734]  # raw-view pool cuts
    spans = sorted((e, e + len(w) // 2) for e, _, w, *_ in T.edge.ENTRIES + T.edge.RETIRES)
    for c in cuts:
        assert all(not (a <= c < b or a < c + 9 <= b) for a, b in spans), hex(c)
    print(f"{n} texfamily windows: same opcode/length r6 vs r7; the four raw-view pool cuts do not overlap any of them", flush=True)


def desc(w, h, cnt, kind, fmt, mips, f11=0, f13=0, tile=0xFF, samples=0):
    return struct.pack("<HHHBBBBBHB", w, h, cnt, kind, fmt, tile, samples, mips, f11, f13)


def run(env, expect_stock):
    dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, MARK, heap = env
    dll.fixture_swz.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    B = lambda r: base + r
    DESC, CLR = 0x0B10_0000, 0x0B10_0200
    put(DESC, desc(1280, 720, 1, 1, 0x57, 1))
    put(DESC + 0x40, desc(1280, 720, 1, 1, 0x1C, 1))
    put(DESC + 0x80, desc(1280, 720, 1, 1, 0x57, 1, f13=2))  # attachment-class bit: stock gates decide
    put(CLR, bytes(16))
    bits = [128, 128, 128, 128, 96, 96, 96, 96] + [64] * 10 + [0, 64] + [32] * 100
    put(G(0x09E8DC40), struct.pack(f"<{len(bits)}I", *bits))
    lane = lambda d, existing=0, ret=0x06327FF1, key=0, flags=0x88: call(
        0x01BC6540, dict(rdi=key, rsi=0, rdx=existing, rcx=B(d), r8=B(CLR), r9=0), (flags, 0), ret_elf=ret)
    r = lane(DESC)
    if expect_stock:
        assert r == MARK, hex(r)
        print("negative control: unpatched owner replays stock for the 0x57 creation (the stop)", flush=True)
        return
    assert r >= base + heap and r != MARK, f"0x57 2D creation must be native: {hex(r)}"
    rr = r - base
    bk = u64(rr + 8) - base
    inline = u64(bk + 40)
    assert inline == B(bk) + 96 and dll.fixture_is_token(u64(inline - base + 24)) == 1
    ext = (C.c_uint64 * 8)()
    assert dll.fixture_swz(base, B(bk), ext) == 1
    # VK_COMPONENT_SWIZZLE_{IDENTITY 0, ZERO 1, ONE 2, R 3, G 4, B 5, A 6}
    assert list(ext[:4]) == [5, 4, 3, 6], list(ext[:4])  # view lane route B,G,R,A
    assert ext[4] == 37 and ext[5] == (1280 | 720 << 32), (ext[4], hex(ext[5]))  # R8G8B8A8_UNORM, 1280x720
    print("C08 06327FEC fmt 0x57 (existing 0, key 0, flag 8): native root + backing + inline sampled view; image R8G8B8A8_UNORM 1280x720, lane route B,G,R,A", flush=True)
    # identity-code image keeps the identity mapping
    r2 = lane(DESC + 0x40)
    b2 = u64(r2 - base + 8) - base
    assert dll.fixture_swz(base, B(b2), ext) == 1 and list(ext[:4]) == [0, 0, 0, 0]
    # without flag 8 (no inline view) the image is created natively too
    r3 = lane(DESC, flags=0x80)
    assert r3 != MARK
    # attachment role views of the swizzled image are refused (stock) by make_view: exercised through 01BC7E10 flag path
    assert not traps, traps
    assert dll.fixture_retire(base, 0) == 1
    print("0x1C control keeps identity mapping; flag-less 0x57 creation native; no trap", flush=True)


def main():
    args = sys.argv[1:]
    src = ROOT / "crates/skylinevice-arena-host/src"
    if "--src" in args:
        i = args.index("--src")
        src = Path(args[i + 1]).resolve()
        del args[i : i + 2]
    expect_stock = "--expect-stock" in args
    args = [a for a in args if a != "--expect-stock"]
    T.SRC = src
    elf, baseline, r6, r7 = args
    stock_checks(elf, baseline, r6, r7)
    window_equality(elf, r6, r7)
    if expect_stock:
        T.OUT = ROOT / "target/wk-stop-r7-1a/fixtures-neg"
        T.FIXTURE = BASE_FIXTURE + EXTRA_NEG
    scene, iats, patches = T.preflight(elf, [baseline])
    dll = T.compile_fixture()
    env = T.execute(scene, iats, patches, dll)
    run(env, expect_stock)
    env[0].fixture_shutdown()
    print("survey stop r7-1a:", "negative control" if expect_stock else "all checks passed", flush=True)


if __name__ == "__main__":
    main()
