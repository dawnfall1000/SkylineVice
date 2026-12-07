"""Row-180 C26 mode-2 slice planner: checked cuts for the native display bank.

Planner cut (`03864662 CALL 03864800`), per-slice view window (`03864750..03864771`),
teardown entry cuts (`06471FDD`, `06472258`) and reader guards. See
arena-host/src/startup_row180_c26.rs for the recovered recipes and target/handoff-row180-c23c26.md.

Native status (EAX): 0 stock (exact original return word and registers), 1 native, anything
else a focused UD2. The `03868823` scene-flag read and `03868800/03868860/08543290/0386A650`
stay untouched stock code (check-only anchors): the shared keyed entry is not reserved.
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


from installers.symbols import sym
import struct

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {op: f"skylinevice_row180_c26_{op}".encode() for op in ("plan", "slice", "retire", "guard", "lower", "scalar", "binding")}
EXPORTS = tuple(_SYMBOLS.values())

PLAN = (sym("Row180C26PlanAnchor4"), "e899010000")
CONSTRUCT_VIEW = sym("ConstructTextureViewOfExistingBacking")
SLICE = (sym("Row180C26SliceAnchor5"), "488b35e9746908488b14c14885f60f848f000000488b7e08488d75b4e80f5036fe")
SLICE_ROOT_CELL = sym("Row180C26SliceRootCell")
SLICE_FAIL = sym("Row180C26SliceFail")
RETIRE = ((sym("Row180C26RetireAnchor11"), "488b3d149ca805"), (sym("Row180C26RetireAnchor12"), "488b3d9999a805"))

# Check-only: the title's own failure/assert path, the 03868823 scene-flag read, the planner
# and its owner prologues, the callers whose return words the native owner admits.
ANCHORS = (
    (sym("CreateKeyedColorTargetWithMipUsage"), "4589c14989c84889d1"),
    (sym("C26_BuildReflectionProbeDisplayBank"), "554889e54157415641554154534883ec78"),
    (sym("Row180C26AnchorsAnchor15"), "554889e54157415641554154534883ec"),
    (SLICE_FAIL, "cd41e96aff"),
    (sym("Row180C26AnchorsAnchor16"), "488b0dd0746908488b55a8"),
    (sym("Row180C26PlanAnchor4") - 2, "89df"),
    (sym("Row180C26AnchorsAnchor17"), "e8fe060000"),
    (sym("Row180C26AnchorsAnchor18"), "bf02000000"),
    (sym("Row180C26AnchorsAnchor19"), "488b1d0fb7af05"),
    (sym("Row180C26AnchorsAnchor20"), "e81a590000"),  # 0386A650 keyed depth: reached only by stock replay now
    # RBP frame of 038645A0 read by the slice window (see FRAME): the prologue that fixes the
    # frame, the stores that fill the view request and index, and the loop tail that reloads them.
    (sym("Row180C26AnchorsAnchor15"), "554889e54157415641554154534883ec48"),
    (sym("Row180C26AnchorsAnchor22"), "488b0d3d7569084489f8c745b000000000488955a08b75b048bf0000000000060000c745b40200000089c04889559848897dc8488945a88975c0448975b8c745bc01000000c745c406000000"),
    (sym("Row180C26AnchorsAnchor23"), "488b55a88345b00648ff4da0488904d18d4201488b55987588e9e3fe"),
)

# RBP-relative layout at the slice window (validated from the ELF bytes at 03864704..03864750 by
# test_ps5_row180_c26.frame_offsets, which decodes them): the view request handed to 01BC9780 starts
# at rbp-0x4C = {selector 2, first mip = level (r14d), mip count 1, first layer = [rbp-0x40], layers 6};
# [rbp-0x50] is the running layer base (+6 per probe, copied to [rbp-0x40]); [rbp-0x58] is the 64-bit
# slice-table index (level*16 + probe); [rbp-0x60]/[rbp-0x68] the remaining probe count.
FRAME = {"index": 0x58, "base": 0x50, "selector": 0x4C, "level": 0x48, "mips": 0x44, "layers": 0x3C}

# Catalog of C26 cell reads (rel32 scan plus IDA xrefs): (site, load bytes,
# disp offset). Teardown (06471FD0/06472240) is null-tested stock code behind the retire
# cuts; 063E3860 only zeroes the CPU table.
GUARDS = (
    (sym("Row180C26GuardsAnchor24"), "4c8b251bb25c0b", 3),
    (sym("Row180C26GuardsAnchor25"), "488b35acefce0a", 3),
    (sym("Row180C26GuardsAnchor26"), "488b05f6fb0a0c", 3),
    (sym("Row180C26GuardsAnchor27"), "488b050bbf0a0c", 3),
    (sym("Row180C26GuardsAnchor28"), "488b056a62d80b", 3),
    (sym("Row180C26GuardsAnchor29"), "488b0554b2980a", 3),
    (sym("Row180C26GuardsAnchor30"), "488b15a0ae980a", 3),
    (sym("Row180C26GuardsAnchor31"), "488b3d16ae980a", 3),
    (sym("Row180C26GuardsAnchor32"), "488b05faad980a", 3),
    (sym("Row180C26GuardsAnchor33"), "4c8b152f7faa09", 3),
    (sym("Row180C26GuardsAnchor34"), "488b154a134007", 3),
    (sym("Row180C26GuardsAnchor35"), "488b05da7d2d07", 3),
    (sym("Row180C26GuardsAnchor36"), "488b059c8da805", 3),
    (sym("Row180C26GuardsAnchor37"), "488b0dad8da805", 3),
    (sym("Row180C26GuardsAnchor38"), "488b057f8da805", 3),
    (sym("Row180C26GuardsAnchor39"), "488b056d8da805", 3),
    (sym("Row180C26GuardsAnchor40"), "488b05f28ca805", 3),
    (sym("Row180C26GuardsAnchor41"), "488b1d238da805", 3),
    (sym("Row180C26GuardsAnchor42"), "488b0defb52807", 3),
    (sym("Row180C26GuardsAnchor43"), "488b05c65da805", 3),
    (sym("Row180C26GuardsAnchor44"), "488b052b57a805", 3),
    (sym("Row180C26GuardsAnchor45"), "4c8b35e856a805", 3),
    (sym("Row180C26GuardsAnchor46"), "488b3de655a805", 3),
    (sym("Row180C26GuardsAnchor47"), "488b058853a805", 3),
    (sym("Row180C26GuardsAnchor48"), "488b157c53a805", 3),
    (sym("Row180C26GuardsAnchor49"), "488b05ca52a805", 3),
    (sym("Row180C26GuardsAnchor50"), "488b056c52a805", 3),
    (sym("Row180C26GuardsAnchor51"), "488b052852a805", 3),
    (sym("Row180C26GuardsAnchor52"), "488b150151a805", 3),
    (sym("Row180C26GuardsAnchor53"), "488b05804ea805", 3),
    (sym("Row180C26GuardsAnchor54"), "488b05024ea805", 3),
    (sym("Row180C26GuardsAnchor55"), "488b3d7143a805", 3),
    (sym("Row180C26GuardsAnchor56"), "488b055442a805", 3),
    (sym("Row180C26GuardsAnchor57"), "488b155542a805", 3),
    (sym("Row180C26GuardsAnchor58"), "488b355642a805", 3),
    (sym("Row180C26GuardsAnchor59"), "488b3d5742a805", 3),
    (sym("Row180C26GuardsAnchor60"), "488d056b40a805", 3),
    (sym("Row180C26GuardsAnchor61"), "488b0d5440a805", 3),
    (sym("Row180C26GuardsAnchor62"), "488b05563fa805", 3),
    (sym("Row180C26GuardsAnchor63"), "488b0d14772807", 3),
    (sym("Row180C26GuardsAnchor64"), "488b05dc3ea805", 3),
    (sym("Row180C26GuardsAnchor65"), "488b05e2752807", 3),
    (sym("Row180C26Readers3Bind"), "488b0545d42607", 3),
)

# Lowered readers (native-owned cell: take the stock "untracked resource" arm instead of the console
# bookkeeping). Each is `mov reg,[cell]` followed by `mov rdx,[rax+8]; test rdx,rdx; jz SKIP`, then
# the stock-only `RecordResourceAccessBookkeeping(ctx, 0|1, ..., 0x83|0x85)` call (0023F890, console
# cache/hazard tracking for ids below word 0E7BBC50). A null backing takes SKIP in the stock code, so
# native-owned images (no console object, tracked by the Vulkan owner) rejoin there. Window bytes, the
# checked tail and the SKIP rejoin (site, window, tail, skip, cell).
SKIP_READERS = (
    (sym("Row180C26SkipReadersAnchor67"), "488b0508af980a", "488b50084885d27440", sym("Row180C26SkipReadersSite68"), sym("Row180C26PlannerLut")),
    (sym("Row180C26SkipReadersAnchor70"), "488b05474b1809", "488b50084885d27434", sym("Row180C26SkipReadersSite71"), sym("Row180C26SliceRootCell")),
    (sym("Row180C26SkipReadersAnchor73"), "488b05235fa805", "488b50084885d27440", sym("Row180C26SkipReadersSite74"), sym("Row180C26SkipReadersGlobal75")),
    (sym("Row180C26SkipReadersAnchor76"), "488b05cc5ea805", "488b50084885d27440", sym("Row180C26SkipReadersSite77"), sym("Row180C26SkipReadersGlobal78")),
    (sym("Row180C26SkipReadersAnchor79"), "488b05755ea805", "488b50084885d27440", sym("Row180C26SkipReadersSite80"), sym("Row180C26SkipReadersGlobal81")),
    (sym("Row180C26SkipReadersAnchor82"), "488b051e5ea805", "488b50084885d27440", sym("Row180C26SkipReadersSite83"), sym("Row180C26PresenceGlobal10")),
    (sym("Row180C26SkipReadersAnchor85"), "488b055d40a805", "488b50084885d2743d", sym("Row180C26SkipReadersSite86"), sym("Row180C26PresenceGlobal10")),
)
# 064763D9: `mov rcx,[LUT]` + `mov r14,[rax-28h]` (rax = TLS base, the renderer context), then the same
# `mov rdx,[rcx+8]; test rdx,rdx; jz SKIP` shape. Native replays the r14 load and rejoins at SKIP.
LUT_CONTEXT = (sym("Row180C26LutContextAnchor6"), "488b0d189028074c8bb0d8ffffff", "488b51084885d27431", sym("Row180C26LutContextSite7"), sym("Row180C26PlannerLut"))
# Presence test of the face depth array (06475CB9): `cmp qword [BEFBC18],0 ; jz 06475E43`.
# Native bank owns BEFBC18 -> ZF clear (it is present); no native owner -> stock compare.
PRESENCE = (sym("Row180C26PresenceAnchor9"), "48833d575fa80500", sym("Row180C26PresenceGlobal10"))


# (logical reader VA, actual cut, full stock window, native rejoin). The format
# and dimension windows cut at the first dereference, after unrelated setup.
SCALARS = (
    (sym("Row180C26GuardsAnchor28"), sym("Row180C26ScalarsSite89"), "488b40084885c00f84f60900000fb74038", sym("Row180C26ScalarsSite90")),
    (sym("Row180C26GuardsAnchor33"), sym("Row180C26ScalarsSite92"), "4d8b4208c4c37920403f03", sym("Row180C26ScalarsSite93")),
    (sym("Row180C26GuardsAnchor47"), sym("Row180C26ScalarsSite95"), "488b700866b801008a563e80fa0374040fb7463c488b99d8ffffff31c980fa020f94c131d28d4c890166f7f1", sym("Row180C26GuardsAnchor48")),
    (sym("Row180C26GuardsAnchor51"), sym("Row180C26ScalarsSite98"), "488b4008c5f96e4038", sym("Row180C26ScalarsSite99")),
)

# Verified CPU cache paths. Native results are opaque identities, never a fake
# console record. The shared probe must resolve these before touching +0x18.
BINDS = (
    (sym("Row180C26GuardsAnchor24"), sym("Row180C26BindsSite101"), "4c89e0"),
    (sym("Row180C26GuardsAnchor25"), sym("Row180C26BindsSite103"), "4889f0"),
    (sym("Row180C26GuardsAnchor34"), sym("Row180C26BindsSite105"), "4889c8"),
    (sym("Row180C26BindsSite106"), sym("Row180C26BindsSite126") + 3, ""),  # descriptor lives past the packed dimensions read
    (sym("Row180C26GuardsAnchor52"), sym("Row180C26BindsSite108"), "4889c8"),
)


# Stock preparation / clear selection. Only defer a guard to the actual CALL
# when the preceding cells are copied, not dereferenced. Preserve all stash
# stores and the original return word on stock dispatch.
PREPARE_CALLS = (
    (sym("Row180C26GuardsAnchor31"), "488b3d16ae980a4c897c241848c780e0ffffff00000000", sym("C26_LUT_GenerateMips_Call"), "e84935c1fe", sym("Row180C26PlannerLut")),
    (sym("Row180C26GuardsAnchor46"), "488b3de655a805", sym("C26_Cube_GenerateMips_Call_A"), "e8b11451fb", sym("Row180C26PrepareCallsGlobal114")),
    (sym("Row180C26GuardsAnchor55"), "488b3d7143a805", sym("C26_Cube_GenerateMips_Call_B"), "e83c0251fb", sym("Row180C26PrepareCallsGlobal114")),
)
# Inputs consumed by the first target/bind builder in each straight-line
# block. A bank allocates each group atomically; the first check dominates the
# other loads. Verify every excluded byte window rather than layering hooks.
COALESCED_GUARDS = frozenset((
    sym("Row180C26GuardsAnchor37"), sym("Row180C26GuardsAnchor38"), sym("Row180C26GuardsAnchor39"),  # face MRT/depth setup past the branch at 06472E57
    sym("Row180C26GuardsAnchor41"),                          # cube/depth alternative
    sym("Row180C26GuardsAnchor57"), sym("Row180C26GuardsAnchor58"), sym("Row180C26GuardsAnchor59"),  # face binding, alternate arm jumps past this block
))


def _build(scene_rva, export_iat_rva, read_bytes):
    iats = {name: export_iat_rva(sym) for name, sym in _SYMBOLS.items()}
    patch, code = [], bytearray()

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 C26 bytes at ELF {site:08X}")

    def begin(site, original):
        check(site, original)
        entry = scene_rva + len(code)
        patch.append((_pe(site), original, entry, b"\xe9"))
        return _Thunk(entry, _pe(site), original, iats)

    def stock_call(t, site, original):
        stock = _StockCall(t.base + len(t.code))
        stock.stock_call(site, bytes.fromhex(original))
        t.emit(stock.code)

    for site, original in ANCHORS:
        check(site, original)
    # 03868823: the scene-flag read is either stock or the late-effects reader guard (an E9
    # window of the same 8 bytes). Either way it is not ours and stays in place.
    head = read_bytes(_pe(sym("Row180LateEffectsRow180LateEffectsAnchor63")), 8)
    if head != bytes.fromhex("48833d7d1d6b0800") and head[0] != 0xE9:
        raise ValueError("Unexpected row 180 C26 bytes at ELF 03868823")

    # Planner: SysV (image, rbp, levels = original EDI, size = original ESI).
    site, original = PLAN
    t = begin(site, original)
    t.emit("89fa" "89f1" "4889ee")
    t.image()
    t.call("plan")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume()  # stock returns nothing the continuation reads
    t.at("stock")
    t.restore()
    stock_call(t, site, original)
    code.extend(t.finish())

    # Slice window: SysV (image, rbp). Native stores a null view, as every guest cell is null.
    site, original = SLICE
    t = begin(site, original)
    t.emit("4889ee")
    t.image()
    t.call("slice")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.emit("31c0")
    t.resume()
    t.at("stock")
    t.restore()
    t.rel("488b35", _pe(SLICE_ROOT_CELL))
    t.emit("488b14c1" "4885f6")
    t.rel("0f84", _pe(SLICE_FAIL))
    t.emit("488b7e08" "488d75b4")
    stock_call(t, site + 28, original[56:])
    code.extend(t.finish())

    for site, original in RETIRE:
        t = begin(site, original)
        t.image()
        t.call("retire")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(3, 7)
        code.extend(t.finish())

    def cell_of(site, original, disp, end=None):
        raw = bytes.fromhex(original)
        return (site + (end or len(raw)) + struct.unpack_from("<i", raw, disp)[0]) & 0xFFFFFFFF

    def lower(t, site, cell):
        # SysV (image, site, cell) -> 0 stock, 1 native, else focused stop.
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.emit(b"\xba" + struct.pack("<I", cell))
        t.image()
        t.call("lower")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.rel("0f84", "native")
        t.restore()

    for site, original, tail, skip, cell in SKIP_READERS:
        check(site + len(bytes.fromhex(original)), tail)
        assert cell_of(site, original, 3) == cell
        t = begin(site, original)
        lower(t, site, cell)
        t.replay(3, 7)
        t.at("native")
        t.restore()
        t.resume(skip)
        code.extend(t.finish())

    site, original, tail, skip, cell = LUT_CONTEXT
    check(site + len(bytes.fromhex(original)), tail)
    assert cell_of(site, original, 3, 7) == cell
    t = begin(site, original)
    lower(t, site, cell)
    t.replay(3, 7)
    t.at("native")
    t.restore()
    t.emit("4c8bb0d8ffffff")  # the stock `mov r14,[rax-28h]` that follows the cell load
    t.resume(skip)
    code.extend(t.finish())

    site, original, cell = PRESENCE
    assert cell_of(site, original, 3) == cell  # rip-relative base is the end of the cmp (after imm8)
    t = begin(site, original)
    lower(t, site, cell)
    t.replay(3, 8)
    t.at("native")
    t.restore()
    t.emit("4885e4")  # test rsp,rsp: ZF clear, the stock compare of a present (non-null) cell
    t.resume()
    code.extend(t.finish())

    # The planner owns these guards when the C26 family is enabled together.
    from installers.sched.attach_ps5_row180_c26_planner import REPLACED_GUARDS
    from installers.sched.attach_ps5_row180_c26_readers3 import REPLACED_GUARDS as REPLACED_READERS3

    replaced = (REPLACED_GUARDS | REPLACED_READERS3 | COALESCED_GUARDS
                | {logical for logical, *_ in SCALARS} | {site for site, *_ in BINDS}
                | {site for site, *_ in PREPARE_CALLS})
    guards = {site: original for site, original, _ in GUARDS}

    def value_call(t, logical, op):
        t.emit(b"\xbe" + struct.pack("<I", logical))
        t.image()
        t.call(op)
        t.emit("4885c0")
        t.rel("0f84", "stock")
        t.emit("4883f801")
        t.rel("0f84", "reject")

    def save_result(t, offset):
        t.emit("4c8b9c2400020000" + "498943" + f"{offset:02x}")

    for logical, site, original, rejoin in SCALARS:
        if logical != site:
            check(logical, guards[logical])
        t = begin(site, original)
        value_call(t, logical, "scalar")
        # Save native output in a stock-dead register, or the stock result register.
        save_result(t, 0x40 if logical != sym("Row180C26GuardsAnchor33") else 0x18)
        t.restore()
        if logical == sym("Row180C26GuardsAnchor28"):
            t.emit("89c0")  # EAX=width, kz branch was false
        elif logical == sym("Row180C26GuardsAnchor33"):
            t.emit("c4c37920c003")  # vpinsrb xmm0,xmm0,r8d,3
        elif logical == sym("Row180C26GuardsAnchor47"):
            t.emit("89c0488b99d8ffffffb90600000031d2")
        elif logical == sym("Row180C26GuardsAnchor51"):
            t.emit("c5f96ec0")
        t.resume(rejoin)
        t.at("stock")
        t.restore()
        if logical == sym("Row180C26GuardsAnchor28"):
            t.emit("488b40084885c0")
            t.rel("0f84", _pe(sym("Row180C26BuildSite140")))
            t.emit("0fb74038")
        else:
            t.emit(original)
        t.resume()
        code.extend(t.finish())

    for site, rejoin, _ in BINDS:
        if site == sym("Row180C26BindsSite106"):
            t = begin(site, "488b40284189cc")
            t.emit("31d2")
            value_call(t, site, "binding")
            save_result(t, 0x40)
            t.restore()
            t.emit("4189cc")  # stock mov r12d,ecx
            t.resume(rejoin)
            t.at("stock")
            t.restore()
            t.replay()
            code.extend(t.finish())
            continue
        original = guards[site]
        if site == sym("Row180C26GuardsAnchor24"):
            tail = "4d85e4750b488b053f12aa0d4c8b6028"
        elif site == sym("Row180C26GuardsAnchor25"):
            tail = "4885f6750b488b0dd04f1c0d488b7128"
        elif site == sym("Row180C26GuardsAnchor34"):
            tail = "4189c541c1ed024c8ba1d8ffffff488b4a08488b4928"
        else:
            tail = "4401f1488b0cca"
        assert rejoin == site + len(bytes.fromhex(original + tail))
        t = begin(site, original + tail)
        t.emit("428d1431" if site == sym("Row180C26GuardsAnchor52") else "31d2")  # EDX = ECX + R14D for slice
        value_call(t, site, "binding")
        if site == sym("Row180C26GuardsAnchor24"):
            t.emit("4989c4")
        else:
            save_result(t, {sym("Row180C26GuardsAnchor25"): 0x28, sym("Row180C26GuardsAnchor34"): 0x30, sym("Row180C26GuardsAnchor52"): 0x38}[site])
        t.restore()
        if site == sym("Row180C26GuardsAnchor34"):
            t.emit("4189c541c1ed024c8ba1d8ffffff4889d1")
        t.resume()
        t.at("stock")
        t.restore()
        raw = bytes.fromhex(original)
        t.rel(raw[:3], _pe(cell_of(site, original, 3)))
        if site == sym("Row180C26GuardsAnchor24"):
            t.emit("4d85e4")
            t.rel("0f85", _pe(rejoin))
            t.rel("488b05", _pe(cell_of(site + 12, "488b053f12aa0d", 3)))
            t.emit("4c8b6028")
        elif site == sym("Row180C26GuardsAnchor25"):
            t.emit("4885f6")
            t.rel("0f85", _pe(rejoin))
            t.rel("488b0d", _pe(cell_of(site + 12, "488b0dd04f1c0d", 3)))
            t.emit("488b7128")
        else:
            t.emit(tail)
        t.resume()
        code.extend(t.finish())

    def guard_call(t, site, cell):
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.emit(b"\xba" + struct.pack("<I", cell))
        t.image()
        t.call("guard")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()

    for prefix_at, prefix, site, original, cell in PREPARE_CALLS:
        check(prefix_at, prefix)
        assert prefix_at + len(bytes.fromhex(prefix)) == site
        t = begin(site, original)
        # r28-u7: guard status 3 = the native bank generated the mip chain; skip the stock
        # `call 01987B40` (its rdi cell is null for a bank-owned image).
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.emit(b"\xba" + struct.pack("<I", cell))
        t.image()
        t.call("guard")
        t.emit("83f803")
        t.rel("0f84", "mipped")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        stock_call(t, site, original)
        t.at("mipped")
        t.restore()
        t.resume()
        code.extend(t.finish())
    for site, original, disp in GUARDS:
        if site in COALESCED_GUARDS:
            check(site, original)
        if site in replaced:
            continue
        t = begin(site, original)
        guard_call(t, site, cell_of(site, original, disp))
        t.replay(disp, len(bytes.fromhex(original)))
        code.extend(t.finish())
    return patch, code


def install_row180_c26(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes,
                       *, enable=True):
    """Append the checked thunks. Returns the number of patched windows (0 when disabled)."""
    if not enable:
        return 0
    patches, code = _build(scene_code_rva + len(scene_code), export_iat_rva, read_bytes)
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
