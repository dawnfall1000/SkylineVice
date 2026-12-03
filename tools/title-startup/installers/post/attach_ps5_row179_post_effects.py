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
    _SPLINES, _SPLINE_LUT, _SPLINE_BAKE, _SPLINE_RETIRE,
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
        thunk.rel("e8", 0x01C9CC60 + _PE_OFFSET)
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

    status_cut(0x02522CEA, "e8d1624201", _FREEZE, 0x02522CF6,
               arguments="4889de")
    status_cut(0x02522D01, "488b8b18010000", _FREEZE_DECLARATIONS, 0x02522D91,
               arguments="4889de", live_out=lambda thunk: thunk.raw("4531e4"))
    attachment_cut(0x02522DA4, "e827010000", _FREEZE_ATTACHMENT, 0x02522DA9,
                   "89d189f24889de", "48898328010000")
    status_cut(0x02522DA9, "440fb73d0f8a290c", _FREEZE_RECIPES, 0x02522EA1,
               arguments="4889de", rip_offset=0,
               live_out=lambda thunk: thunk.rel("488b0d", 0x0A3E9FA8 + _PE_OFFSET))
    for site, stock, receiver in (
        (0x064B0CF8, "e853e051fd", "4c89fe"),
        (0x064B315C, "e8efbb51fd", "4889de"),
    ):
        status_cut(site, stock, _FREEZE_RELEASE, site + 5,
                   arguments="4889fa" + receiver)
    attachment_cut(0x064B0D84, "e807993bfd", _FREEZE_ATTACHMENT, 0x064B0D89,
                   "0fb74a020fb7124c89fe", "")
    checked_replay(0x064B317F, "be40010000", _FREEZE_RETIRE, "83f80176020f0b",
                   arguments="4889de")
    guard(0x0384A8B9, "488b8328010000", _FREEZE_ACTIVE)
    guard(0x0384BF4F, "e82cddc502", _FREEZE_ACTIVE)
    guard(0x062A856F, "4883bf1801000000", _FREEZE_ACTIVE)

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
        thunk.rel("e9", 0x062A8FF2 + _PE_OFFSET)

    guard(0x062A8B7F, "4883bf1801000000", _FREEZE_ACTIVE, native=freeze_overlay)

    status_cut(0x02527821, "e89a174201", _TELESCOPIC, 0x02527B1D, scoped=True)
    status_cut(0x02527BC4, "e807050000", _TELESCOPIC_RECIPES, 0x02527C85,
               arguments="4889fe")
    checked_replay(0x064B31D2, "0fb73d475f2907", _TELESCOPIC_RETIRE,
                   "83f80174020f0b", rip_offset=0)
    for site, stock in (
        (0x038504ED, "488b1d148cef09"), (0x03850ECD, "488b1d3482ef09"),
        (0x038516D2, "488b1d2f7aef09"), (0x0385219B, "488b1d666fef09"),
        (0x062B5CAE, "488b1d53344907"), (0x062B6614, "488b1ded2a4907"),
    ):
        guard(site, stock, _TELESCOPIC_ACTIVE, rip_offset=0)
    guard(0x0385272A, "e8d1eba402", _TELESCOPIC_RECIPES_ACTIVE)

    status_cut(0x032F5A58, "e863356500", _SPLINES, 0x032F5A64,
               arguments="4889de")
    status_cut(0x03F70956, "e865000000", _SPLINE_LUT, 0x03F7095B,
               arguments="4889fa4c89f64c89c14d89c8",
               callers=(0x032F5D3C, 0x062B436B))
    checked_replay(0x062B3D52, "e8c9b790fc", _SPLINE_RETIRE, "84c075020f0b",
                   prepare=lambda thunk: thunk.rel("488b35", 0x0BF7DEF0))

    def spline_bake(thunk, before):
        thunk.code.extend(_SAVE)
        thunk.raw("4889de4c89e2")
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[_SPLINE_BAKE])
        thunk.raw("85c074020f0b")
        thunk.code.extend(_RESTORE)
        thunk.code.extend(before[:-2])
        thunk.rel("0f84", 0x028711AC + _PE_OFFSET)
        thunk.rel("e9", 0x02871195 + _PE_OFFSET)

    install(0x0287118D, "49837c2408007417", spline_bake)

    status_cut(0x029A31F5, "e8c65dfa00", _BLOOM, 0x029A32D8, scoped=True)
    for site, stock in (
        (0x0629F8C7, "488b1dc2e9c605"), (0x0629FF77, "488b1d12e3c605"),
        (0x062A05C1, "488b1dc8dcc605"),
    ):
        guard(site, stock, _BLOOM_ACTIVE, rip_offset=0)

    status_cut(0x04025313, "e868e55afe", _AUTOFOCUS, 0x04025318,
               arguments="4889f24889fe", autofocus=True,
               live_out=lambda thunk: thunk.raw("b001"))
    # Keep 040253B6 stock. The separate DepthOfField installer replaces the
    # resource-producing edges under that call.
    guard(0x038398D6, "488b0d1b467308", _AUTOFOCUS_ACTIVE, rip_offset=0)
    checked_replay(0x064B1E35, "41c786b801000000000000", _AUTOFOCUS_RETIRE,
                   "85c074020f0b", arguments="4c89f6")

    status_cut(0x02995A2F, "e88c35fb00", _POSTFX, 0x02995D0B,
               arguments="4889fe")
    checked_replay(0x064B3592, "48891d6fb1a505", _POSTFX_RETIRE,
                   "85c074020f0b", rip_offset=0)
    for site, stock in (
        (0x012DE942, "488b15bffdc20a"), (0x02525005, "488b35fc969e09"),
        (0x02528CDF, "4c8b1d225a9e09"), (0x02528EAA, "488b3557589e09"),
        (0x0384B37C, "488b1d85336c08"), (0x03856706, "488b15fb7f6b08"),
    ):
        guard(site, stock, _POSTFX_ACTIVE, rip_offset=0)

    status_cut(0x0299360F, "e8ac59fb00", _MOSAIC, 0x0299368D, scoped=True)
    status_cut(0x062B0E43, "488b070fb65708", _MOSAIC_RECIPES, 0x062B0F94,
               arguments="4889fe")
    guard(0x062B0FD0, "554889e54157", _MOSAIC_ACTIVE)
    checked_replay(0x064B31E9, "8905fbbda505", _MOSAIC_RETIRE, "83f80176020f0b",
                   rip_offset=0)

    status_cut(0x0299322F, "e88c5dfb00", _SCREEN_TRAIL, 0x029932C0, scoped=True)
    status_cut(0x062B5185, "488b0f0fb65708", _SCREEN_TRAIL_RECIPES, 0x062B51C6,
               arguments="4889fe")
    checked_replay(0x064B31EF, "880d73bea505", _SCREEN_TRAIL_RETIRE,
                   "83f80176020f0b", rip_offset=0)
    checked_replay(0x0629628B, "48891dce8dc705", _SCREEN_TRAIL_RETIRE,
                   "83f80176020f0b", rip_offset=0)
    guard(0x038411AB, "488d9424900d0000", _SCREEN_TRAIL_ACTIVE)
    guard(0x038413BA, "488b059fdc6c08", _SCREEN_TRAIL_ACTIVE, rip_offset=0)

    status_cut(0x064B17A8, "e813f2abfd", _ACES, 0x064B17AD,
               arguments="4889fe4c89c24c89c9", required=True)
    checked_replay(0x064B3AFB, "e9c059dfff", _ACES_RETIRE, "84c075020f0b",
                   arguments="4889fe")

    def aces_writable(thunk, before):
        thunk.raw("488d6424809c50")
        thunk.rel("488b05", iat[_ACES_STATUS])
        thunk.raw("f70002000000")  # test dword [rax], 2
        stock = [thunk.branch("0f84")]
        # A stock declaration must still satisfy both real compute gates.
        thunk.rel("48833d", 0x0B3CFAD0 + _PE_OFFSET - 1)
        thunk.raw("00")
        stock.append(thunk.branch("0f84"))
        thunk.rel("833d", 0x0B3CFB40 + _PE_OFFSET - 1)
        thunk.raw("02")
        stock.append(thunk.branch("0f85"))
        thunk.raw("0f0b")
        thunk.bind(stock)
        thunk.raw("589d488da42480000000")
        replay(0x03838101, thunk, before, rip_offset=0)

    install(0x03838101, "488b1d28656d08", aces_writable)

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

    aces_extent(0x029903F8, "488b0529e25709", 0x02990422)
    aces_extent(0x036A6127, "488b05fa848608", 0x036A6151)
    aces_extent(0x012DE2DA, "488b054703c30a", 0x012DE304)

    status_cut(0x02F33634, "e897f5a5ff", _TRAIL, 0x02F33639)
    status_cut(0x02F33639, "e822000000", _TRAIL_STATES, 0x02F3363E)
    for site, stock in (
        (0x0383D199, "488b1da00b6d08"), (0x0383D646, "488b1df3066d08"),
        (0x0383DB2F, "488b1d0a026d08"), (0x0383E1B8, "488b1d81fb6c08"),
    ):
        guard(site, stock, _TRAIL_ACTIVE, rip_offset=0)

    status_cut(0x0394ABA7, "e814e4ffff", _MASK, 0x0394AD1A, scoped=True)
    guard(0x03841D29, "488b1d98d0b807", _MASK_ACTIVE, rip_offset=0)
    status_cut(0x062A82C0, "554889e50fb73ddbb36504", _MASK_RETIRE, None,
               rip_offset=4)

    def motion_blur_lookup(thunk, before):
        stock_return = 0x0299D14E + _PE_OFFSET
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
        thunk.rel("e9", 0x0299D27B + _PE_OFFSET)

    install(0x0299D149, "e8922fc3ff", motion_blur_lookup)
    status_cut(0x062B1580, "554889e541574156", _MOTION_BLUR_RECIPES, None,
               arguments="4889fe")
    for site, stock in (
        (0x062B180F, "488b059aa93706"), (0x062B1B13, "488b0596a63706"),
        (0x03846DB3, "4c8b0d8656de08"), (0x03847162, "4c8b0ddf52de08"),
        (0x038474E1, "4c8b0d704fde08"), (0x038476D1, "4c8b0d884dde08"),
    ):
        guard(site, stock, _MOTION_BLUR_ACTIVE, rip_offset=0)
    checked_replay(0x064B36D7, "488b1d228b1706", _MOTION_BLUR_RETIRE,
                   "84c075020f0b", rip_offset=0)

    status_cut(0x064B150C, "e87fa007fc", _VERTEX, 0x064B1518,
               arguments="4989c84889d14889f24889fe")
    checked_replay(0x064B33C4, "48391d8da9a505", _RECIPES_RETIRE, "84c075020f0b",
                   rip_offset=0)
