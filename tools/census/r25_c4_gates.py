#!/usr/bin/env python3
"""r25 c4 gate census: 014C9990 aux callers, typed-grid callers, 0386A7B4 and 0386894B.

GPU-free and read-only. Usage: python -I tools/census/r25_c4_gates.py [eboot.elf] [out.tsv]

1. Byte-checks the argument-setup window of every caller and of the 014C9990 body against
   the retail ELF (so the recipe table below is tied to the bytes, not to prose).
2. Re-evaluates the structured/raw lane of `plan_buffer_view` (startup_prim_misc.rs, a port of
   014CA270) for each 014C9990 caller from the title tables read out of the ELF, including the
   pure validator 01364420, and proves the shared 014C9BB4 cut never refuses these shapes.
3. Writes target/census/r25-gates-c4.tsv.
"""
import struct
import sys
from pathlib import Path

ELF = Path(sys.argv[1] if len(sys.argv) > 1 else "D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
OUT = Path(sys.argv[2] if len(sys.argv) > 2 else "D:/SkylineVice/target/census/r25-gates-c4.tsv")

_f = open(ELF, "rb")
_h = _f.read(64)
_segs = []
_f.seek(struct.unpack_from("<Q", _h, 32)[0])
_es, _n = struct.unpack_from("<HH", _h, 54)
for _ in range(_n):
    _t, _fl, _off, _va, _pa, _fs, _ms, _al = struct.unpack_from("<IIQQQQQQ", _f.read(_es))
    if _t == 1:
        _segs.append((_va, _off, _fs))


def rd(va, n):
    for v, o, fs in _segs:
        if v <= va < v + fs:
            _f.seek(o + va - v)
            return _f.read(n)
    raise KeyError(hex(va))


WINDOWS = (
    ('033126E8', 0x033126C8, 'bf00010000be24000000ba0100000031c941b8080100004531c96a006a006a2de8a3721bfe'),
    ('014CC721', 0x014CC6FE, '4489e7be20000000ba01000000488d4da841b8080000004531c941526a006a2d4d89dee86ad2ffff'),
    ('03C58288', 0x03C5826D, '4489f7be10010000ba0100000041b8080000004531c9506a006a2de8031787fd'),
    ('0394FC19', 0x0394FBF2, '4883ec0841bc2d000000be4800000031d24889d941b8080000004531c9ff35d3a83d0941574154e8729db7fd'),
    ('0394FC6F', 0x0394FC4D, '4883ec08488d4db0be5c00000031d241b8080000004531c9ff3585a83d0941574154e81c9db7fd'),
    ('029A1F6B', 0x029A1F47, '4883ec08bf04000000be04000000ba0100000041b8880000004531c9506a2a68ff000000e86039c3ff'),
    ('025236B0', 0x02523689, '4883ec084531f6bf00100000be0c000000ba0100000031c941b8880000004531c96a0041566a2de81b220b00'),
    ('0386A7B4', 0x06480405, '4883ec08b84800000031ff4889da4c89f141b8010000004531c94154415450e867a23efd'),
    ('02750F2B', 0x02750F04, 'bf0e000000be0f0000004c89f94d89e041b9a8000000c5f857c0c4c178110424488b15cd5b690ae830791101'),
    ('02750FFC', 0x02750FDF, 'bf10000000be110000004889d94d89e041b9a8000000488b150c5b690ae85f781101'),
    ('014C9990', 0x014C9990, '554889e54157415641554154534883ec28488b050006f20848894db08955bc897dc0488b5d204589cd4589c64189f4488b00488945d0'),
    ('014C9A9B', 0x014C9A9B, '408a7518448a7d108b55c041f6c6e00f85de010000c4c278f3ceb9090100000f94c0c4c270f7ce08c10f84b0010000895308b800f0ffff4181e4ff0f0000410fb6cf23430c4409e04180ffff6689430c400fb6c68b75bc0f44c8b84080ffff23431041c0e503664489730e83e13f4180e518c1e1074080e6034108f509c1410fb6c509c8488b4db066894310c74314000000004885c90f84b0000000'),
    ('014C9B37', 0x014C9B37, '4c8b69104d85ed0f84a30000004c896b1841f6c608747348b800000000ffffffff31f6488945c4c745cc00000000488b432848895808c640101466c74016ffffc74012ffffffff0fb74b0c8b430881e1ff0f00000fafc185c00f848d0100008d56ff0fafd139c2760931d2f7f129f08945c8488b7b28488d55c44889dee8b706000084c00f8408010000'),
    ('014C9C7A', 0x014C9C7A, '4489f02517fdffff83c0fd83f8fd0f873cfeffff4889dfbe01000000ba010000004489f14531c0e8fa167000408a75188b55c0e918feffff')
)

for name, va, hexbytes in WINDOWS:
    want = bytes.fromhex(hexbytes)
    got = rd(va, len(want))
    if got != want:
        sys.exit(f"byte mismatch for {name} at ELF {va:#010x}")


# ---- plan_buffer_view structured / raw lane over the title tables -------------------------
CONV = struct.unpack("<183Q", rd(0x09EC51A0, 183 * 8))
ALIAS = rd(0x09EC5760, 0x3D * 10)


def element(fid):
    n = CONV[fid] & 0xFFFFFFFF
    if n > 0x3C:
        return None
    row = 10 * (n & 0x3F)
    nbytes = ALIAS[row + 3] << ALIAS[row]
    return nbytes, min(nbytes, 4)


def validate(fmt, swizzle):
    """Port of 01364420 (0 = success)."""
    if fmt > 0xB6:
        return 1
    n = CONV[fmt] & 0xFFFFFFFF
    if n > 0x3C:
        return 1
    bit = 1 << n
    masks = {5: 0x79403BF800F7FE8, 6: 0x400033F800F77C0, 7: 0x238800E5700}
    for shift in (0, 3, 6, 9):
        sel = (swizzle >> shift) & 7
        if sel in masks and not bit & masks[sel]:
            return 1
    return 0


def structured_plan(count, stride, kind_sel, backing_nonnull=True):
    kind_word = (kind_sel & 0x3F) << 7
    if kind_word & 0x1F00 == 0x1600:
        lane, v16, v15, v18 = "structured", 5, 0x204, stride
        if stride == 0:
            return None
    elif kind_word & 0x1F80 == 0x1380:
        lane, v16, v15, v18 = "raw", 5, 4, 1
    else:
        return None
    el = element(v16)
    v20, v21 = el if el else (0, 0)
    if v18 & (v21 - 1) or (v18 and v20 > v18):
        return None
    if validate(v16, v15):
        return None
    if not backing_nonnull:
        return None
    return lane, count * stride


# ---- recipes decoded from the verified windows ---------------------------------------------
# (site, count, stride, mode, src, flags, sub, sel1, sel2, prior)
CALLERS = (
    ("033126E8", 0x100, 0x24, 1, "null", 0x108, 0, 0x2D, 0, 0),
    ("014CC721", "r12d", 0x20, 1, "{r13 buf, r12d*32, 0}", 0x8, 0, 0x2D, 0, 0),
    ("03C58288", "[0D43....]", 0x110, 1, "{rbx buf, count*0x110, 0}", 0x8, 0, 0x2D, 0, 0),
    ("0394FC19", "[global]", 0x48, 0, "{[global] ptr, count*72, 0}", 0x8, 0, 0x2D, 0, "[0CD2A4E8]"),
    ("0394FC6F", "[global]", 0x5C, 0, "{[global] ptr, count*92, 0}", 0x8, 0, 0x2D, 0, "[0CD2A4F0]"),
)
proof = {}
for site, count, stride, mode, src, flags, sub, sel1, sel2, prior in CALLERS:
    n = count if isinstance(count, int) else 1
    plan = structured_plan(n, stride, sel1)
    assert plan is not None and plan[0] == "structured", site
    assert (flags & 0xE0) == 0 and flags in (8, 0x108)
    proof[site] = plan

# grid callers: 025D58D0(count, stride, kind, src, flags, mode; sel1, sel2, prior)
assert 4 * 4 == 0x10 and 0x1000 * 0xC == 0xC000

ROWS = []
P = "c4"


def row(root, site, fn, kind, owner, cond, evidence, obs, fix, note):
    ROWS.append((P, root, site, fn, kind, owner, cond, evidence, obs, fix, note))


MISC = "startup_prim_misc.rs:skylinevice_prim_misc_bind_structured_factory (cut 014C9BB4, attach_ps5_prim_misc.py:_STRUCTURED_CALL)"
R9 = "mode8 pump/64D2A90 (g7 shard-postgroup)"
common = ("shared 014C9BB4 cut: plan_buffer_view(structured, kind 0x2D) accepts for any stride 1..0xFFF "
          "(conv[5]=1 byte elements, validate(5,0x204)==0, backing nonnull from the stock owned allocation); "
          "refusal arms (kind/format, unbacked, alignment) unreachable")
row(R9, "033126E8", "014C9990 sub_14C9990", "native", MISC,
    "count 0x100 stride 0x24 mode 1 src null flags 0x108 sel 2D/0 prior 0 -> 9216 B structured, owned alloc, nothing seeded",
    "r25_c4_gates.py window 033126C8..033126ED + " + common, "observed-menu-x1", "closed",
    "published 0BF0FEE8 (CRenderer); consumer lowering is crenderer_init (attach_ps5_crenderer_init.py, wired at attach_ps5_arena.py:4682). g7 'uncovered' was the missing prologue hook, not a missing cut")
row(R9, "014C9CA1", "01BCB3A0 sub_1BCB3A0 (inside 014C9990, flags&0x108 only)", "native",
    "startup_prim_texfamily.rs:WHICH_STATE_BLOCK (attach_ps5_prim_texfamily.py ENTRIES 01BCB3A0)",
    "admits b!=0, mips*slices=1, only while [0E3B51E0] (id freelist) == 0; otherwise stock replay of the free-list pop",
    "014C9C7A window: flags 0x108 falls through to call 01BCB3A0(rdi=shell, esi=1, edx=1, ecx=flags, r8=0); return 014C9CA6 not in EXISTING_ARM_RETURNS",
    "static", "open",
    "WITNESS: qword at ELF 0E3B51E0 (PE 0E3C51E0) == 0 at the first 014C9CA1 and 025D59FD call; nonzero means the stock pop runs against an unpublished device freelist")
row(R9, "014CC721", "014C9990 sub_14C9990", "native", MISC,
    "count r12d stride 0x20 mode 1 src {r13 buf, r12d*32, 0} flags 8 sel 2D/0 prior 0 -> structured, owned alloc seeded with exactly r12d*32 bytes",
    "window 014CC6FE..014CC726 + " + common + "; r12d==0 returns null before the cut (014C9BE7 imul test)", "observed-menu-x1", "closed",
    "stored at indexed slot +0x20 (014CC72E); temp freed 014CC73B")
row(R9, "03C58288", "014C9990 sub_14C9990", "native", MISC,
    "count [global] stride 0x110 mode 1 src {rbx, count*0x110, 0} flags 8 sel 2D/0 prior 0 -> structured seeded with its full length",
    "window 03C5826D..03C5828D + " + common, "observed-menu-x1", "closed", "published 0D42B148; later 03C582D0 fills it on the CPU")
row(R9, "0394FC19", "014C9990 sub_14C9990", "native", MISC,
    "count [global] stride 0x48 mode 0 src {ptr, count*72, 0} flags 8 sel 2D/0 prior [0CD2A4E8] -> structured seeded with its full length",
    "window 0394FBF2..0394FC1E + " + common + "; prior root vtable 0A3DB2F0 slot1 == 002F0BE0 so 014C99F4 disposes via 0330C590 -> 002F2630 -> 002F272C retire before the new shell",
    "observed-menu-x1", "closed", "published 0CD2A4E8")
row(R9, "0394FC6F", "014C9990 sub_14C9990", "native", MISC,
    "count [global] stride 0x5C mode 0 src {ptr, count*92, 0} flags 8 sel 2D/0 prior [0CD2A4F0] -> structured seeded with its full length",
    "window 0394FC4D..0394FC74 + " + common, "observed-menu-x1", "closed", "published 0CD2A4F0; source temp freed 0394FC92")
row(R9, "014C9BB4", "014C9990 -> 014CA270 (shared cut)", "owner-refusal", "startup_prim_misc.rs:structured_view/finish_bind (Err -> STOP)",
    "bind errors that trap: count*stride wraps u32 (checked_mul), view range > object, logical size > maxStorageBufferRange, no startup device",
    "014CC721/03C58288/0394FC19/0394FC6F counts come from engine globals (not statically bounded); 033126E8 is constant 9216 B", "static", "open",
    "WITNESS: log edi at 014C9990 entry for sites 014CC721, 03C58288, 0394FC19, 0394FC6F (need count*stride < 2^27) and that the startup Vulkan device exists at first call")
row(R9, "014C9CC9", "int 41 in 014C9990 (view failed)", "guarded", "stock INT 41", "reached only when 014CA270 returns 0 (plan refused AND pool empty)",
    "unreachable for the five shapes above (plan accepts); stays reachable for foreign shapes", "static", "closed", "kept stock on purpose")
row(R9, "aux readers", "0092C592 02081608 020817D5 023FEBA5 023FEC36 0649096B 064909FB (0BF0FEE8); 0014D9C9 0014EC81 081E1BC4 08247037 (0D42B148); 025FFAB9 064DE3C7 (0CD2A4E8); 025FFB70 064DE3D3 (0CD2A4F0)",
    "stock-safe", "stock CPU binding cache + startup_reader_chokes.rs (misc::live_descriptor)",
    "cache write [ctx+0x40+idx*8]=[obj+0x28] and the id probe [obj+0x12]-1 >= limit: aux+0x18 is never dereferenced here; id stays 0 (flags 8) or unwritten by the native state block (0x108) so the probe skips",
    "xref scan of the four globals (scratch/r25-c4/xrefs.txt) + disassembly", "static", "closed",
    "the descriptor itself is resolved at the flush/bind choke through live_descriptor; real GPU bind of these buffers is the bind-builder packages' (c3/c8) consumer, unwitnessed")

row(R9, "029A1F6B", "025D58D0 CreateRetailTypedDisplayGridBuffer", "native",
    "startup_prim_grid_roots.rs:ADMITTED_CALLS 029A1F70 (shared grid-root owner)",
    "count 4 stride 4 kind 1 src {16 B zero seed, len 0x10, borrowed 0} flags 0x88 mode 0 sel FF/2A prior 0 -> admitted(): prior 0, flags<=0xFFFF, 16 B <= 64 MiB, seed 16 <= 16, not borrowed",
    "window 029A1F47..029A1F70; only consumer is 0135DB40 raw view at 029A1F97", "observed-menu-x1", "closed",
    "g7 'per-caller admission not checked' was a generator gap: 029A1F70 is already in ADMITTED_CALLS")
row(R9, "025236B0", "025D58D0 CreateRetailTypedDisplayGridBuffer", "native",
    "startup_row189_vfx_vbuffer.rs (attach_ps5_row189_vfx_vbuffer.py replaces child 02523670 at 025235BE)",
    "count 0x1000 stride 0xC kind 1 src null flags 0x88 sel 2D/0 prior 0 -> whole child replaced, view cell 0D069C08; readers 002F0F98 002F1472 0092161E, binders 020784B0 02078521 020814FD 023FDEFE 064904D1, trackers 02F9266D 02F93028 031D8AD6 031D98FA 06F6DAF2 all listed in the owner",
    "window 02523689..025236B5; owner docs", "observed-menu-x1", "closed",
    "not a grid-root arm: the per-call arm precedes the 025D58D0 entry, so 025236B5 correctly stays out of ADMITTED_CALLS")
row(R9, "025D59FD", "01BCB3A0 sub_1BCB3A0 (pair half inside 025D58D0)", "native",
    "startup_prim_texfamily.rs:WHICH_STATE_BLOCK",
    "rdi=root, esi=1, edx=1, ecx=flags|0x80 (state kind 5), r8=0 for EVERY replayed 025D58D0 caller; mips*slices=1 so admitted for all of them",
    "025D59EA..025D59FD bytes; 025D5A02 not in EXISTING_ARM_RETURNS", "static", "open",
    "WITNESS: same 0E3B51E0 freelist==0 as 014C9CA1; admitted grid roots (grid_roots.rs) skip this call entirely")

row(R9, "0386A7B4", "01BC71C0 BuildAuxiliaryColorTargetView (in 0386A690 key==0 arm, caller 064801E0@06480424)", "native",
    "startup_prim_texfamily.rs:WHICH_AUX_COLOR_VIEW/WHICH_COLOR_BACKING (shared primitive, caller_admitted: 0386A788/0386A7B9 not in EXISTING_ARM_RETURNS)",
    "desc {w,h from global qword, cnt 1, kind 1, fmt 0x37, tile FF, samples 0, mips 1, f13=r12b=0}: desc_valid, not depth class, fmt is in OWNER_CODES, 2D => target_view accepts when the backing came from 1BC7E10 (which 6) at 0386A788",
    "window 06480405..06480429; r12d zeroed at 06480320; 0386A690 entry replays stock for return 06480429", "observed-menu-x1", "open",
    "WITNESS: the two dwords of the extent global read at 064803B6 (nonzero, <=16 bit) and no INT41 at 0386A8FE; the QR resources (03023600) never reach this arm: attach_ps5_arena.py:3248 replaces their 0386A690 calls")
row(R9, "0386894B", "040D4180 InitTransientTextureBackingNode (inside 03868860)", "native",
    "startup_prim_keyedextra.rs:SAMPLED_RETURNS += 02750F30, 02751001 (r25 c4)",
    "03868860(0E,0F,prior=[0ADE6AF8],desc{S,S,1,k1,0x31,FF,0,1,0,0}, flags 0xA8) and (10,11,[prior],desc{2S,2S,1,k1,0x3D,FF,0,1}, 0xA8): constant recipes, usage 0xA8 within KNOWN_USAGE 0x1E8, formats 0x31/0x3D have vk_formats rows, prior is this call's own previous result",
    "windows 02750F04..02750F30 and 02750FDF..02751001; row180_p3 only byte-checks these sites (attach_ps5_row180_p3.py WINDOWS) and never replaced them", "observed-menu-x1", "open",
    "WITNESS: first call has prior==0 and publish_texture logs no 'left stock'; the later 01BCA490 sampled-view request (02751043) stays on the deferred stock arm; trailmapRender bind remains the p3 focused trap (startup_row180_p3_bind.rs)")
row(R9, "03868845", "03868860", "owner-refusal", "startup_row180_c26.rs (c26 bank)", "excluded from SAMPLED_RETURNS on purpose; c26 owns it", "keyedextra unit test", "static", "closed", "unchanged")

OUT.parent.mkdir(parents=True, exist_ok=True)
cols = ("pkg", "root", "site_elf", "function", "kind", "owner", "condition", "stock_evidence", "observed_or_static", "fix_status", "note")
with open(OUT, "w", newline="", encoding="utf-8") as fh:
    fh.write("\t".join(cols) + "\n")
    for r in ROWS:
        fh.write("\t".join(str(c).replace("\t", " ").replace("\n", " ") for c in r) + "\n")
kinds = {}
for r in ROWS:
    kinds[(r[4], r[9])] = kinds.get((r[4], r[9]), 0) + 1
print("windows ok:", len(WINDOWS), "rows:", len(ROWS), dict(sorted(kinds.items())))
print("structured plans:", proof)
