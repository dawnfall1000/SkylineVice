"""Row 181 water publications, terrain_geometry lookup and terrain page bank; retail ELF VAs."""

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
from installers.prim.attach_ps5_txd_views import _SAVE

_SYMBOLS = {key: f"skylinevice_row181_rest_{key}".encode() for key in (
    "effect", "effect_state", "retire_effects", "upload", "water_retire", "grid", "grid_state",
    "terrain_lookup", "terrain_selectors", "terrain_warmup", "atlas", "atlas_retire",
    "terrain_object", "terrain_record",
)}
_SYMBOLS["scope"] = b"skylinevice_project_row180_named_scope"
# `scope` is already registered by ROW180_NAMED_SCOPES.
EXPORTS = tuple(value for key, value in _SYMBOLS.items() if key != "scope")

LOOKUPS = (
    (0x0650D516, "e8a5ba43fd", 0), (0x0650D60A, "e8b1b943fd", 1),
    (0x0650DD68, "e853b243fd", 2), (0x02996169, "e8522efb00", 3),
)
TERRAIN_LOOKUP = (0x0643D8CB, "e8f0b650fd")
TERRAIN_SCAN = (0x0643D8D7, "0fb788f80c0000")
TERRAIN_WARMUP = (0x0643DB84, "498b90680c0000")
# Package 05 completion. The atlas publishes after stock 08D4E480 returned
# (CPU backing + alias vector exist, no console memory); teardown retires the
# alias before the root. BC roots, paged image, page table and the five-way
# index group are qualified anchors only: texfamily/keyed/raw-view own their
# entries and this installer must not patch around them.
ATLAS_PUBLISH = (0x0643DCDB, "4883c420bf60000000")
ATLAS_RETIRE = (0x0643E7A3, "e8e8ff9002")
TERRAIN_BANK_ANCHORS = (
    (0x0643DCD6, "e8a5079102"), (0x0643DD8F, "e89c0b9102"),
    (0x0643E14D, "e87edb78fb"), (0x0643E152, "4883c410c5f9efc0"),
    (0x0643E184, "e847db78fb"), (0x0643E1BB, "e810db78fb"),
    (0x0643E1F6, "e845d49afd"), (0x0643E250, "e8bbd942fd"),
    (0x0643E284, "e8b7f8f1fa"), (0x0643E289, "488905d0d7f205"),
    (0x0643E2E2, "488b051fd7f205"), (0x0643E375, "c605fc11f30501"),
    (0x0643E782, "e8e9060000"), (0x0643EE70, "488b0579b03208"),
)
# Reads of the terrain effect cell 0C36C290, which the native owner leaves null
# (r27 t5): served with the native passtables object (+C60 zeroed compute shells,
# +C68 words, +C70 rows, +C78 typed pass handles). The mov below copies RAX into
# the register the original instruction loaded; RBX/R14 are callee-saved, so the
# _RESTORE sequence keeps them.
TERRAIN_OBJECT_READS = (
    (0x0354A58A, "488b1dff1ce208", "4889c3"), (0x0354A982, "488b1d0719e208", "4889c3"),
    (0x0354AC29, "488b1d6016e208", "4889c3"), (0x0354BCC8, "4c8b35c105e208", "4989c6"),
    (0x0354BD02, "4c8b358705e208", "4989c6"), (0x06445F7E, "4c8b350b63f205", "4989c6"),
)
# Reader of the recipe cell 0C36C2B0 (the stock publication at 0643DBBB stores the
# native record the warmup's 0252DC90 call interned): checked, then replayed.
TERRAIN_RECORD_READ = (0x0354BD12, "488b0d9705e208")
# Terrain compute dispatches / copy with no owner yet (r26-gates-s5 rows 0354AB6F,
# AE19, D139, DB7B, DE05, DFAD, E54F): a native terrain effect object must stop
# here by name rather than run the stock console recorder on native objects.
TERRAIN_UNLOWERED_CALLS = (
    (0x0354AB6F, "e80c603dfd"), (0x0354AE19, "e8625d3dfd"), (0x0354D139, "e8c2d7d1fc"),
    (0x0354DB7B, "e800303dfd"), (0x0354DE05, "e8762d3dfd"), (0x0354DFAD, "e8ce2b3dfd"),
    (0x0354E54F, "e82c263dfd"),
)
TERRAIN_ANCHORS = (
    (0x0643D8D0, "488905b9e9f205"),
    (0x0643D903, "88158fe9f205"),
    (0x0643D92E, "bfefc24cfc31f688155ee9f205"),
    (0x0643E092, "c605ffe1f205ffb2ffe98ef8ffff"),
    (0x0643DB36, "0fb705b3b832080fb70d7cdc37088a157cb63208"),
    (0x0643DB4A, "4c8b053fe7f205488d7da0be0f090000"),
    (0x0643DB7D, "0fb60d14e7f205"),
    (0x0643DB8B, "498b80780c0000c4e248f70c8a488b04c8"),
    (0x0643DBAA, "c6471611e8dd000ffcc5f81005b5ef6703488905eee6f205"),
)
# Water's TLS setup/refcounts and all original scalar stores remain stock.
# The renderer-owned shader pointer stays null; only the selector is supplied.
SCANS = (
    (0x0650D557, "0fb790f80c0000", 0, 0x0650D581, "89c1", None),
    (0x0650D644, "0fb790f80c0000", 1, 0x0650D66E, "89c1", None),
    (0x02996B42, "0fb78bf80c0000", 2, 0x02996B6C, "", 0x0650DE56),
    (0x02996177, "0fb790f80c0000", 3, 0x029961A1, "89c1", None),
)
EFFECT_READS = (
    (0x0647425B, "4c8b35d6f8f504", 0), (0x064742F1, "4c8b3d40f8f504", 0),
    (0x02AE3581, "4c8b3d105d4809", 1), (0x03162ADF, "488b0d2aaae008", 2),
    (0x0091F97F, "4c8b256ab04a0b", 3), (0x0091FD0F, "4c8b3ddaac4a0b", 3),
    (0x009201D0, "4c8b3d19a84a0b", 3),
)
SCOPE_CALLS = (
    (0x0650D3B0, "e80bbaa2fc"), (0x0650D3CB, "e8f0b9a2fc"),
    (0x0650D3E6, "e8d5b9a2fc"), (0x0650D401, "e8bab9a2fc"),
)
SCOPE_READS = (
    (0x01350927, "488b3d2a80c10a", 0x0BF68958),
    (0x0249A8FE, "488b3d4be0ac09", 0x0BF68950),
    (0x0249A91A, "4c8b252fe0ac09", 0x0BF68950),
    (0x0249AEB2, "4c8b3d9fdaac09", 0x0BF68958),
    (0x031620ED, "488b3d6c68e008", 0x0BF68960),
    (0x03162119, "4c8b3d4068e008", 0x0BF68960),
    (0x031636D6, "4c8b3d8b52e008", 0x0BF68968),
    (0x065125BA, "488b3da763a505", 0x0BF68968),
)
SCOPE_RETIRE = (
    # Already inside the non-null stock shell branch. Keep first arm's RBX/R14
    # setup; bypass only the inline stock freelist push, not the destructor.
    (0x06510022, "488b5750482b15d3eeea07", 0x06510058),
    (0x06510074, "488b5750482b1581eeea07", 0x065100AA),
    (0x065100C6, "488b5750482b152feeea07", 0x065100FC),
    (0x06510118, "488b5750482b15ddedea07", 0x0651014E),
)
GRID = (
    (0x025D33DE, "448963544181cd88000000", 0, 0x025D3490),
    (0x025D34E9, "c7435800000000", 1, 0x025D356B),
)
GRID_CELL = 0x0C36BA50
GRID_READS = (
    # The terrain compute owner handles the first feedback-setup read at A3C7.
    (0x0354A4B5, "4c8b059415e208"),
    (0x0354A7E8, "488b356112e208"), (0x0354AE80, "488b35c90be208"),
    (0x0354AEFB, "4c8b3d4e0be208"), (0x0354AFF0, "4c8b35590ae208"),
    (0x0354B049, "4c8b35000ae208"),
)
GRID_RETIRE = (0x0643E85F, "488b1dead1f205")
UPLOAD = (0x02C2098C, "e8dfe9ffff")
WATER_RETIRE = (0x06510484, "488d3df591a505")
WATER_RESET = (0x06489643, "c5fc11055500ae05")
EFFECT_RETIRE = (
    (0x065104E6, "48c7051fd0a50500000000", 0),
    (0x063E67C2, "4c893d27429e05", 1),
)


def imm32(value):
    return struct.pack("<I", value)


GRID_EXPORT = _SYMBOLS["grid"]


def emit_row181_grid_route(t, mode, rejoin):
    """The two stock windows belong to G2. On decline resume its dispatcher."""
    t.emit("4889de4889ea")  # RSI=RBX (shell), RDX=RBP.
    t.emit(b"\xb9" + imm32(mode))
    t.image()
    t.call("row181_grid")
    t.emit("85c0")
    t.rel("0f84", "row181_grid_other")
    if not mode:
        t.emit("83f803")
        t.rel("0f84", "row181_grid_other")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    if not mode:
        t.emit("44896354")  # original CPU flags store precedes rotation init.
    t.resume(rejoin)
    t.at("row181_grid_other")
    t.restore()
    t.emit(_SAVE)  # G2 sees the exact original registers, flags and stack.


def install_row181_rest(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, standalone_grid=False):
    """Use after the Row 180 named-scope installer; no second constructor hook."""
    fragment, pending = bytearray(), []
    base = scene_code_rva + len(scene_code)
    iats = {key: export_iat_rva(sym) for key, sym in _SYMBOLS.items()}
    iats["row181_grid"] = iats["grid"]

    def check(elf, raw):
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"unexpected row 181 rest bytes at ELF {elf:#010x}")

    def build(elf, raw, emit):
        check(elf, raw)
        addr = base + len(fragment)
        t = _Thunk(addr, _pe(elf), raw, iats)
        emit(t)
        fragment.extend(t.finish())
        pending.append((_pe(elf), raw, addr, b"\xe9"))

    def call_id(t, key, idx):
        t.emit(b"\xbe" + imm32(idx))
        t.image()
        t.call(key)

    def stock_call(t):
        t.at("stock")
        t.restore()
        s = _StockCall(t.base + len(t.code))
        s.stock_call(t.site - 0x10000, t.original)
        t.emit(s.code)

    def effect(t, idx, key="effect"):
        t.emit("4889fa89f1")  # RDX original literal; ECX original flags.
        call_id(t, key, idx)
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.emit("b800000000")  # RAX=null; let the original publication run.
        t.resume()
        stock_call(t)

    def scan(t, idx, resume, reg, caller):
        if caller is not None:
            t.rel("488d05", _pe(caller))
            t.emit("48394508")
            t.rel("0f85", "stock")
        # Do not replace a real effect, including on helper callers outside row 181.
        t.emit("4885db" if idx == 2 else "4885c0")
        t.rel("0f85", "stock")
        call_id(t, "effect_state", idx)
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("a900010000")
        t.rel("0f84", "reject")
        t.keep_result(low_byte=True)
        t.restore()
        t.emit(reg)
        t.resume(resume)
        t.at("stock")
        t.restore()
        t.replay()

    def terrain_scan(t):
        t.image()
        t.call("terrain_selectors")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("3d00000200")
        t.rel("0f84", "zero_techniques")
        t.emit("a900000100")
        t.rel("0f84", "reject")
        t.keep_result()
        t.restore()
        t.rel("8805", _pe(0x0C36C298))  # AL is the first selector, including 0xff.
        t.emit("88e2")  # DL=AH; the original second selector store runs at D935.
        t.resume(0x0643D92E)
        t.at("zero_techniques")
        t.restore()
        t.resume(0x0643E092)
        t.at("stock")
        t.restore()
        t.replay()

    def terrain_warmup(t):
        t.emit("4889fe")  # Original descriptor pointer.
        t.image()
        t.call("terrain_warmup")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
        # r27 t5: the stock continuation now runs. R8 (the effect cell value the
        # original loaded) becomes the native passtables object, so 0643DB84..DBAA
        # select the native +C78 pass handle and the original 0252DC90 call is
        # served by the shared interner owners with a native configuration record
        # that the original store at 0643DBBB publishes into 0C36C2B0.
        t.image()
        t.call("terrain_object")
        t.emit("4883f801")
        t.rel("0f86", "reject")  # 0/1: no object although the warmup was admitted
        t.emit("4c8b9c2400020000" "49894318")  # saved R8 = object
        t.restore()
        t.replay()  # original mov rdx,[r8+0C68]; resume at 0643DB8B
        t.at("stock")
        t.restore()
        t.replay()

    def terrain_object_read(t, move):
        t.image()
        t.call("terrain_object")
        t.emit("4883f801")
        t.rel("0f84", "reject")  # owner present, object unavailable
        t.rel("0f82", "stock")  # no native owner: stock load
        t.emit(move)
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        t.replay(3, len(t.original))

    def terrain_record_read(t):
        t.image()
        t.call("terrain_record")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, len(t.original))

    def terrain_unlowered_call(t):
        t.image()
        t.call("terrain_selectors")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(1, len(t.original))

    def no_native(t, key, idx=None, cell=None):
        if key == "terrain_selectors":
            t.image()
            t.call(key)
        elif idx is not None:
            call_id(t, key, idx)
        else:
            t.rel("488b35", _pe(cell))
            t.image()
            t.call(key)
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, len(t.original))

    def scope_retire(t, destructor):
        t.emit("4889fe")  # original RDI = stock CPU shell
        t.image()
        t.call("scope")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("a900010000")
        t.rel("0f84", "reject")
        t.restore()
        t.resume(destructor)
        t.at("stock")
        t.restore()
        t.replay(7, len(t.original))

    def upload(t):
        t.emit("4889ee488b942400020000")  # RSI=RBP, RDX=spill
        t.image()
        t.call("upload")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f803")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.emit("b801000000")
        t.resume()
        stock_call(t)

    def water_retire(t, disp):
        t.image()
        t.call("water_retire")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(disp, len(t.original))

    def grid_fixture(t, mode, rejoin):
        emit_row181_grid_route(t, mode, rejoin)
        t.restore()
        t.replay()

    def grid_state(t, retire):
        t.rel("488b35", _pe(GRID_CELL))
        t.emit(b"\xba" + imm32(retire))
        t.image()
        t.call("grid_state")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, len(t.original))

    def atlas_publish(t):
        t.image()
        t.call("atlas")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay()

    def atlas_retire(t):
        t.image()
        t.call("atlas_retire")
        t.emit("85c0")
        t.rel("0f85", "reject")
        stock_call(t)

    def effect_retire(t, kind):
        call_id(t, "retire_effects", kind)
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, len(t.original))

    for site, raw in SCOPE_CALLS:
        check(site, raw)  # Existing constructor's generic arm admits (1,2)/(2,1).
    for site, raw, idx in LOOKUPS:
        build(site, raw, lambda t, i=idx: effect(t, i))
    for site, raw in TERRAIN_ANCHORS:
        check(site, raw)
    build(*TERRAIN_LOOKUP, lambda t: effect(t, 0, "terrain_lookup"))
    build(*TERRAIN_SCAN, terrain_scan)
    build(*TERRAIN_WARMUP, terrain_warmup)
    for site, raw in TERRAIN_BANK_ANCHORS:
        check(site, raw)
    build(*ATLAS_PUBLISH, atlas_publish)
    build(*ATLAS_RETIRE, atlas_retire)
    for site, raw, move in TERRAIN_OBJECT_READS:
        build(site, raw, lambda t, m=move: terrain_object_read(t, m))
    build(*TERRAIN_RECORD_READ, terrain_record_read)
    for site, raw in TERRAIN_UNLOWERED_CALLS:
        build(site, raw, terrain_unlowered_call)
    for site, raw, idx, rejoin, reg, caller in SCANS:
        build(site, raw, lambda t, i=idx, r=rejoin, g=reg, c=caller: scan(t, i, r, g, c))
    for site, raw, idx in EFFECT_READS:
        build(site, raw, lambda t, i=idx: no_native(t, "effect_state", idx=i))
    for site, raw, cell in SCOPE_READS:
        build(site, raw, lambda t, c=cell: no_native(t, "scope", cell=c))
    for site, raw, destructor in SCOPE_RETIRE:
        check(destructor, "e8" + struct.pack("<i", 0x03E11690 - destructor - 5).hex())
        build(site, raw, lambda t, d=destructor: scope_retire(t, d))
    for site, raw, kind in EFFECT_RETIRE:
        build(site, raw, lambda t, k=kind: effect_retire(t, k))
    for site, raw in (
        (0x0643DAAC, "488d1db5dff205ba0008000031f64889dfe86e9db202"),
        (0x0643DAEC, "4889c7be02000000ba00020000b90400000041b8020000004d89f1"),
        (0x0643DB1E, "4889052bdff205415441546a2d6a02e82e5819fc"),
        (0x025D3490, "31c9488d7b408b4354a8080f94c1"),
        (0x025D34DF, "4883f8ff0f8482000000"),
        (0x025D356B, "488b05366ae107"),
    ):
        check(site, raw)
    for site, raw, mode, rejoin in GRID:
        if standalone_grid:
            build(site, raw, lambda t, m=mode, r=rejoin: grid_fixture(t, m, r))
        else:
            check(site, raw)  # G2 installs the shared dispatch after this installer.
    for site, raw in GRID_READS:
        build(site, raw, lambda t: grid_state(t, 0))
    build(*GRID_RETIRE, lambda t: grid_state(t, 1))
    check(0x0650D410, "e80b3571fc")
    check(0x02C20991, "488b03483b842400020000")
    build(*UPLOAD, upload)
    build(*WATER_RETIRE, lambda t: water_retire(t, 3))
    build(*WATER_RESET, lambda t: water_retire(t, 4))

    spans = sorted((site, site + len(bytes.fromhex(raw))) for site, raw, _, _ in pending)
    if any(end > following for (_, end), (following, _) in zip(spans, spans[1:])):
        raise ValueError("overlapping row 181 rest windows")
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(fragment)
