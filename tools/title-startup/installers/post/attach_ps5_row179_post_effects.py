"""Stock-byte-checked native row-179 post-effect boundaries."""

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
from types import SimpleNamespace

from installers.symbols import sym
from installers.ui.attach_ps5_ui_composite import CTX_SLOT, _tls_context

from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PE_OFFSET = 0x10000
_FREEZE = b"skylinevice_prepare_startup_freeze_frame"
_FREEZE_DECLARATIONS = b"skylinevice_publish_freeze_frame_declarations"
_FREEZE_ATTACHMENT = b"skylinevice_allocate_freeze_frame"
_FREEZE_RECIPES = b"skylinevice_prepare_freeze_frame_recipes"
_FREEZE_RELEASE = b"skylinevice_release_freeze_frame"
_FREEZE_RETIRE = b"skylinevice_retire_freeze_frame_owner"
_FREEZE_ACTIVE = b"skylinevice_startup_freeze_frame_native"
_TELESCOPIC = b"skylinevice_prepare_startup_telescopic_sight"
_TELESCOPIC_RECIPES = b"skylinevice_prepare_startup_telescopic_recipes"
_TELESCOPIC_RETIRE = b"skylinevice_retire_startup_telescopic_sight"
_TELESCOPIC_ACTIVE = b"skylinevice_startup_telescopic_sight_native"
_TELESCOPIC_RECIPES_ACTIVE = b"skylinevice_startup_telescopic_recipes_native"
_SPLINES = b"skylinevice_prepare_startup_postfx_splines"
_SPLINE_LUT = b"skylinevice_create_startup_spline_lut"
_SPLINE_BAKE = b"skylinevice_startup_spline_requires_native_bake"
_SPLINE_RECORD = b"skylinevice_record_startup_spline_bake"
_SPLINE_RETIRE = b"skylinevice_retire_startup_postfx_splines"
_BLOOM = b"skylinevice_prepare_startup_bloom"
_BLOOM_ACTIVE = b"skylinevice_startup_bloom_native"
_AUTOFOCUS = b"skylinevice_prepare_startup_autofocus"
_AUTOFOCUS_ACTIVE = b"skylinevice_startup_autofocus_native"
_AUTOFOCUS_RETIRE = b"skylinevice_retire_startup_autofocus"
_POSTFX = b"skylinevice_prepare_startup_main_postfx"
_POSTFX_ACTIVE = b"skylinevice_startup_main_postfx_native"
_POSTFX_RETIRE = b"skylinevice_retire_startup_main_postfx"
_MOSAIC = b"skylinevice_prepare_startup_mosaic"
_MOSAIC_RECIPES = b"skylinevice_publish_startup_mosaic"
_MOSAIC_ACTIVE = b"skylinevice_startup_mosaic_native"
_MOSAIC_RETIRE = b"skylinevice_retire_startup_mosaic"
_SCREEN_TRAIL = b"skylinevice_prepare_startup_screen_trail"
_SCREEN_TRAIL_RECIPES = b"skylinevice_prepare_startup_screen_trail_recipe"
_SCREEN_TRAIL_RETIRE = b"skylinevice_retire_startup_screen_trail"
_SCREEN_TRAIL_ACTIVE = b"skylinevice_startup_screen_trail_native"
_ACES = b"skylinevice_create_startup_aces_volume"
_ACES_RETIRE = b"skylinevice_retire_startup_aces_volume"
_ACES_STATUS = b"skylinevice_startup_aces_volume_status"
_TRAIL = b"skylinevice_prepare_startup_trail_intersect"
_TRAIL_STATES = b"skylinevice_prepare_row179_trail_states"
_TRAIL_ACTIVE = b"skylinevice_startup_trail_intersect_native"
_MASK = b"skylinevice_prepare_startup_entity_mask"
_MASK_ACTIVE = b"skylinevice_startup_entity_mask_native"
_MASK_RETIRE = b"skylinevice_retire_startup_entity_mask"
_MOTION_BLUR = b"skylinevice_prepare_startup_motion_blur"
_MOTION_BLUR_RECIPES = b"skylinevice_prepare_startup_motion_blur_recipes"
_MOTION_BLUR_ACTIVE = b"skylinevice_startup_motion_blur_native"
_MOTION_BLUR_RETIRE = b"skylinevice_retire_startup_motion_blur"
_VERTEX = b"skylinevice_prepare_row179_vertex_layout"
_RECIPES_RETIRE = b"skylinevice_retire_row179_recipe_states"
EXPORTS = (
    _FREEZE, _FREEZE_DECLARATIONS, _FREEZE_ATTACHMENT, _FREEZE_RECIPES,
    _FREEZE_RELEASE, _FREEZE_RETIRE, _FREEZE_ACTIVE,
    _TELESCOPIC, _TELESCOPIC_RECIPES, _TELESCOPIC_RETIRE,
    _TELESCOPIC_ACTIVE, _TELESCOPIC_RECIPES_ACTIVE,
    _SPLINES, _SPLINE_LUT, _SPLINE_BAKE, _SPLINE_RECORD, _SPLINE_RETIRE,
    _BLOOM, _BLOOM_ACTIVE, _TRAIL, _TRAIL_STATES, _TRAIL_ACTIVE,
    _AUTOFOCUS, _AUTOFOCUS_ACTIVE, _AUTOFOCUS_RETIRE,
    _POSTFX, _POSTFX_ACTIVE, _POSTFX_RETIRE,
    _MOSAIC, _MOSAIC_RECIPES, _MOSAIC_ACTIVE, _MOSAIC_RETIRE,
    _SCREEN_TRAIL, _SCREEN_TRAIL_RECIPES, _SCREEN_TRAIL_RETIRE, _SCREEN_TRAIL_ACTIVE,
    _ACES, _ACES_RETIRE, _ACES_STATUS,
    _MASK, _MASK_ACTIVE, _MASK_RETIRE,
    _MOTION_BLUR, _MOTION_BLUR_RECIPES, _MOTION_BLUR_ACTIVE, _MOTION_BLUR_RETIRE,
    _VERTEX, _RECIPES_RETIRE,
)


def install_row179_post_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Append SysV bridge thunks using the attacher's RVA and byte checks."""
    iat = {name: export_iat_rva(name) for name in EXPORTS}

    def install(elf, stock, build):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        build(thunk, bytes.fromhex(stock))
        app_retarget(elf + _PE_OFFSET, stock, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def pop_effect_scope(thunk):
        # Called at the same stack depth as the original lookup and TLS pop.
        thunk.rel("e8", sym("ArenaAttachSite1238") + _PE_OFFSET)
        thunk.raw("ff88000c0000")  # dec dword [rax+0xc00]

    def replay(elf, thunk, before, *, rip_offset=None):
        if before[0] == 0xE8:
            thunk.stock_call(elf, before)
            return
        end = elf + _PE_OFFSET + len(before)
        if before[0] == 0xE9:
            thunk.rel("e9", end + struct.unpack("<i", before[1:])[0])
            return
        elif rip_offset is None:
            thunk.code.extend(before)
        else:
            target = end + struct.unpack("<i", before[-4:])[0]
            thunk.code.extend(before[:rip_offset])
            thunk.rel(before[rip_offset:-4].hex(), target)
        thunk.rel("e9", end)

    def status_cut(elf, stock, symbol, rejoin, *, arguments="", scoped=False,
                   rip_offset=None, live_out=None, callers=(), required=False,
                   autofocus=False):
        def build(thunk, before):
            thunk.code.extend(_SAVE)
            fallback = []
            if callers:
                matched = []
                for address in callers:
                    thunk.rel("488d05", address + _PE_OFFSET)
                    thunk.raw("48394508")  # cmp [rbp+8],rax
                    matched.append(thunk.branch("0f84"))
                fallback.append(thunk.branch("e9"))
                thunk.bind(matched)
            thunk.raw(arguments)
            thunk.rel("488d3d", 0)  # Actual relocated PE image base.
            thunk.rel("ff15", iat[symbol])
            thunk.raw("83f801")
            native = thunk.branch("0f84")
            if required:
                thunk.raw("0f0b")
            else:
                if autofocus:
                    thunk.raw("83f803")
                    rejected = thunk.branch("0f84")
                    thunk.raw("83f8047504cd410f0b")  # Stock null-view diagnostic.
                thunk.raw("85c074020f0b")
                thunk.bind(fallback)
                thunk.code.extend(_RESTORE)
                replay(elf, thunk, before, rip_offset=rip_offset)
                if autofocus:
                    thunk.bind([rejected])
                    thunk.code.extend(_RESTORE)
                    thunk.raw("b000")
                    thunk.rel("e9", rejoin + _PE_OFFSET)
            thunk.bind([native])
            thunk.code.extend(_RESTORE)
            if scoped:
                pop_effect_scope(thunk)
            if live_out is not None:
                live_out(thunk)
            if rejoin is None:
                thunk.raw("c3")
            else:
                thunk.rel("e9", rejoin + _PE_OFFSET)

        install(elf, stock, build)

    def attachment_cut(elf, stock, symbol, rejoin, arguments, publish):
        def build(thunk, before):
            thunk.code.extend(_SAVE)
            thunk.raw(arguments)
            thunk.rel("488d3d", 0)
            thunk.rel("ff15", iat[symbol])
            thunk.raw("4883f8ff")
            stock_branch = thunk.branch("0f84")
            thunk.raw("4883f8fe75020f0b")
            # Replace saved RAX, then run the native route with the restored
            # guest stack and registers. Null remains a real creation result.
            thunk.raw("4c8b9c240002000049894340")
            thunk.code.extend(_RESTORE)
            thunk.raw(publish)
            thunk.rel("e9", rejoin + _PE_OFFSET)
            thunk.bind([stock_branch])
            thunk.code.extend(_RESTORE)
            replay(elf, thunk, before)

        install(elf, stock, build)

    def checked_replay(elf, stock, symbol, accept, *, arguments="",
                       rip_offset=None, prepare=None):
        def build(thunk, before):
            thunk.code.extend(_SAVE)
            thunk.raw(arguments)
            if prepare is not None:
                prepare(thunk)
            thunk.rel("488d3d", 0)
            thunk.rel("ff15", iat[symbol])
            thunk.raw(accept)
            thunk.code.extend(_RESTORE)
            replay(elf, thunk, before, rip_offset=rip_offset)

        install(elf, stock, build)

    def guard(elf, stock, flag, *, rip_offset=None, native=None):
        def build(thunk, before):
            thunk.raw("488d6424809c50")  # Preserve red zone, flags and RAX.
            thunk.rel("488b05", iat[flag])
            thunk.raw("803800")
            stock_branch = thunk.branch("0f84")
            if native is None:
                thunk.raw("0f0b")
            else:
                native(thunk)
            thunk.bind([stock_branch])
            thunk.raw("589d488da42480000000")
            replay(elf, thunk, before, rip_offset=rip_offset)

        install(elf, stock, build)

    status_cut(sym("RequireRetailFreezeFrameEffect"), "e8d1624201", _FREEZE, sym("Row179PostEffectsRow179PostEffectsSite2"),
               arguments="4889de")
    status_cut(sym("Row179PostEffectsRow179PostEffectsAnchor3"), "488b8b18010000", _FREEZE_DECLARATIONS, sym("Row179PostEffectsRow179PostEffectsSite4"),
               arguments="4889de", live_out=lambda thunk: thunk.raw("4531e4"))
    attachment_cut(sym("Row179PostEffectsRow179PostEffectsAnchor5"), "e827010000", _FREEZE_ATTACHMENT, sym("WarmRetailFreezeFrameCaptureOverlayRecipes"),
                   "89d189f24889de", "48898328010000")
    status_cut(sym("WarmRetailFreezeFrameCaptureOverlayRecipes"), "440fb73d0f8a290c", _FREEZE_RECIPES, sym("Row179PostEffectsRow179PostEffectsSite8"),
               arguments="4889de", rip_offset=0,
               live_out=lambda thunk: thunk.rel("488b0d", sym("PrimTextureviewGuardSlot") + _PE_OFFSET))
    for site, stock, receiver in (
        (sym("Row179PostEffectsRow179PostEffectsAnchor75"), "e853e051fd", "4c89fe"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor76"), "e8efbb51fd", "4889de"),
    ):
        status_cut(site, stock, _FREEZE_RELEASE, site + 5,
                   arguments="4889fa" + receiver)
    attachment_cut(sym("Row179PostEffectsRow179PostEffectsAnchor9"), "e807993bfd", _FREEZE_ATTACHMENT, sym("Row179PostEffectsRow179PostEffectsSite10"),
                   "0fb74a020fb7124c89fe", "")
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor11"), "be40010000", _FREEZE_RETIRE, "83f80176020f0b",
                   arguments="4889de")
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor12"), "488b8328010000", _FREEZE_ACTIVE)
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor13"), "e82cddc502", _FREEZE_ACTIVE)
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor14"), "4883bf1801000000", _FREEZE_ACTIVE)

    def freeze_overlay(thunk):
        thunk.raw("4885f6")  # The stock inactive return still applies.
        inactive = [thunk.branch("0f84")]
        thunk.raw("807f0400")
        inactive.append(thunk.branch("0f84"))
        thunk.raw("803a01")
        inactive.append(thunk.branch("0f85"))
        thunk.raw("0f0b")
        thunk.bind(inactive)
        thunk.raw("589d488da42480000000")
        thunk.rel("e9", sym("Row179PostEffectsFreezeOverlaySite105") + _PE_OFFSET)

    guard(sym("Row179PostEffectsRow179PostEffectsAnchor15"), "4883bf1801000000", _FREEZE_ACTIVE, native=freeze_overlay)

    status_cut(sym("Row179PostEffectsRow179PostEffectsAnchor16"), "e89a174201", _TELESCOPIC, sym("Row179PostEffectsRow179PostEffectsSite17"), scoped=True)
    status_cut(sym("Row179PostEffectsRow179PostEffectsAnchor18"), "e807050000", _TELESCOPIC_RECIPES, sym("Row179PostEffectsRow179PostEffectsSite19"),
               arguments="4889fe")
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor20"), "0fb73d475f2907", _TELESCOPIC_RETIRE,
                   "83f80174020f0b", rip_offset=0)
    for site, stock in (
        (sym("Row179PostEffectsRow179PostEffectsAnchor77"), "488b1d148cef09"), (sym("Row179PostEffectsRow179PostEffectsAnchor78"), "488b1d3482ef09"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor79"), "488b1d2f7aef09"), (sym("Row179PostEffectsRow179PostEffectsAnchor80"), "488b1d666fef09"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor81"), "488b1d53344907"), (sym("Row179PostEffectsRow179PostEffectsAnchor82"), "488b1ded2a4907"),
    ):
        guard(site, stock, _TELESCOPIC_ACTIVE, rip_offset=0)
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor21"), "e8d1eba402", _TELESCOPIC_RECIPES_ACTIVE)

    status_cut(sym("Row179PostEffectsRow179PostEffectsAnchor22"), "e863356500", _SPLINES, sym("Row179PostEffectsRow179PostEffectsSite23"),
               arguments="4889de")
    status_cut(sym("Row179PostEffectsRow179PostEffectsAnchor24"), "e865000000", _SPLINE_LUT, sym("Row179PostEffectsRow179PostEffectsSite25"),
               arguments="4889fa4c89f64c89c14d89c8",
               callers=(sym("Row179PostEffectsRow179PostEffectsSite106"), sym("Row179PostEffectsRow179PostEffectsSite107")))
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor26"), "e8c9b790fc", _SPLINE_RETIRE, "84c075020f0b",
                   prepare=lambda thunk: thunk.rel("488b35", sym("Row179PostEffectsRow179PostEffectsGlobal111")))

    def spline_bake(thunk, before):
        thunk.code.extend(_SAVE)
        thunk.raw("4889de4c89e2")
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[_SPLINE_BAKE])
        thunk.raw("85c0")
        stock = thunk.branch("0f84")
        thunk.raw("83f80174020f0b")  # Selector errors already logged synchronously.
        # Same translated TLS idiom as the UI owner: GS:[58] → TLS[index], with
        # fs:0 at block+0x1340. The plan exporter lowers this trio for Kyty.
        _tls_context(SimpleNamespace(emit=thunk.raw, rel=thunk.rel), require_absent=False)
        # SysV arg 7 is [rsp] at the call; maintain alignment. r8d=N, r9=copy.
        thunk.raw("4883ec10488b80" + struct.pack("<I", CTX_SLOT).hex() + "48890424")
        thunk.raw("4889de4c89e24c89f94589e84c8d8d38ffffff")
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[_SPLINE_RECORD])
        thunk.raw("4883c41083f80174020f0b")  # Recorder errors already logged.
        thunk.code.extend(_RESTORE)
        # Null legacy context only: 02871766..028717F6 reads console ring
        # pressure (rollover 011F7180) and calls 01202760 for legacy dirty flags.
        # No console ring or legacy bind state exists on the native arm.
        thunk.rel("e9", sym("Row179PostEffectsSplineBakeSite108") + _PE_OFFSET)
        thunk.bind([stock])
        thunk.code.extend(_RESTORE)
        thunk.code.extend(before[:-2])
        thunk.rel("0f84", sym("Row179PostEffectsSplineBakeSite108") + _PE_OFFSET)
        thunk.rel("e9", sym("Row179PostEffectsSplineBakeSite109") + _PE_OFFSET)

    install(sym("Row179PostEffectsRow179PostEffectsAnchor27"), "49837c2408007417", spline_bake)

    status_cut(sym("RequireRetailBloomEffect"), "e8c65dfa00", _BLOOM, sym("Row179PostEffectsRow179PostEffectsSite29"), scoped=True)
    for site, stock in (
        (sym("Row179PostEffectsRow179PostEffectsAnchor83"), "488b1dc2e9c605"), (sym("Row179PostEffectsRow179PostEffectsAnchor84"), "488b1d12e3c605"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor85"), "488b1dc8dcc605"),
    ):
        guard(site, stock, _BLOOM_ACTIVE, rip_offset=0)

    status_cut(sym("InitializeRetailRow179Autofocus"), "e868e55afe", _AUTOFOCUS, sym("Row179PostEffectsRow179PostEffectsSite31"),
               arguments="4889f24889fe", autofocus=True,
               live_out=lambda thunk: thunk.raw("b001"))
    # Keep 040253B6 stock. The separate DepthOfField installer replaces the
    # resource-producing edges under that call.
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor32"), "488b0d1b467308", _AUTOFOCUS_ACTIVE, rip_offset=0)
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor33"), "41c786b801000000000000", _AUTOFOCUS_RETIRE,
                   "85c074020f0b", arguments="4c89f6")

    status_cut(sym("Row179PostEffectsRow179PostEffectsAnchor34"), "e88c35fb00", _POSTFX, sym("Row179PostEffectsRow179PostEffectsSite35"),
               arguments="4889fe")
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor36"), "48891d6fb1a505", _POSTFX_RETIRE,
                   "85c074020f0b", rip_offset=0)
    for site, stock in (
        (sym("Row179PostEffectsRow179PostEffectsAnchor86"), "488b15bffdc20a"), (sym("Row179PostEffectsRow179PostEffectsAnchor87"), "488b35fc969e09"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor88"), "4c8b1d225a9e09"), (sym("Row179PostEffectsRow179PostEffectsAnchor89"), "488b3557589e09"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor90"), "488b1d85336c08"), (sym("Row179PostEffectsRow179PostEffectsAnchor91"), "488b15fb7f6b08"),
    ):
        guard(site, stock, _POSTFX_ACTIVE, rip_offset=0)

    status_cut(sym("RequireRetailMosaicEffect"), "e8ac59fb00", _MOSAIC, sym("Row179PostEffectsRow179PostEffectsSite38"), scoped=True)
    status_cut(sym("PrepareRetailMosaicConfigurations"), "488b070fb65708", _MOSAIC_RECIPES, sym("Row179PostEffectsRow179PostEffectsSite40"),
               arguments="4889fe")
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor41"), "554889e54157", _MOSAIC_ACTIVE)
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor42"), "8905fbbda505", _MOSAIC_RETIRE, "83f80176020f0b",
                   rip_offset=0)

    status_cut(sym("RequireRetailScreenTrailEffect"), "e88c5dfb00", _SCREEN_TRAIL, sym("Row179PostEffectsRow179PostEffectsSite44"), scoped=True)
    status_cut(sym("PrepareRetailScreenTrailConfigurations"), "488b0f0fb65708", _SCREEN_TRAIL_RECIPES, sym("Row179PostEffectsRow179PostEffectsSite46"),
               arguments="4889fe")
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor47"), "880d73bea505", _SCREEN_TRAIL_RETIRE,
                   "83f80176020f0b", rip_offset=0)
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor48"), "48891dce8dc705", _SCREEN_TRAIL_RETIRE,
                   "83f80176020f0b", rip_offset=0)
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor49"), "488d9424900d0000", _SCREEN_TRAIL_ACTIVE)
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor50"), "488b059fdc6c08", _SCREEN_TRAIL_ACTIVE, rip_offset=0)

    status_cut(sym("PrepareRetailRow179AcesVolume"), "e813f2abfd", _ACES, sym("Row179PostEffectsRow179PostEffectsSite52"),
               arguments="4889fe4c89c24c89c9", required=True)
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor53"), "e9c059dfff", _ACES_RETIRE, "84c075020f0b",
                   arguments="4889fe")

    def aces_writable(thunk, before):
        thunk.raw("488d6424809c50")
        thunk.rel("488b05", iat[_ACES_STATUS])
        thunk.raw("f70002000000")  # test dword [rax], 2
        stock = [thunk.branch("0f84")]
        # A stock declaration must still satisfy both real compute gates.
        thunk.rel("48833d", sym("Row179PostEffectsAcesWritableGlobal112") + _PE_OFFSET - 1)
        thunk.raw("00")
        stock.append(thunk.branch("0f84"))
        thunk.rel("833d", sym("Row179PostEffectsAcesWritableGlobal113") + _PE_OFFSET - 1)
        thunk.raw("02")
        stock.append(thunk.branch("0f85"))
        thunk.raw("0f0b")
        thunk.bind(stock)
        thunk.raw("589d488da42480000000")
        replay(sym("Row179PostEffectsRow179PostEffectsAnchor54"), thunk, before, rip_offset=0)

    install(sym("Row179PostEffectsRow179PostEffectsAnchor54"), "488b1d28656d08", aces_writable)

    def aces_extent(elf, stock, rejoin):
        def build(thunk, before):
            thunk.raw("488d6424809c50")
            thunk.rel("488b05", iat[_ACES_STATUS])
            thunk.raw("f70001000000")  # test dword [rax], 1
            fallback = thunk.branch("0f84")
            thunk.raw("589d488da42480000000")
            # The fixed 64-cube's base width and mip-zero clamped extent.
            thunk.raw("b940000000b84000000083f80183d000")
            thunk.rel("e9", rejoin + _PE_OFFSET)
            thunk.bind([fallback])
            thunk.raw("589d488da42480000000")
            replay(elf, thunk, before, rip_offset=0)

        install(elf, stock, build)

    aces_extent(sym("Row179PostEffectsRow179PostEffectsAnchor55"), "488b0529e25709", sym("Row179PostEffectsRow179PostEffectsSite56"))
    aces_extent(sym("Row179PostEffectsRow179PostEffectsAnchor57"), "488b05fa848608", sym("Row179PostEffectsRow179PostEffectsSite58"))
    aces_extent(sym("Row179PostEffectsRow179PostEffectsAnchor59"), "488b054703c30a", sym("Row179PostEffectsRow179PostEffectsSite60"))

    status_cut(sym("Row179PostEffectsRow179PostEffectsAnchor61"), "e897f5a5ff", _TRAIL, sym("PrepareRetailTrailIntersectVertexRasterDepthStates"))
    status_cut(sym("PrepareRetailTrailIntersectVertexRasterDepthStates"), "e822000000", _TRAIL_STATES, sym("CreateRetailTrailIntersectGeometry"))
    for site, stock in (
        (sym("Row179PostEffectsRow179PostEffectsAnchor93"), "488b1da00b6d08"), (sym("Row179PostEffectsRow179PostEffectsAnchor94"), "488b1df3066d08"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor95"), "488b1d0a026d08"), (sym("Row179PostEffectsRow179PostEffectsAnchor96"), "488b1d81fb6c08"),
    ):
        guard(site, stock, _TRAIL_ACTIVE, rip_offset=0)

    status_cut(sym("RequireRetailEntityMaskApplyFogEffect"), "e814e4ffff", _MASK, sym("Row179PostEffectsRow179PostEffectsSite66"), scoped=True)
    guard(sym("Row179PostEffectsRow179PostEffectsAnchor67"), "488b1d98d0b807", _MASK_ACTIVE, rip_offset=0)
    status_cut(sym("Row179PostEffectsRow179PostEffectsAnchor68"), "554889e50fb73ddbb36504", _MASK_RETIRE, None,
               rip_offset=4)

    def motion_blur_lookup(thunk, before):
        stock_return = sym("Row179PostEffectsStockReturnSite97") + _PE_OFFSET
        callee = stock_return + struct.unpack("<i", before[1:])[0]
        # 025D00E0 is a leaf cache query. It preserves EDI, so the bridge gets
        # the original key along with the actual RAX result on both arms.
        thunk.rel("e8", callee)
        thunk.code.extend(_SAVE)
        thunk.raw("4889c689fa")  # RSI = stock result, EDX = key.
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[_MOTION_BLUR])
        thunk.raw("83f801")
        native = thunk.branch("0f84")
        thunk.raw("85c074020f0b")
        thunk.code.extend(_RESTORE)
        thunk.rel("e9", stock_return)
        thunk.bind([native])
        thunk.code.extend(_RESTORE)
        thunk.rel("e9", sym("Row179PostEffectsMotionBlurLookupSite110") + _PE_OFFSET)

    install(sym("FindRetailRegisteredMotionBlurEffect"), "e8922fc3ff", motion_blur_lookup)
    status_cut(sym("WarmRetailRow179MotionBlurConfigurations"), "554889e541574156", _MOTION_BLUR_RECIPES, None,
               arguments="4889fe")
    for site, stock in (
        (sym("Row179PostEffectsRow179PostEffectsAnchor98"), "488b059aa93706"), (sym("Row179PostEffectsRow179PostEffectsAnchor99"), "488b0596a63706"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor100"), "4c8b0d8656de08"), (sym("Row179PostEffectsRow179PostEffectsAnchor101"), "4c8b0ddf52de08"),
        (sym("Row179PostEffectsRow179PostEffectsAnchor102"), "4c8b0d704fde08"), (sym("Row179PostEffectsRow179PostEffectsAnchor103"), "4c8b0d884dde08"),
    ):
        guard(site, stock, _MOTION_BLUR_ACTIVE, rip_offset=0)
    checked_replay(sym("Row179PostEffectsRow179PostEffectsAnchor71"), "488b1d228b1706", _MOTION_BLUR_RETIRE,
                   "84c075020f0b", rip_offset=0)

    status_cut(sym("PrepareRetailRow179CommonRg32fLayout"), "e87fa007fc", _VERTEX, sym("Row179PostEffectsRow179PostEffectsSite73"),
               arguments="4989c84889d14889f24889fe")
    checked_replay(sym("RetireRetailRow179RecipeStates"), "48391d8da9a505", _RECIPES_RETIRE, "84c075020f0b",
                   rip_offset=0)
