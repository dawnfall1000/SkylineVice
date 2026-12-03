"""Survey stop r3b-4a: stock INT 41 at ELF 01BCB387 (CreateRetailNormalizedTextureView, texture-alias pool
capacity assertion at 01BCAE48) reached from 01BC7E10 <- 01BC6540 <- 04248F00 (call 04249A93, return
04249A98). Second call of the C06 builder (lane 1) passes the root published by lane 0 in 0B3F2760 as the
`existing` root; the texfamily owner replayed stock for any existing root, so the stock re-initialisation
arm ran against the never-initialised alias pool.

    py -3.12 test_ps5_survey_stop_r3b4a.py <eboot.elf> <baseline retail.exe> [staged retail.exe] [--src DIR]

Checks (no boot): stock bytes at the INT41, its branch, the two call sites and the lane stores in the ELF
and both PEs; the callers are not existing-arm return words; the 17 texfamily windows; x64 thunks running
the exact lane sequence against the real Rust owner on the actual Vulkan device (RTX 5080): first call
native, second call re-describes the same backing/root in place; STOCK replays (and byte-exact
no-write) for every case the owner does not own.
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
import re
import struct
import sys

HERE = _SV_START
sys.path.insert(0, str(HERE))
import tests.prim.test_ps5_prim_texfamily as T  # noqa: E402
from tests.sched.test_ps5_row180_nested_subsurface import readers  # noqa: E402

ROOT = HERE.parents[1]
T.OUT = ROOT / "target/wk-stop-r3b-4a/fixtures"

EXTRA = r"""
#[unsafe(no_mangle)]
pub extern "system" fn fixture_extent(base: usize, backing: usize, out: *mut u64) -> u32 {
    match resolve_backing(base, backing) {
        Some(b) => unsafe {
            use ash::vk::Handle;
            *out = b.image.extent.width as u64;
            *out.add(1) = b.image.extent.height as u64;
            *out.add(2) = b.image.extent.depth as u64;
            *out.add(3) = b.image.format.as_raw() as u64;
            *out.add(4) = b.image.usage.as_raw() as u64;
            *out.add(5) = b.image.image.as_raw();
            *out.add(6) = b.generation;
            1
        }
        None => 0,
    }
}
"""
T.FIXTURE = T.FIXTURE + EXTRA

pe = T.pe

def read_source_returns(src):
    text = (Path(src) / "prim/startup_prim_texfamily.rs").read_text(encoding="utf-8")
    block = text[text.index("const EXISTING_ARM_RETURNS"):]
    block = block[: block.index("];")]
    return {int(x, 16) for x in re.findall(r"0x([0-9A-Fa-f]{8})", block)}


def stock_checks(elf_path, images, src):
    elf = Path(elf_path).read_bytes()
    want = [
        (0x01BCB385, "0f0bcd4131db"),  # ud2; int 41h; xor ebx,ebx
        (0x01BCAE42, "3b0dfc3d7f0c0f8439050000"),  # cmp ecx,[0E3BEC44]; jz 01BCB387
        (0x04249A8C, "6a006888000000e8a8ca97fd4883c410"),  # push 0; push 88h; call 01BC6540 (return 04249A98)
        (0x04249B8A, "6a006888000000e8aac997fd4883c410"),  # same shape, call 01BC6540 (return 04249B96)
        (0x04249A20, "488b15398d1a07"),  # mov rdx,[0B3F2760] (existing root of the call)
        (0x04249B23, "4c893d368c1a07"),  # mov [0B3F2760],r15 (root publication)
        (0x04249B18, "488b15518c1a07"),  # mov rdx,[0B3F2770]
        (0x04249C0A, "4c893d5f8b1a07"),  # mov [0B3F2770],r15
    ]
    # the descriptor the call builds at rbx+80h: w=h=[0B3F05E0]>>2, depth=([0B3F05E4]>>2)*[0A90E338], 3D, fmt 2A
    want.append((0x04249A4B, "c1e80266898380000000"))
    want.append((0x04249A5E, "66898b84000000"))
    want.append((0x04249A6B, "c78386000000032aff00"))
    returns = read_source_returns(src)
    assert 0x04249A98 not in returns and 0x04249B96 not in returns, "caller return word is owned by another arm"
    for image_path in images:
        read_elf, read_pe = readers(elf, Path(image_path).read_bytes())
        for e, w in want:
            n = len(w) // 2
            assert read_elf(pe(e), n) == bytes.fromhex(w), ("ELF", hex(e))
            assert read_pe(pe(e), n) == bytes.fromhex(w), ("PE", hex(e), image_path)
        # 01BC6540 is hooked at its entry in a staged PE (jmp into the texfamily thunk), stock in the baseline
        want_entry = b"\xe9" if image_path != images[0] else b"\x55"
        assert read_pe(pe(0x01BC6540), 1) == want_entry, image_path
    # B3F05E0 is initialised to {0x20, 0x20} by 062ED910 (qword 0x2000000020), A90E338 = 5: 8 x 8 x 40 volume
    print("stock sites: INT41/branch/call sites/lane stores equal in ELF + %d PE(s); returns 04249A98/04249B96 not owned by an existing arm" % len(images), flush=True)


def desc(w, h, cnt, kind, fmt, mips, f11=0, f13=0, tile=0xFF, samples=0):
    return struct.pack("<HHHBBBBBHB", w, h, cnt, kind, fmt, tile, samples, mips, f11, f13)


def run(env):
    dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, MARK, heap = env
    dll.fixture_extent.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    B = lambda r: base + r
    DESC, REQ, CLR, ZERO = 0x0B10_0000, 0x0B10_0100, 0x0B10_0200, 0x0B10_0300
    put(DESC, desc(8, 8, 40, 3, 0x2A, 1))
    put(DESC + 0x40, desc(16, 16, 80, 3, 0x2A, 1))
    put(DESC + 0x80, desc(0, 8, 40, 3, 0x2A, 1))  # invalid
    put(DESC + 0xC0, desc(8, 8, 40, 3, 0x1B, 1))  # no native mapping
    put(CLR, bytes(16))
    put(ZERO, bytes(0x100))
    # the shared fixture seeds 43 rows of 09E8DC40; the second root uses format 3E (32-bit element)
    bits = [128, 128, 128, 128, 96, 96, 96, 96] + [64] * 10 + [0, 64] + [32] * 100
    put(G(0x09E8DC40), struct.pack(f"<{len(bits)}I", *bits))
    ext = (C.c_uint64 * 8)()
    snap = lambda a, n: C.string_at(base + a, n)

    lane = lambda d, existing, ret=0x04249A98, key=0, host=False: call(
        0x01BC6540, dict(rdi=key, rsi=0, rdx=existing, rcx=B(d), r8=B(CLR), r9=0), (0x88, 0), ret_elf=None if host else ret, host=host)
    # ---- lane 0: first call, existing root null -> native fresh arm (unchanged behaviour)
    r1 = lane(DESC, 0)
    assert r1 >= base + heap and r1 != MARK, hex(r1)
    rr = r1 - base
    bk = u64(rr + 8)
    assert bk >= base + heap
    rb = bk - base
    assert u64(rb) == B(G(0x0A398C50)) and u64(rr) == B(G(0x0A398DB8))
    assert (u16(rb + 56), u16(rb + 58), u16(rb + 60), u8(rb + 62), u8(rb + 63), u8(rb + 66)) == (8, 8, 40, 3, 0x2A, 1)
    inline = u64(rb + 40)
    assert inline == bk + 96
    t1 = u64(inline - base + 24)
    assert dll.fixture_is_token(t1) == 1 and u8(inline - base + 16) == 0xA3, hex(u8(inline - base + 16))
    assert dll.fixture_extent(base, bk, ext) == 1 and tuple(ext[:3]) == (8, 8, 40), list(ext)
    img1, gen1 = ext[5], ext[6]
    print(f"lane 0 (04249A98, existing 0): native 3D R32_UINT 8x8x40 image, backing {bk - base:#x}, inline token", flush=True)
    # consumers that stock gave out between the lanes: extra references and a sampled view record
    C.c_uint16.from_address(base + rb + 70).value = 3
    C.c_uint32.from_address(base + rb + 72).value = 0x1234
    put(REQ, struct.pack("<IIIIIIBBB", 0, 0, 1, 0, 1, 0, 0, 0, 0) + b"\0")
    v1 = call(0x01BCA490, dict(rdi=bk, rsi=B(REQ), rdx=0))
    assert v1 >= base + heap and v1 != MARK
    info = (C.c_uint64 * 8)()
    assert dll.fixture_info(base, v1, info) == 1
    view_old = info[0]
    tag_before = u64(rb + 48)

    # ---- lane 1: the engine passes the lane-0 root as `existing` -> native in-place re-description
    before = snap(rb + 56, 24)
    r2 = lane(DESC + 0x40, r1)
    assert r2 == r1, (hex(r2), hex(r1), "stock replayed" if r2 == MARK else "")
    assert u64(rr + 8) == bk, "root keeps the same backing object"
    assert u16(rb + 70) == 3, "refcount of the existing backing survives the re-init (stock restores +70)"
    assert u32(rb + 72) == 0x1234 and u64(rb + 48) == tag_before, "+72 and the tag list are not touched by the arm"
    assert u64(rb + 24) == 0 and u16(rb + 18) == 0, "no console data pointer, no registry id"
    assert (u16(rb + 56), u16(rb + 58), u16(rb + 60)) == (16, 16, 80), "description copy replaced"
    assert u64(rb + 40) == inline and u64(inline - base + 8) == bk
    t2 = u64(inline - base + 24)
    assert t2 != t1 and dll.fixture_is_token(t2) == 1, "inline view carries a new token"
    assert dll.fixture_info(base, inline, info) == 1 and info[0] != 0
    assert dll.fixture_extent(base, bk, ext) == 1 and tuple(ext[:3]) == (16, 16, 80), list(ext)
    img2, gen2 = ext[5], ext[6]
    assert img2 != img1 and gen2 > gen1, "native image replaced (new generation)"
    assert u32(rr + 24) == 0xFFFF_FFFF and u16(rr + 28) == 0xFFFF and u8(rr + 19) == 0x2A, "root bits recomputed (mips 1, 3D)"
    # stale view record of the old image remains owned (descriptor of the old resource) ...
    assert dll.fixture_info(base, v1, info) == 1 and info[0] == view_old
    # ... until the engine rebuilds it in place (ConstructTextureViewOfExistingBacking passes it as `existing`)
    v1b = call(0x01BCA490, dict(rdi=bk, rsi=B(REQ), rdx=v1))
    assert v1b == v1 and dll.fixture_info(base, v1, info) == 1 and info[0] != view_old
    st = C.c_uint32()
    assert dll.fixture_state(base, bk, C.byref(st)) == 1 and st.value == 0x10000005, hex(st.value)  # flags 0x88 -> state kind 5
    print("lane 1 (existing root): same backing/root, +70/+72/tag kept, image 16x16x80 replaced, inline token swapped, root bits, stale view rebuilt in place, state block rebuilt", flush=True)
    # identical description again (third entry of the builder, e.g. a later quality change) stays native
    r3 = lane(DESC, r1)
    assert r3 == r1 and dll.fixture_extent(base, bk, ext) == 1 and tuple(ext[:3]) == (8, 8, 40)

    # ---- second root of the builder (0B3F2770, call return 04249B96, format 3E) behaves the same
    put(DESC + 0x100, desc(8, 8, 40, 3, 0x3E, 1))
    s1 = lane(DESC + 0x100, 0, ret=0x04249B96)
    assert s1 >= base + heap and s1 != MARK
    s2 = lane(DESC + 0x100, s1, ret=0x04249B96)
    assert s2 == s1
    print("0B3F2770 root (04249B96, format 3E): fresh then in-place re-description native", flush=True)

    # ---- every case the owner does not own replays stock and writes nothing
    def stock(name, regs_existing, desc_off=0, key=0, ret=0x04249A98, host=False, cover=None):
        areas = [(rb, 0x80), (rr, 32)] if cover is None else cover
        pre = [snap(a, n) for a, n in areas]
        got = lane(desc_off, regs_existing, ret=ret, key=key, host=host)
        assert got == MARK, (name, hex(got))
        assert [snap(a, n) for a, n in areas] == pre, name + ": stock replay must not have written"
    stock("invalid description (stock NULL path)", r1, DESC + 0x80)
    stock("format without native mapping", r1, DESC + 0xC0)
    stock("keyed (transient) root with existing", r1, DESC, key=0x00010002)
    stock("host/thunk return word", r1, DESC, host=True)
    stock("existing-arm return word 04236D08", r1, DESC, ret=0x04236D08)
    FAKE = 0x0B11_0000  # legacy root: right vtable, backing that this owner never created
    put(FAKE, struct.pack("<Q", B(G(0x0A398DB8))) + struct.pack("<Q", B(FAKE + 0x100)) + bytes(0x100) + struct.pack("<Q", B(G(0x0A398C50))) + bytes(0x100))
    stock("legacy root (backing not native)", B(FAKE), DESC, cover=[(FAKE, 0x120)])
    put(FAKE + 0x400, bytes(0x40))
    stock("object that is not a root", B(FAKE + 0x400), DESC, cover=[(FAKE + 0x400, 0x40)])
    put(FAKE + 0x600, struct.pack("<Q", B(G(0x0A398DB8))) + struct.pack("<Q", 0) + bytes(0x40))
    stock("root without backing", B(FAKE + 0x600), DESC, cover=[(FAKE + 0x600, 0x40)])
    print("stock replays (no guest write): invalid desc, unmapped format, keyed root, host/thunk and existing-arm callers, legacy root/backing, non-root, empty root", flush=True)

    # ---- 01BCBCD0 / 01BC7E10: existing native backing re-describes in place; no inline view -> stock for flag 8
    plain = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=0x0, r9=0), (0, 0))
    assert plain >= base + heap and plain != MARK and u64(plain - base + 40) == 0
    pb = plain - base
    pre = snap(pb, 0x60)
    assert call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=0x8, r9=0), (0, plain)) == MARK | 5, "flag 8 on a backing without inline view: stock keeps its failure"
    assert snap(pb, 0x60) == pre
    again = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC + 0x40), rdx=1, rcx=0, r8=0x0, r9=0), (0, plain))
    assert again == plain and u16(pb + 58) == 16 and u16(pb + 70) == 1
    assert dll.fixture_extent(base, plain, ext) == 1 and tuple(ext[:3]) == (16, 16, 80)
    c7 = call(0x01BC7E10, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=2, r8=0, r9=0x88), (0, B(CLR), 0, bk))
    assert c7 == bk, "01BC7E10 existing native backing (a11) re-describes in place"
    assert dll.fixture_extent(base, bk, ext) == 1 and tuple(ext[:3]) == (8, 8, 40)
    print("01BCBCD0 / 01BC7E10 existing native backing: in place; flag 8 without inline view replays stock", flush=True)
    assert not traps, traps
    assert dll.fixture_retire(base, 0) == 1


def main():
    args = sys.argv[1:]
    src = ROOT / "crates/skylinevice-arena-host/src"
    if "--src" in args:
        i = args.index("--src")
        src = Path(args[i + 1]).resolve()
        del args[i : i + 2]
    T.SRC = src
    elf, baseline, *staged = args
    stock_checks(elf, [baseline, *staged], src)
    scene, iats, patches = T.preflight(elf, [baseline])
    dll = T.compile_fixture()
    env = T.execute(scene, iats, patches, dll)
    run(env)
    env[0].fixture_shutdown()
    print("survey stop r3b-4a: all checks passed", flush=True)


if __name__ == "__main__":
    main()
