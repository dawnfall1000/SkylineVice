"""Checked fixed-state and CPU-warmup hooks for the deferred_tiled prefix."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "fixed": b"skylinevice_capture_deferred_tiled_fixed",
    "publish": b"skylinevice_publish_deferred_tiled_cpu",
    "recipes": b"skylinevice_prepare_deferred_tiled_recipes",
    "guard": b"skylinevice_guard_deferred_tiled_consumer",
    "retire": b"skylinevice_retire_deferred_tiled_cpu",
}
BASE_EXPORTS = tuple(_SYMBOLS.values())
_NEW_SYMBOLS = {
    "masks": b"skylinevice_dispatch_tiled_tile_masks",
    "portal": b"skylinevice_skip_tiled_portal_pso",
}
NEW_EXPORTS = tuple(_NEW_SYMBOLS.values())
_SYMBOLS.update(_NEW_SYMBOLS)
EXPORTS = BASE_EXPORTS + NEW_EXPORTS

_MASK_RANGE_SYMBOLS = {
    "mask_publication": b"skylinevice_publish_tiled_mask_aliases",
    "mask_range": b"skylinevice_tiled_mask_range",
}
MASK_RANGE_EXPORTS = tuple(_MASK_RANGE_SYMBOLS.values())
MASK_FENCE_SITE = sym("PrepareRetailDeferredTiledRuntimeAliases")

# Check the complete publication before the bounds installer replaces
# 062F89AD..89B7. In particular RAX is still AB00 at 062F89D4.
_MASK_PUBLICATION = (
    "488b0d8f216b05488d15b0236b05488b0579216b05488b358a216b054c8b25f3216b05"
    "48894b208b0db9246b05488983100100004889b3f8000000488b0cca488b1558216b05"
    "48899300010000488b15b2216b0548898b08010000488993f0000000"
)

# ELF cut, whole-instruction patch width, SysV ctx source, native rejoin,
# and checked stock window (including fallback branches and scalar reloads).
# 0x85 / mode 1: prefix and post-portal; 0x83 / mode 0: post-proxies.
_MASK_RANGES = (
    (sym("DeferredTiledCpuMaskRangesSite11"), 7, "r13", sym("DeferredTiledCpuMaskRangesSite12"),
     "488b50084885d274380fb74a12ffc9663b0d66324c0873290fb748168b70124c89ef"
     "41b88500000041c685242101000148c1e1204809f1be01000000e87b6ef4f9"),
    (sym("DeferredTiledCpuMaskRangesSite12"), 8, "r13", sym("DeferredTiledBoundsFirstRange"),
     "488b4320488b50084885d2743c0fb74212ffc8663b0521324c08732d488b4b204c89ef"
     "be0100000041b8850000008b41120fb7491641c685242101000148c1e1204809c1e8326ef4f9"),
    (sym("DeferredTiledBoundsFirstRangeRejoin"), 7, "r13", sym("DeferredTiledCpuMaskRangesSite16"),
     "488b8300010000488b50084885d274380fb74a12ffc9663b0d8d314c0873290fb748168b7012"
     "4c89ef41b88500000041c685242101000148c1e1204809f1be01000000e8a26df4f9"),
    (sym("DeferredTiledCpuLaserRangesSite35"), 7, "r15", sym("DeferredTiledCpuMaskRangesSite18"),
     "488b8310010000488b50084885d2743e0fb74212ffc8663b056d274c08732f48b9ffffffffffff0000"
     "4c89ffbe0100000041b88500000041c6872421010001e88663f4f9488b0b488dbb40320000"),
    (sym("DeferredTiledCpuMaskRangesSite19"), 8, "r15", sym("DeferredTiledCpuMaskRangesSite20"),
     "488b4320488b50084885d2743e0fb74212ffc8663b0522274c08732f48b9ffffffffffff0000"
     "4c89ffbe0100000041b88500000041c6872421010001e83b63f4f9488b0b488dbb40320000"),
    (sym("DeferredTiledCpuMaskRangesSite21"), 7, "r15", sym("DeferredTiledCpuMaskRangesSite22"),
     "488b8300010000488b50084885d2743e0fb74212ffc8663b05d4264c08732f48b9ffffffffffff0000"
     "4c89ffbe0100000041b88500000041c6872421010001e8ed62f4f9488b0b488dbb40320000"),
    (sym("DeferredTiledCpuMaskRangesSite23"), 7, "r13", sym("DeferredTiledCpuMaskRangesSite24"),
     "488b8b100100000fb7050d184c08488b51080fb77a100fb7721281e7801f0000ffce6681ff8009"
     "751f49befff00200700000006639c673488b41120fb7491648c1e1204809c1eb1949befff0020070000000"
     "6639c6732948b9ffffffffffff00004c89ef41b88300000031f641c6852421010001e8e253f4f90fb7059b174c08"),
    (sym("DeferredTiledCpuMaskRangesSite25"), 7, "r13", sym("DeferredTiledCpuMaskRangesSite26"),
     "488b8b00010000488b51080fb77a100fb7721281e7801f0000ffce6681ff800975156639c6733e"
     "8b41120fb7491648c1e1204809c1eb0f6639c6732948b9ffffffffffff00004c89ef41b88300000031f6"
     "41c6852421010001e87d53f4f90fb70536174c08"),
)


def install_tiled_mask_ranges(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_bytes, *, enable=False):
    if not enable:
        return
    for site, window in ((MASK_FENCE_SITE, _MASK_PUBLICATION), *(
            (site, window) for site, _, _, _, window in _MASK_RANGES)):
        expected = bytes.fromhex(window)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"deferred tiled mask range drift at ELF {site:#x}")
    iats = {key: export_iat_rva(name) for key, name in _MASK_RANGE_SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def begin(site, stock):
        base = scene_code_rva + len(scene_code) + len(fragment)
        patches.append((_pe(site), stock, base, b"\xe9"))
        return _Thunk(base, _pe(site), stock, iats)

    fence = begin(MASK_FENCE_SITE, _MASK_PUBLICATION[:14])
    fence.image()
    fence.call("mask_publication")
    fence.emit("83f801")
    fence.rel("0f87", "reject")
    fence.restore()
    fence.replay(3, 7)  # 0/1 both use the original guest cell loads and stores.
    fragment.extend(fence.finish())

    for site, width, ctx, rejoin, window in _MASK_RANGES:
        thunk = begin(site, window[:2 * width])
        thunk.emit("4889de" + {"r13": "4c89ea", "r15": "4c89fa"}[ctx])
        thunk.emit(b"\xb9" + struct.pack("<I", site))
        thunk.image()
        thunk.call("mask_range")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.rel("0f82", "stock")
        thunk.restore()
        if site == sym("DeferredTiledCpuMaskRangesSite23"):
            # Both stock type arms seed R14, live in the cluster pass.
            thunk.emit("49befff0020070000000")
        # Post-portal/late paths execute the original post-call scalar reloads.
        thunk.resume(rejoin)
        thunk.at("stock")
        thunk.restore()
        thunk.replay()
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)

# CS 5-282 laser fallback (non-RT, RT main scene 0BED1BF8 absent or empty)
# and the two whole-range accesses of its AB88 alias (R12 = job+10).
_LASER_SYMBOLS = {
    "laser": b"skylinevice_dispatch_tiled_laser_fallback",
    "laser_range": b"skylinevice_tiled_laser_alias_range",
}
LASER_EXPORTS = tuple(_LASER_SYMBOLS.values())
LASER_FALLBACK_SITE = sym("SelectRetailDeferredTiledLaserFallback")
# Site, stock instruction, native rejoin (after the shared suffix's dispatch
# and budget flush; the fallback tails zero R15 so sub_11F3D80 is skipped).
_LASER = (sym("SelectRetailDeferredTiledLaserFallback"), "488b05de410f05", sym("DeferredTiledCpuLaserAnchorsAnchor31"))
_LASER_ANCHORS = (
    # Both fallback tails: R13=[job+8], R12=[job+10], R15D=0.
    (sym("DeferredTiledCpuLaserAnchorsAnchor27"), "4c8b6b084c8b63104531ff49894d10e929d3ffff"),
    (sym("DeferredTiledCpuLaserAnchorsAnchor28"), "4c8b6b084c8b63104531ffe922d3ffff"),
    (sym("DeferredTiledCpuLaserAnchorsAnchor29"), "41c6852421010001"),  # ctx+12124 work mark
    (sym("DeferredTiledCpuLaserAnchorsAnchor30"), "e8967d62fa"),  # RecordScheduledItemComputeDispatch
    (sym("DeferredTiledCpuLaserAnchorsAnchor31"), "49befff00200700000004584ff740f"),  # rejoin, R15B gate
)
# Site, patch width, ctx register, native rejoin, checked stock window.
_LASER_RANGES = (
    (sym("DeferredTiledCpuLaserRangesSite32"), 5, "r13", sym("DeferredTiledCpuLaserRangesSite33"),
     "498b5424084885d2743c0fb74212ffc8663b0503314c08732d410fb74c2416418b442412"
     "4c89efbe0100000041b88500000041c685242101000148c1e1204809c1e8146df4f9"),
    (sym("DeferredTiledCpuLaserRangesSite34"), 5, "r15", sym("DeferredTiledCpuLaserRangesSite35"),
     "498b5424084c633594db3b080fb70df1274c080fb772100fb7421281e6801f0000ffc8"
     "6681fe8009751c6639c8488b0b7348410fb74c2416418b44241248c1e1204809c1eb12"
     "6639c8488b0b732c48b9ffffffffffff00004c89ff41b88300000031f641c6872421010001"
     "e8d463f4f9488b0b488dbb40320000"),
)
# 062F9451: movsxd r14, dword [0E6B6FEC], live after 062F94C6 (062F96B8).
_PORTAL_INDEX = sym("RetailRenderThreadBufferIndex")  # alias DeferredTiledCpuPortalIndex


def install_tiled_laser_fallback(scene_code, scene_code_rva, export_iat_rva,
                                 app_retarget, read_bytes, *, enable=False):
    """Must run before install_deferred_tiled_cpu, which then excludes
    LASER_FALLBACK_SITE from its consumer guards."""
    if not enable:
        return
    site, stock, _ = _LASER
    for elf, window in ((site, stock), *_LASER_ANCHORS, *(
            (elf, window) for elf, _, _, _, window in _LASER_RANGES)):
        expected = bytes.fromhex(window)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"deferred tiled laser fallback drift at ELF {elf:#x}")
    iats = {key: export_iat_rva(name) for key, name in _LASER_SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def begin(elf, original):
        base = scene_code_rva + len(scene_code) + len(fragment)
        patches.append((_pe(elf), original, base, b"\xe9"))
        return _Thunk(base, _pe(elf), original, iats)

    site, stock, rejoin = _LASER
    thunk = begin(site, stock)
    thunk.emit("4889de4c89ea")  # RSI=job RBX, RDX=ctx R13
    thunk.image()
    thunk.call("laser")
    thunk.emit("83f801")
    thunk.rel("0f87", "reject")
    thunk.rel("0f82", "stock")
    thunk.restore()
    # The state 062FB9F4/062FBA08 leave for the shared suffix.
    thunk.emit("4c8b6b084c8b63104531ff")
    thunk.resume(rejoin)
    thunk.at("stock")
    thunk.restore()
    thunk.replay(3, 7)
    fragment.extend(thunk.finish())

    for elf, width, ctx, rejoin, window in _LASER_RANGES:
        thunk = begin(elf, window[:2 * width])
        thunk.emit("4889de" + {"r13": "4c89ea", "r15": "4c89fa"}[ctx])
        thunk.emit(b"\xb9" + struct.pack("<I", elf))
        thunk.emit("4d89e0")  # R8 = alias R12
        thunk.image()
        thunk.call("laser_range")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.rel("0f82", "stock")
        thunk.restore()
        if elf == sym("DeferredTiledCpuLaserRangesSite34"):
            # Both stock arms reach 062F94C6 with RCX=[job] and R14 loaded.
            thunk.emit("488b0b")
            thunk.rel("4c6335", _pe(_PORTAL_INDEX))
        thunk.resume(rejoin)
        thunk.at("stock")
        thunk.restore()
        thunk.replay()
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)


_FIXED_CALLS = (
    (sym("DeferredTiledCpuFixedCallsAnchor36"), "e810825eff"),
    (sym("DeferredTiledCpuFixedCallsAnchor37"), "e8ba945eff"),
    (sym("DeferredTiledCpuFixedCallsAnchor38"), "e88a945eff"),
    (sym("DeferredTiledCpuFixedCallsAnchor39"), "e845815eff"),
    (sym("DeferredTiledCpuFixedCallsAnchor40"), "e8f5935eff"),
    (sym("DeferredTiledCpuFixedCallsAnchor41"), "e80211a1fd"),
)

# Direct shader table selections and PSO binds in the admitted render paths.
# 062FA06D only borrows the address of the original CPU field.
_BINDINGS = (
    (sym("DeferredTiledCpuBindingsAnchor42"), "4c8b0dcc525b08"),
    (sym("DeferredTiledCpuBindingsAnchor43"), "488b1de7142908"),
    (sym("DeferredTiledCpuBindingsAnchor44"), "488b1dca092908"),
    (sym("DeferredTiledCpuBindingsAnchor45"), "488b1da2092908"),
    (sym("DeferredTiledCpuBindingsAnchor46"), "488b0559fe2808"),
    (sym("DeferredTiledCpuBindingsAnchor47"), "488b0584fb2808"),
    (sym("DeferredTiledCpuBindingsAnchor48"), "488b053ce3d407"),
    (sym("SelectRetailDeferredTiledLaserRayPass"), "488b05ab6e0f05"),
    (sym("SelectRetailTiledResetShadowMaskScreenBounds"), "488b05fe5e0f05"),
    (sym("SelectRetailTiledDerivedLightClusters"), "488b0504540f05"),
    (sym("SelectRetailTiledShadowMaskVTableOffsets"), "488b05dd500f05"),
    (sym("SelectRetailDeferredTiledLaserFallback"), "488b05de410f05"),
    (sym("DeferredTiledCpuBindingsAnchor54"), "488d0de22c0f05"),
    (sym("DeferredTiledCpuBindingsAnchor55"), "4c8b15d7a40b05"),
)

# CS 5-277 tile mask reset: native owner, rejoin after the legacy dispatch
# and its budget flush (062F9083 call, 062F90A9/90CF flush branches).
_MASKS = (sym("SelectRetailTiledResetTilesMask"), "488b052c6c0f05", sym("DeferredTiledCpuAnchorsAnchor57"))
# Portal PSO select (062F91B4..91DD) before the engine's draw decision.
_PORTAL = (sym("SelectRetailDeferredTiledPortalPso"), "488b35a56a0f05", sym("DeferredTiledCpuAnchorsAnchor60"))
# Selected portal draw block: sole entry 062FAD51 (from 062F9324 only). The
# PE converter already routes that fs:[0] load through a TLS stub that
# jumps back to 062FAD5A, so cut at that instruction.
_PORTAL_DRAW = (sym("DeferredTiledCpuPortalDrawAnchor10"), "c46279181dbd109803")
_ANCHORS = (
    (sym("DeferredTiledCpuAnchorsAnchor56"), "e8f87a62fa"),  # tile mask dispatch
    (sym("DeferredTiledCpuAnchorsAnchor57"), "48833de30b0f0400"),  # rejoin: reloads R13/R12/R14/R15
    (sym("DeferredTiledCpuAnchorsAnchor58"), "e81958effa"),  # 011EE9E0 portal PSO bind
    (sym("DeferredTiledCpuAnchorsAnchor59"), "e8ae4eeefa"),  # 011DE090 technique variation 8
    (sym("DeferredTiledCpuAnchorsAnchor60"), "488b05672dc105"),  # rejoin: vertex declaration state
    (sym("DeferredTiledCpuAnchorsAnchor61"), "486305f9dc3b08488d0df9c3bd05803c080074"),  # portal flag
    (sym("DeferredTiledCpuAnchorsAnchor62"), "833b00"),  # light count
    (sym("DeferredTiledCpuAnchorsAnchor63"), "0f84271a0000"),  # -> 062FAD51 portal draw
    (sym("DeferredTiledCpuAnchorsAnchor64"), "e9e2ddffff"),  # portal block -> 062F932A

)


def install_deferred_tiled_cpu(scene_code, scene_code_rva, export_iat_rva, app_retarget, *, exclude=(),
                               read_bytes=None):
    """`exclude`: binding sites whose native owner replaces the consumer guard
    (attach_ps5_deferred_tiled_bounds.SITES owns 062F9B83)."""
    if read_bytes is not None:
        for site, hexbytes in _ANCHORS:
            expected = bytes.fromhex(hexbytes)
            if read_bytes(_pe(site), len(expected)) != expected:
                raise ValueError(f"deferred tiled anchor drift at ELF {site:#x}")
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(site, stock, symbol, arguments=b"", *, replay=(3, 7), rejoin=None):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), stock, iats)
        thunk.emit(arguments)
        thunk.image()
        thunk.call(symbol)
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        if rejoin is not None:
            thunk.rel("0f82", "stock")
            thunk.restore()
            thunk.resume(rejoin)
            thunk.at("stock")
        thunk.restore()
        thunk.replay(*replay)
        code = thunk.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    for index, (site, stock) in enumerate(_FIXED_CALLS):
        # RSI=descriptor number, RDX=the original RDI descriptor address.
        args = bytes.fromhex("4889fabe") + struct.pack("<I", index)
        install(site, stock, "fixed", args, replay=(1, 5))

    # Capture the stock results, then replay JBE with its original flags.
    # The array and graph reserve calls remain separate and unmodified.
    install(sym("DeferredTiledCpuDeferredTiledCpuAnchor65"), "0f86ca010000", "publish", replay=(2, 6))

    # Native mounted effect never publishes a fake stock pass table.
    # Keep the 0252A780 prologue, stack canary and teardown.
    install(sym("DeferredTiledCpuDeferredTiledCpuAnchor66"), "488b15d552ec08", "recipes", rejoin=sym("DeferredTiledCpuDeferredTiledCpuSite70"))

    for site, stock in _BINDINGS:
        if site in exclude:
            continue
        install(site, stock, "guard", b"\xbe" + struct.pack("<I", site))

    # SysV (image, job RBX, ctx R13): native dispatch or stock pass load.
    site, stock, rejoin = _MASKS
    install(site, stock, "masks", bytes.fromhex("4889de4c89ea"), rejoin=rejoin)
    # Mounted native effect: skip the unpublished stock PSO bind and leave the
    # draw decision to the engine; the selected draw is guarded below.
    site, stock, rejoin = _PORTAL
    install(site, stock, "portal", rejoin=rejoin)
    site, stock = _PORTAL_DRAW
    install(site, stock, "guard", b"\xbe" + struct.pack("<I", site), replay=(5, 9))

    # The original renderer shutdown precedes release of the older deferred
    # recipe owner and its resource tables.
    install(sym("DeferredTiledCpuDeferredTiledCpuAnchor67"), "488b3df1bf1005", "retire")
