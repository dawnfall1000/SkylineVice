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

from installers.symbols import sym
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
    (sym("Row181RestLookupsAnchor12"), "e8a5ba43fd", 0), (sym("Row181RestLookupsAnchor13"), "e8b1b943fd", 1),
    (sym("Row181RestLookupsAnchor14"), "e853b243fd", 2), (sym("Row181RestLookupsAnchor15"), "e8522efb00", 3),
)
TERRAIN_LOOKUP = (sym("Row181RestTerrainLookupAnchor2"), "e8f0b650fd")
TERRAIN_SCAN = (sym("Row181RestTerrainScanAnchor3"), "0fb788f80c0000")
TERRAIN_WARMUP = (sym("Row181RestTerrainWarmupAnchor4"), "498b90680c0000")
# Package 05 completion. The atlas publishes after stock 08D4E480 returned
# (CPU backing + alias vector exist, no console memory); teardown retires the
# alias before the root. BC roots, paged image, page table and the five-way
# index group are qualified anchors only: texfamily/keyed/raw-view own their
# entries and this installer must not patch around them.
ATLAS_PUBLISH = (sym("Row181RestAtlasPublishAnchor5"), "4883c420bf60000000")
ATLAS_RETIRE = (sym("Row181RestAtlasRetireAnchor6"), "e8e8ff9002")
TERRAIN_BANK_ANCHORS = (
    (sym("Row181RestTerrainBankAnchorsAnchor16"), "e8a5079102"), (sym("Row181RestTerrainBankAnchorsAnchor17"), "e89c0b9102"),
    (sym("Row181RestTerrainBankAnchorsAnchor18"), "e87edb78fb"), (sym("Row181RestTerrainBankAnchorsAnchor19"), "4883c410c5f9efc0"),
    (sym("Row181RestTerrainBankAnchorsAnchor20"), "e847db78fb"), (sym("Row181RestTerrainBankAnchorsAnchor21"), "e810db78fb"),
    (sym("Row181RestTerrainBankAnchorsAnchor22"), "e845d49afd"), (sym("Row181RestTerrainBankAnchorsAnchor23"), "e8bbd942fd"),
    (sym("Row181RestTerrainBankAnchorsAnchor24"), "e8b7f8f1fa"), (sym("Row181RestTerrainBankAnchorsAnchor25"), "488905d0d7f205"),
    (sym("Row181TerrainConsumersFiveWay"), "488b051fd7f205"), (sym("Row181RestTerrainBankAnchorsAnchor27"), "c605fc11f30501"),
    (sym("Row181RestTerrainBankAnchorsAnchor28"), "e8e9060000"), (sym("Row181TerrainConsumersRestoreDefault"), "488b0579b03208"),
)
# Reads of the terrain effect cell 0C36C290, which the native owner leaves null
# (r27 t5): served with the native passtables object (+C60 zeroed compute shells,
# +C68 words, +C70 rows, +C78 typed pass handles). The mov below copies RAX into
# the register the original instruction loaded; RBX/R14 are callee-saved, so the
# _RESTORE sequence keeps them.
TERRAIN_OBJECT_READS = (
    (sym("Row181RestTerrainObjectReadsAnchor30"), "488b1dff1ce208", "4889c3"), (sym("Row181RestTerrainObjectReadsAnchor31"), "4c8b35c105e208", "4989c6"),
    (sym("ReadTerrainEffectCell_C36C290_ForBind"), "4c8b358705e208", "4989c6"), (sym("Row181RestTerrainObjectReadsAnchor33"), "4c8b350b63f205", "4989c6"),
)
# Reader of the recipe cell 0C36C2B0 (the stock publication at 0643DBBB stores the
# native record the warmup's 0252DC90 call interned): checked, then replayed.
TERRAIN_RECORD_READ = (sym("ReadTerrainRecipeConfigCell_0C36C2B0"), "488b0d9705e208")
# Per-frame compute and copy cuts live in the terrain_compute/terrain_copy installers.
TERRAIN_ANCHORS = (
    (sym("Row181RestTerrainAnchorsAnchor34"), "488905b9e9f205"),
    (sym("Row181RestTerrainAnchorsAnchor35"), "88158fe9f205"),
    (sym("Row181RestTerrainAnchorsAnchor36"), "bfefc24cfc31f688155ee9f205"),
    (sym("Row181RestTerrainAnchorsAnchor37"), "c605ffe1f205ffb2ffe98ef8ffff"),
    (sym("Row181RestTerrainAnchorsAnchor38"), "0fb705b3b832080fb70d7cdc37088a157cb63208"),
    (sym("Row181RestTerrainAnchorsAnchor39"), "4c8b053fe7f205488d7da0be0f090000"),
    (sym("Row181RestTerrainAnchorsAnchor40"), "0fb60d14e7f205"),
    (sym("Row181RestTerrainAnchorsAnchor41"), "498b80780c0000c4e248f70c8a488b04c8"),
    (sym("Row181RestTerrainAnchorsAnchor42"), "c6471611e8dd000ffcc5f81005b5ef6703488905eee6f205"),
)
# Water's TLS setup/refcounts and all original scalar stores remain stock.
# The renderer-owned shader pointer stays null; only the selector is supplied.
SCANS = (
    (sym("Row181RestScansAnchor43"), "0fb790f80c0000", 0, sym("Row181RestScansSite44"), "89c1", None),
    (sym("Row181RestScansAnchor45"), "0fb790f80c0000", 1, sym("Row181RestScansSite46"), "89c1", None),
    (sym("Row181RestScansAnchor47"), "0fb78bf80c0000", 2, sym("Row181RestScansSite48"), "", sym("Row181RestScansSite49")),
    (sym("Row181RestScansAnchor50"), "0fb790f80c0000", 3, sym("Row181RestScansSite51"), "89c1", None),
)
EFFECT_READS = (
    (sym("Row181RestEffectReadsAnchor52"), "4c8b35d6f8f504", 0), (sym("Row181RestEffectReadsAnchor53"), "4c8b3d40f8f504", 0),
    (sym("Row181RestEffectReadsAnchor54"), "4c8b3d105d4809", 1), (sym("Row181RestEffectReadsAnchor55"), "488b0d2aaae008", 2),
    (sym("Row181RestEffectReadsAnchor56"), "4c8b256ab04a0b", 3), (sym("Row181RestEffectReadsAnchor57"), "4c8b3ddaac4a0b", 3),
    (sym("Row181RestEffectReadsAnchor58"), "4c8b3d19a84a0b", 3),
)
SCOPE_CALLS = (
    (sym("Row181RestScopeCallsAnchor59"), "e80bbaa2fc"), (sym("Row181RestScopeCallsAnchor60"), "e8f0b9a2fc"),
    (sym("Row181RestScopeCallsAnchor61"), "e8d5b9a2fc"), (sym("Row181RestScopeCallsAnchor62"), "e8bab9a2fc"),
)
SCOPE_READS = (
    (sym("Row181RestScopeReadsAnchor63"), "488b3d2a80c10a", sym("Row181RestScopeReadsGlobal64")),
    (sym("Row181RestScopeReadsAnchor65"), "488b3d4be0ac09", sym("Row181RestScopeReadsGlobal66")),
    (sym("Row181RestScopeReadsAnchor67"), "4c8b252fe0ac09", sym("Row181RestScopeReadsGlobal66")),
    (sym("Row181RestScopeReadsAnchor69"), "4c8b3d9fdaac09", sym("Row181RestScopeReadsGlobal64")),
    (sym("Row181RestScopeReadsAnchor71"), "488b3d6c68e008", sym("Row181RestScopeReadsGlobal72")),
    (sym("Row181RestScopeReadsAnchor73"), "4c8b3d4068e008", sym("Row181RestScopeReadsGlobal72")),
    (sym("Row181RestScopeReadsAnchor75"), "4c8b3d8b52e008", sym("Row181RestScopeReadsGlobal76")),
    (sym("Row181RestScopeReadsAnchor77"), "488b3da763a505", sym("Row181RestScopeReadsGlobal76")),
)
SCOPE_RETIRE = (
    # Already inside the non-null stock shell branch. Keep first arm's RBX/R14
    # setup; bypass only the inline stock freelist push, not the destructor.
    (sym("Row181RestScopeRetireAnchor79"), "488b5750482b15d3eeea07", sym("Row181RestScopeRetireSite80")),
    (sym("Row181RestScopeRetireAnchor81"), "488b5750482b1581eeea07", sym("Row181RestScopeRetireSite82")),
    (sym("Row181RestScopeRetireAnchor83"), "488b5750482b152feeea07", sym("Row181RestScopeRetireSite84")),
    (sym("Row181RestScopeRetireAnchor85"), "488b5750482b15ddedea07", sym("Row181RestScopeRetireSite86")),
)
GRID = (
    (sym("Row180PhG2InlineAnchor103"), "448963544181cd88000000", 0, sym("Row181RestRow181RestAnchor106")),
    (sym("Row180PhG2InlineAnchor105"), "c7435800000000", 1, sym("Row181RestRow181RestAnchor108")),
)
GRID_CELL = sym("Row181RestGridCell")
GRID_READS = (
    # The terrain compute owner handles the first feedback-setup read at A3C7.
    (sym("Row181RestGridReadsAnchor91"), "4c8b059415e208"),
    (sym("Row181RestGridReadsAnchor92"), "488b356112e208"), (sym("Row181RestGridReadsAnchor93"), "488b35c90be208"),
    (sym("Row181RestGridReadsAnchor94"), "4c8b3d4e0be208"), (sym("Row181RestGridReadsAnchor95"), "4c8b35590ae208"),
    (sym("Row181RestGridReadsAnchor96"), "4c8b35000ae208"),
)
GRID_RETIRE = (sym("Row181RestGridRetireAnchor8"), "488b1dead1f205")
UPLOAD = (sym("Row181RestUploadAnchor9"), "e8dfe9ffff")
WATER_RETIRE = (sym("Row181RestWaterRetireAnchor10"), "488d3df591a505")
WATER_RESET = (sym("Row181RestWaterResetAnchor11"), "c5fc11055500ae05")
EFFECT_RETIRE = (
    (sym("Row181RestEffectRetireAnchor97"), "48c7051fd0a50500000000", 0),
    (sym("Row181RestEffectRetireAnchor98"), "4c893d27429e05", 1),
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
        t.rel("8805", _pe(sym("Row181RestTerrainScanGlobal109")))  # AL is the first selector, including 0xff.
        t.emit("88e2")  # DL=AH; the original second selector store runs at D935.
        t.resume(sym("Row181RestTerrainAnchorsAnchor36"))
        t.at("zero_techniques")
        t.restore()
        t.resume(sym("Row181RestTerrainAnchorsAnchor37"))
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
    for site, raw, idx, rejoin, reg, caller in SCANS:
        build(site, raw, lambda t, i=idx, r=rejoin, g=reg, c=caller: scan(t, i, r, g, c))
    for site, raw, idx in EFFECT_READS:
        build(site, raw, lambda t, i=idx: no_native(t, "effect_state", idx=i))
    for site, raw, cell in SCOPE_READS:
        build(site, raw, lambda t, c=cell: no_native(t, "scope", cell=c))
    for site, raw, destructor in SCOPE_RETIRE:
        check(destructor, "e8" + struct.pack("<i", sym("Row180NamedScopesShellDtorAnchor6") - destructor - 5).hex())
        build(site, raw, lambda t, d=destructor: scope_retire(t, d))
    for site, raw, kind in EFFECT_RETIRE:
        build(site, raw, lambda t, k=kind: effect_retire(t, k))
    for site, raw in (
        (sym("Row181RestRow181RestAnchor103"), "488d1db5dff205ba0008000031f64889dfe86e9db202"),
        (sym("Row181RestRow181RestAnchor104"), "4889c7be02000000ba00020000b90400000041b8020000004d89f1"),
        (sym("Row181RestRow181RestAnchor105"), "4889052bdff205415441546a2d6a02e82e5819fc"),
        (sym("Row181RestRow181RestAnchor106"), "31c9488d7b408b4354a8080f94c1"),
        (sym("Row181RestRow181RestAnchor107"), "4883f8ff0f8482000000"),
        (sym("Row181RestRow181RestAnchor108"), "488b05366ae107"),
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
    check(sym("Row181RestRow181RestAnchor99"), "e80b3571fc")
    check(sym("Row181RestRow181RestAnchor100"), "488b03483b842400020000")
    build(*UPLOAD, upload)
    build(*WATER_RETIRE, lambda t: water_retire(t, 3))
    build(*WATER_RESET, lambda t: water_retire(t, 4))

    spans = sorted((site, site + len(bytes.fromhex(raw))) for site, raw, _, _ in pending)
    if any(end > following for (_, end), (following, _) in zip(spans, spans[1:])):
        raise ValueError("overlapping row 181 rest windows")
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(fragment)
