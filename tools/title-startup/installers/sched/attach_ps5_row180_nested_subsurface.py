"""Single detour owner for shared 0386E900 factories; row 180 has a separate bank."""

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
from installers.vkcore.attach_ps5_row181_mirror import (
    MIRROR_NESTED_ANCHORS, _BASE, _BUFFERS, _BUFFER_VIEWS, _NESTED,
    _NESTED_GEOMETRY as _MIRROR_GEOMETRY, _Thunk, mirror_nested_owner_or_trap,
)
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE

_ROW = (sym("Row180SubsurfaceHalfTargetAnchorsAnchor12"), sym("Row180EffectsRow180EffectsSite5"))
_OWNER = sym("Row180NestedSubsurfaceOwner")
_ACTIVE = b"skylinevice_row180_nested_subsurface_active"
_GEOMETRY = b"skylinevice_prepare_row180_nested_geometry"
_KINDS = ("image", "image_view", "buffer", "buffer_view")
_ROW_EXPORTS = {kind: f"skylinevice_create_row180_nested_{kind}".encode() for kind in _KINDS}
_MIRROR_EXPORTS = {kind: f"skylinevice_create_mirror_nested_{kind}".encode() for kind in _KINDS}
# Third, separately keyed owner (row 180 post-hair G4 / C12): the heap 0xA0 shell
# published at 0BF1FBA0 by 038693D0, entered through 03869A40 -> 038693D0 -> JMP
# 0386E900 from 03869510 (caller 064D69D0). Additive: row 180 and mirror arms are
# byte-for-byte the same instructions as before.
_THIRD = (sym("Row180NestedSubsurfaceThirdSite5"), sym("Row180NestedSubsurfaceThirdSite6"))
_THIRD_CELL = sym("Row180NestedSubsurfaceThirdCell")
_THIRD_ACTIVE = b"skylinevice_ph_g4_nested_bank_active"
_THIRD_GEOMETRY = b"skylinevice_prepare_ph_g4_nested_geometry"
_THIRD_EXPORTS = {kind: f"skylinevice_create_ph_g4_nested_{kind}".encode() for kind in _KINDS}
_THIRD_ANCHORS = (
    (sym("Row180NestedSubsurfaceThirdAnchorsAnchor7"), "488b3db8676b08"),   # rdi = [0BF1FBA0]
    (sym("Row180NestedSubsurfaceThirdAnchorsAnchor8"), "48893d30676b08"),   # [0BF1FBA0] = rdi
    (sym("Row180NestedSubsurfaceThirdAnchorsAnchor9"), "e96c540000"),       # tail JMP 0386E900
    (sym("Row180NestedSubsurfaceThirdAnchorsAnchor10"), "e88bf9ffff"),       # CALL 038693D0, return 03869A45
    (sym("Row180NestedSubsurfaceThirdAnchorsAnchor11"), "e83b2b39fd"),       # CALL 03869510, return 064D69D5
)
EXPORTS = (*_ROW_EXPORTS.values(), _ACTIVE, _GEOMETRY,
           *_THIRD_EXPORTS.values(), _THIRD_ACTIVE, _THIRD_GEOMETRY)

_ANCHORS = (
    (sym("Row180NestedSubsurfaceAnchorsAnchor12"), "e8866fed00"),  # parent return at 0299784A (a sibling detour)
    (sym("Row180NestedSubsurfaceAnchorsAnchor13"), "488d3d8a156b08"),  # exact relocated BF1FDB0 address
    (sym("Row180NestedSubsurfaceAnchorsAnchor14"), "e8a7000000"),
    (sym("Row180NestedSubsurfaceAnchorsAnchor15"), "745b"),  # R16 null skips the alias
    (sym("Row180NestedSubsurfaceAnchorsAnchor16"), "e88cad35fe48894308"),
    (sym("Row180NestedSubsurfaceAnchorsAnchor17"), "488983900000004883bb98000000007423"),
    (sym("Row180NestedSubsurfaceAnchorsAnchor18"), "ff104885c00f84fc000000"),  # cold CPU allocation, unmodified
    (sym("Row180NestedSubsurfaceAnchorsAnchor19"), "4889c7ba08000000b91000000041b80100000041b904000000"
                 "c5f857c031f6c5fc114020c5fc110048898398000000"),
    (sym("Row180NestedSubsurfaceAnchorsAnchor20"), "84c00f852bffffff"),
    (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41"),
    # Preserve the stock call to 0133DEE0. Its CPU pack reads only the
    # published view/backing dimensions and root counts from the native bank.
    (sym("Row180NestedSubsurfaceGuardsAnchor22"), "e8c9810100"),
)

# First accesses that can take the row-180 bank into still-legacy readers.
# 036B68D2 and 036B697E hand it to the subsurface passes. 064DDA53
# otherwise enters the alias-first legacy destructor at 064AECB0.
_GUARDS = (
    (sym("Row180NestedSubsurfaceGuardsAnchor23"), "4c8d35d7948608"),
    (sym("Row180NestedSubsurfaceGuardsAnchor24"), "4c8d352b948608"),
    (sym("Row180NestedSubsurfaceGuardsAnchor25"), "e85812fdff"),
)


def _origin(t, returns):
    t.raw("4989ea")  # r10 = unchanged title rbp
    mismatch = []
    for i, ret in enumerate(returns):
        if i:
            t.raw("4d8b12")
        t.rel("488d05", ret + _BASE)
        t.raw("49394208")
        mismatch.append(t.branch("0f85"))
    return mismatch


def _owner(t):
    t.rel("488d05", _OWNER + _BASE)
    t.raw("4839c3")  # cmp rbx, rax


def third_owner(t, to_stock):
    """Ancestry matched; RBX must be the shell published at 0BF1FBA0.

    A null shell (failed 0xA0 allocation) is the original failure path:
    replay stock. Any other shell is a foreign owner on this ancestry: UD2.
    """
    t.raw("4885db")  # test rbx, rbx
    to_stock.append(t.branch("0f84"))
    t.rel("483b1d", _THIRD_CELL + _BASE)  # cmp rbx, [rip + cell]
    t.raw("74020f0b")


def _stock(t, site, original):
    if original[0] == 0xe8:
        t.stock_call(site, original)
    else:
        t.code.extend(original)
        t.rel("e9", site + _BASE + len(original))


def install_row180_nested_subsurface(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_bytes):
    """Install INSTEAD OF the row-181 installer's shared 0386E900 detours."""
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []
    row = {kind: export_iat_rva(name) for kind, name in _ROW_EXPORTS.items()}
    mirror = {kind: export_iat_rva(name) for kind, name in _MIRROR_EXPORTS.items()}
    active = export_iat_rva(_ACTIVE)
    geometry = export_iat_rva(_GEOMETRY)
    mirror_geometry = export_iat_rva(_MIRROR_GEOMETRY)
    third = {kind: export_iat_rva(name) for kind, name in _THIRD_EXPORTS.items()}
    third_geometry = export_iat_rva(_THIRD_GEOMETRY)

    def check(site, hex_bytes):
        original = bytes.fromhex(hex_bytes)
        if read_bytes(site + _BASE, len(original)) != original:
            raise ValueError(f"row 180 nested subsurface original bytes differ at ELF {site:#010x}")
        return original

    def install(site, hex_bytes, build):
        original = check(site, hex_bytes)
        t = _Thunk(base + len(fragment))
        build(t, original)
        patches.append((site + _BASE, hex_bytes, t.base, b"\xe9"))
        fragment.extend(t.code)

    def factory(site, hex_bytes, kind, args, rejoin=None, *, mirror_args=None, third_args=None):
        if rejoin is None:
            rejoin = site + 5

        def build(t, original):
            def invoke(iat, marshal):
                t.raw("498b4340")  # restore saved RAX after chain checks
                t.raw(marshal)
                if kind != "image_view":
                    t.site_argument(site)
                t.rel("ff15", iat)
                t.raw("4883f8ff75020f0b")  # diagnostic sentinel, never publish it
                t.raw("4c8b9c240002000049894340")  # update saved RAX only
                t.code.extend(_RESTORE)
                t.rel("e9", rejoin + _BASE)

            null = []

            def null_source():
                # A missing root with no prior alias keeps the stock call and
                # its 0135E038 assertion; applies to either owner's arm.
                if kind == "buffer_view":
                    t.raw("4885ff")  # source in original RDI
                    nonnull = t.branch("0f85")
                    t.raw("4885d274020f0b")  # never pass a possible native prior alias to stock
                    null.append(t.branch("e9"))
                    t.bind([nonnull])

            t.code.extend(_SAVE)
            other = _origin(t, _ROW)
            _owner(t)
            t.raw("74020f0b")  # correct ancestry but unexpected owner: reject
            null_source()
            invoke(row[kind], args)
            t.bind(other)
            _owner(t)
            t.raw("75020f0b")  # this global must not hit a foreign caller's path
            stock = _origin(t, _NESTED)
            mirror_nested_owner_or_trap(t)  # RBX == [0BF6DD98], published at 064AEA2D
            null_source()
            invoke(mirror[kind], args if mirror_args is None else mirror_args)
            # Third owner: reached only when the mirror ancestry did not match.
            t.bind(stock)
            third_stock = _origin(t, _THIRD)
            third_owner(t, third_stock)
            null_source()
            invoke(third[kind], args if third_args is None else third_args)
            t.bind(third_stock + null)
            t.code.extend(_RESTORE)
            _stock(t, site, original)

        install(site, hex_bytes, build)

    for site, hex_bytes in (*_ANCHORS, *MIRROR_NESTED_ANCHORS, *_THIRD_ANCHORS):
        check(site, hex_bytes)

    factory(sym("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor26"), "e8af7b35fe", "image",
            "4989d14889de4889ca418b8bd0000000")
    factory(sym("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor27"), "410fb6442413", "image_view", "4889df4c89e6", sym("Row180NestedSubsurfaceRow180NestedSubsurfaceSite28"))
    for site, original in _BUFFERS:
        first_four = site < sym("Row181MirrorBuffersAnchor52")
        args = "89fa89f1" if first_four else "89d189f2"  # edx=count, ecx=stride
        # guest [rsp+0x10] vs [rsp]; saved r11 = guest rsp - 0xd0
        args += "4d8b83" + ("e0000000" if first_four else "d0000000") + "4889de"
        factory(site, original, "buffer", args)
    for site, original in _BUFFER_VIEWS:
        # Both exports are (site, owner, source, previous): the stock RDX
        # previous alias is the fourth SysV argument, RCX. The mirror arm
        # formerly left it in R8, which its four-argument export never reads.
        # The third arm uses the equivalent 8B-form encodings (MOV RCX,RDX; MOV RDX,RDI;
        # MOV RSI,RBX) so the mirror fixture's byte count of the 89-form stays exact.
        factory(site, original, "buffer_view", "4889d14889fa4889de",
                third_args="488bca488bd7488bf3")
    factory(sym("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29"), "e841c65700", "image", "4989d14889de4c89ea4489c14531c0")

    def admit_cold(t, export, check_owner):
        invalid = check_owner()
        t.raw("4885ff")
        invalid.append(t.branch("0f84"))
        t.raw("4839bb98000000")  # [rbx+98] == child in RDI
        invalid.append(t.branch("0f85"))
        for compare in ("85f6", "83fa08", "83f910", "4183f801", "4183f904"):
            t.raw(compare)
            invalid.append(t.branch("0f85"))
        for offset in range(0, 0x40, 8):
            t.raw(f"48837f{offset:02x}00")
            invalid.append(t.branch("0f85"))
        t.raw("415a589d488da42480000000")
        t.code.extend(_SAVE)
        # Keep the six stock register arguments. The seventh sits below the
        # vector save area, with pre-CALL alignment still intact.
        t.raw("4883ec1048891c24")
        t.rel("ff15", export)
        t.raw("4883c41083f80176020f0b")  # only false or true may resume
        t.raw("4c8b9c240002000049894340")
        t.code.extend(_RESTORE)
        t.rel("e9", sym("Row180NestedSubsurfaceAnchorsAnchor20") + _BASE)
        t.bind(invalid)
        t.raw("0f0b")  # changed ABI, pointer or shell

    def cold(t, original):
        # No writes to the CPU shell; the original path has already allocated,
        # zeroed and stored it. Call a native producer only on an exact arm.
        t.raw("488d6424809c504152")
        other = _origin(t, _ROW)

        def row_owner():
            _owner(t)
            return [t.branch("0f85")]

        admit_cold(t, geometry, row_owner)
        t.bind(other)
        _owner(t)
        t.raw("75020f0b")
        stock = _origin(t, _NESTED)

        def mirror_owner():
            mirror_nested_owner_or_trap(t)
            return []

        # Same admission and status contract, separate registry and export.
        admit_cold(t, mirror_geometry, mirror_owner)
        t.bind(stock)
        third_stock = _origin(t, _THIRD)
        t.raw("4885db")  # null shell: original failure path
        third_stock.append(t.branch("0f84"))

        def third_cold_owner():
            t.rel("483b1d", _THIRD_CELL + _BASE)  # RBX must be the published shell
            return [t.branch("0f85")]

        admit_cold(t, third_geometry, third_cold_owner)
        t.bind(third_stock)
        t.raw("415a589d488da42480000000")
        _stock(t, sym("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor30"), original)

    install(sym("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor30"), "e803f94002", cold)

    def guard(site, t, original):
        t.raw("488d6424809c50")
        t.rel("488b05", active)
        t.raw("80380074020f0b")
        t.raw("589d488da42480000000")
        if original[0] == 0xe8:
            _stock(t, site, original)
        else:
            t.rel(original[:-4].hex(), _OWNER + _BASE)
            t.rel("e9", site + _BASE + len(original))

    for site, original in _GUARDS:
        install(site, original, lambda t, raw, site=site: guard(site, t, raw))

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
