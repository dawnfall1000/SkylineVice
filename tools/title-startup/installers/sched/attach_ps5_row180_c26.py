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


import struct

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {op: f"skylinevice_row180_c26_{op}".encode() for op in ("plan", "slice", "retire", "guard", "lower", "scalar", "binding")}
EXPORTS = tuple(_SYMBOLS.values())

PLAN = (0x03864662, "e899010000")
CONSTRUCT_VIEW = 0x01BC9780
SLICE = (0x03864750, "488b35e9746908488b14c14885f60f848f000000488b7e08488d75b4e80f5036fe")
SLICE_ROOT_CELL = 0x0BEFBC40
SLICE_FAIL = 0x038647F3
RETIRE = ((0x06471FDD, "488b3d149ca805"), (0x06472258, "488b3d9999a805"))

# Check-only: the title's own failure/assert path, the 03868823 scene-flag read, the planner
# and its owner prologues, the callers whose return words the native owner admits.
ANCHORS = (
    (0x03868800, "4589c14989c84889d1"),
    (0x03864800, "554889e54157415641554154534883ec78"),
    (0x038645A0, "554889e54157415641554154534883ec"),
    (SLICE_FAIL, "cd41e96aff"),
    (0x03864771, "488b0dd0746908488b55a8"),
    (0x03864662 - 2, "89df"),
    (0x03863E9D, "e8fe060000"),
    (0x064D898D, "bf02000000"),
    (0x06472622, "488b1d0fb7af05"),
    (0x03864D31, "e81a590000"),  # 0386A650 keyed depth: reached only by stock replay now
    # RBP frame of 038645A0 read by the slice window (see FRAME): the prologue that fixes the
    # frame, the stores that fill the view request and index, and the loop tail that reloads them.
    (0x038645A0, "554889e54157415641554154534883ec48"),
    (0x03864704, "488b0d3d7569084489f8c745b000000000488955a08b75b048bf0000000000060000c745b40200000089c04889559848897dc8488945a88975c0448975b8c745bc01000000c745c406000000"),
    (0x03864778, "488b55a88345b00648ff4da0488904d18d4201488b55987588e9e3fe"),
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
    (0x00930A36, "4c8b251bb25c0b", 3),
    (0x0120CCA5, "488b35acefce0a", 3),
    (0x0164F7FB, "488b05f6fb0a0c", 3),
    (0x016534E6, "488b050bbf0a0c", 3),
    (0x01979187, "488b056a62d80b", 3),
    (0x02D7419D, "488b0554b2980a", 3),
    (0x02D74551, "488b15a0ae980a", 3),
    (0x02D745DB, "488b3d16ae980a", 3),
    (0x02D745F7, "488b05faad980a", 3),
    (0x03C574C2, "4c8b152f7faa09", 3),
    (0x062FE0A7, "488b154a134007", 3),
    (0x06427617, "488b05da7d2d07", 3),
    (0x06472E5D, "488b059c8da805", 3),
    (0x06472E64, "488b0dad8da805", 3),
    (0x06472E82, "488b057f8da805", 3),
    (0x06472E9C, "488b056d8da805", 3),
    (0x06472F77, "488b05f28ca805", 3),
    (0x06472F86, "488b1d238da805", 3),
    (0x06473E02, "488b0defb52807", 3),
    (0x06475E4B, "488b05c65da805", 3),
    (0x06476516, "488b052b57a805", 3),
    (0x06476589, "4c8b35e856a805", 3),
    (0x06476683, "488b3de655a805", 3),
    (0x064768B1, "488b058853a805", 3),
    (0x064768ED, "488b157c53a805", 3),
    (0x06476977, "488b05ca52a805", 3),
    (0x064769D5, "488b056c52a805", 3),
    (0x06476A41, "488b052852a805", 3),
    (0x06476B40, "488b150151a805", 3),
    (0x06476DC1, "488b05804ea805", 3),
    (0x06476E3F, "488b05024ea805", 3),
    (0x064778F8, "488b3d7143a805", 3),
    (0x064779A5, "488b055442a805", 3),
    (0x064779AC, "488b155542a805", 3),
    (0x064779B3, "488b355642a805", 3),
    (0x064779BA, "488b3d5742a805", 3),
    (0x06477C0E, "488d056b40a805", 3),
    (0x06477C15, "488b0d5440a805", 3),
    (0x06477CBB, "488b05563fa805", 3),
    (0x06477CDD, "488b0d14772807", 3),
    (0x06477D8D, "488b05dc3ea805", 3),
    (0x06477E0F, "488b05e2752807", 3),
    (0x06491FAC, "488b0545d42607", 3),
)

# Lowered readers (native-owned cell: take the stock "untracked resource" arm instead of the console
# bookkeeping). Each is `mov reg,[cell]` followed by `mov rdx,[rax+8]; test rdx,rdx; jz SKIP`, then
# the stock-only `RecordResourceAccessBookkeeping(ctx, 0|1, ..., 0x83|0x85)` call (0023F890, console
# cache/hazard tracking for ids below word 0E7BBC50). A null backing takes SKIP in the stock code, so
# native-owned images (no console object, tracked by the Vulkan owner) rejoin there. Window bytes, the
# checked tail and the SKIP rejoin (site, window, tail, skip, cell).
SKIP_READERS = (
    (0x02D744E9, "488b0508af980a", "488b50084885d27440", 0x02D74539, 0x0D6FF3F8),
    (0x02D770F2, "488b05474b1809", "488b50084885d27434", 0x02D77136, 0x0BEFBC40),
    (0x06475CD6, "488b05235fa805", "488b50084885d27440", 0x06475D26, 0x0BEFBC00),
    (0x06475D35, "488b05cc5ea805", "488b50084885d27440", 0x06475D85, 0x0BEFBC08),
    (0x06475D94, "488b05755ea805", "488b50084885d27440", 0x06475DE4, 0x0BEFBC10),
    (0x06475DF3, "488b051e5ea805", "488b50084885d27440", 0x06475E43, 0x0BEFBC18),
    (0x06477BB4, "488b055d40a805", "488b50084885d2743d", 0x06477C01, 0x0BEFBC18),
)
# 064763D9: `mov rcx,[LUT]` + `mov r14,[rax-28h]` (rax = TLS base, the renderer context), then the same
# `mov rdx,[rcx+8]; test rdx,rdx; jz SKIP` shape. Native replays the r14 load and rejoins at SKIP.
LUT_CONTEXT = (0x064763D9, "488b0d189028074c8bb0d8ffffff", "488b51084885d27431", 0x06476421, 0x0D6FF3F8)
# Presence test of the face depth array (06475CB9): `cmp qword [BEFBC18],0 ; jz 06475E43`.
# Native bank owns BEFBC18 -> ZF clear (it is present); no native owner -> stock compare.
PRESENCE = (0x06475CB9, "48833d575fa80500", 0x0BEFBC18)


# (logical reader VA, actual cut, full stock window, native rejoin). The format
# and dimension windows cut at the first dereference, after unrelated setup.
SCALARS = (
    (0x01979187, 0x01979196, "488b40084885c00f84f60900000fb74038", 0x019791A7),
    (0x03C574C2, 0x03C57501, "4d8b4208c4c37920403f03", 0x03C5750C),
    (0x064768B1, 0x064768C1, "488b700866b801008a563e80fa0374040fb7463c488b99d8ffffff31c980fa020f94c131d28d4c890166f7f1", 0x064768ED),
    (0x06476A41, 0x06476A56, "488b4008c5f96e4038", 0x06476A5F),
)

# Verified CPU cache paths. Native results are opaque identities, never a fake
# console record. The shared probe must resolve these before touching +0x18.
BINDS = (
    (0x00930A36, 0x00930A4D, "4c89e0"),
    (0x0120CCA5, 0x0120CCBC, "4889f0"),
    (0x062FE0A7, 0x062FE0C4, "4889c8"),
    (0x06476AAA, 0x06476AAE + 3, ""),  # descriptor lives past the packed dimensions read
    (0x06476B40, 0x06476B4E, "4889c8"),
)


# Stock preparation / clear selection. Only defer a guard to the actual CALL
# when the preceding cells are copied, not dereferenced. Preserve all stash
# stores and the original return word on stock dispatch.
PREPARE_CALLS = (
    (0x02D745DB, "488b3d16ae980a4c897c241848c780e0ffffff00000000", 0x02D745F2, "e84935c1fe", 0x0D6FF3F8),
    (0x06476683, "488b3de655a805", 0x0647668A, "e8b11451fb", 0x0BEFBC70),
    (0x064778F8, "488b3d7143a805", 0x064778FF, "e83c0251fb", 0x0BEFBC70),
)
# Inputs consumed by the first target/bind builder in each straight-line
# block. A bank allocates each group atomically; the first check dominates the
# other loads. Verify every excluded byte window rather than layering hooks.
COALESCED_GUARDS = frozenset((
    0x06472E64, 0x06472E82, 0x06472E9C,  # face MRT/depth setup past the branch at 06472E57
    0x06472F86,                          # cube/depth alternative
    0x064779AC, 0x064779B3, 0x064779BA,  # face binding, alternate arm jumps past this block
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
    head = read_bytes(_pe(0x03868823), 8)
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
        save_result(t, 0x40 if logical != 0x03C574C2 else 0x18)
        t.restore()
        if logical == 0x01979187:
            t.emit("89c0")  # EAX=width, kz branch was false
        elif logical == 0x03C574C2:
            t.emit("c4c37920c003")  # vpinsrb xmm0,xmm0,r8d,3
        elif logical == 0x064768B1:
            t.emit("89c0488b99d8ffffffb90600000031d2")
        elif logical == 0x06476A41:
            t.emit("c5f96ec0")
        t.resume(rejoin)
        t.at("stock")
        t.restore()
        if logical == 0x01979187:
            t.emit("488b40084885c0")
            t.rel("0f84", _pe(0x01979B99))
            t.emit("0fb74038")
        else:
            t.emit(original)
        t.resume()
        code.extend(t.finish())

    for site, rejoin, _ in BINDS:
        if site == 0x06476AAA:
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
        if site == 0x00930A36:
            tail = "4d85e4750b488b053f12aa0d4c8b6028"
        elif site == 0x0120CCA5:
            tail = "4885f6750b488b0dd04f1c0d488b7128"
        elif site == 0x062FE0A7:
            tail = "4189c541c1ed024c8ba1d8ffffff488b4a08488b4928"
        else:
            tail = "4401f1488b0cca"
        assert rejoin == site + len(bytes.fromhex(original + tail))
        t = begin(site, original + tail)
        t.emit("428d1431" if site == 0x06476B40 else "31d2")  # EDX = ECX + R14D for slice
        value_call(t, site, "binding")
        if site == 0x00930A36:
            t.emit("4989c4")
        else:
            save_result(t, {0x0120CCA5: 0x28, 0x062FE0A7: 0x30, 0x06476B40: 0x38}[site])
        t.restore()
        if site == 0x062FE0A7:
            t.emit("4189c541c1ed024c8ba1d8ffffff4889d1")
        t.resume()
        t.at("stock")
        t.restore()
        raw = bytes.fromhex(original)
        t.rel(raw[:3], _pe(cell_of(site, original, 3)))
        if site == 0x00930A36:
            t.emit("4d85e4")
            t.rel("0f85", _pe(rejoin))
            t.rel("488b05", _pe(cell_of(site + 12, "488b053f12aa0d", 3)))
            t.emit("4c8b6028")
        elif site == 0x0120CCA5:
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
