"""Row 180 post-hair group G4: keyed roots (C11/C13/C16/C17/C18), typed raw
buffers (C16/C17) and the owner-load fences of the third 0386E900 owner (C12).

The third nested owner itself is an additive arm of the single shared
0386E900 installer (attach_ps5_row180_nested_subsurface.py); only its
reader fences live here.  Every cut is a whole-instruction JMP detour whose
original bytes are checked against the image being patched.  Static evidence
only; nothing here has been run in a title boot.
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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE

_BASE = 0x10000

_KEYED = b"skylinevice_ph_g4_keyed_root"
_ROOT = b"skylinevice_ph_g4_buffer_root"
_ALIAS = b"skylinevice_ph_g4_buffer_alias"
_C16_FLAG = b"skylinevice_ph_g4_c16_buffers_active"
_C17_FENCE = b"skylinevice_ph_g4_c17_fence"
# Defined by the shared nested installer's extension; imported by name only.
_NESTED_FLAG = b"skylinevice_ph_g4_nested_bank_active"
EXPORTS = (_KEYED, _ROOT, _ALIAS, _C16_FLAG, _C17_FENCE)

_KEY, _IMAGE, _KEY650 = sym("PrimKeyedtargetTexture"), sym("CreateRetailColorTargetBacking"), sym("Row180PhG5AnchorsAnchor330")
_GRID, _RAW, _RAW2 = sym("CreateRetailTypedDisplayGridBuffer"), sym("PrimRawviewRaw"), sym("CreateRetailBufferSampledViewAlias")

# (site, callee) -- must match KEYED in startup_row180_ph_g4.rs.
KEYED_SITES = (
    (sym("Row180PhG4KeyedSitesSite19"), _KEY), (sym("Row180PhG4KeyedSitesSite20"), _KEY), (sym("Row180PhG4KeyedSitesSite21"), _KEY), (sym("Row180PhG4KeyedSitesSite22"), _KEY),
    (sym("Row180PhG4KeyedSitesSite23"), _KEY), (sym("Row180PhG4KeyedSitesSite24"), _KEY), (sym("Row180PhG4KeyedSitesSite25"), _KEY), (sym("Row180PhG4KeyedSitesSite26"), _KEY),
    (sym("Row180PhG4KeyedSitesSite27"), _KEY), (sym("PostgroupSitesSite92"), _IMAGE), (sym("Row180PhG4KeyedSitesSite29"), _KEY), (sym("Row180PhG4KeyedSitesSite30"), _KEY),
    (sym("Row180PhG4KeyedSitesSite31"), _KEY), (sym("Row180PhG4KeyedSitesSite32"), _KEY), (sym("Row180PhG4KeyedSitesSite33"), _KEY),
    (sym("Row180PhG4KeyedSitesSite34"), _KEY), (sym("Row180PhG4KeyedSitesSite35"), _KEY), (sym("Row180PhG4KeyedSitesSite36"), _KEY), (sym("Row180PhG4KeyedSitesSite37"), _KEY),
    (sym("Row180PhG4KeyedSitesSite38"), _KEY), (sym("Row180PhG4KeyedSitesSite39"), _KEY), (sym("Row180PhG4KeyedSitesSite40"), _IMAGE), (sym("Row180PhG4KeyedSitesSite41"), _IMAGE),
    (sym("Row180PhG4KeyedSitesSite42"), _IMAGE), (sym("Row180PhG4KeyedSitesSite43"), _IMAGE), (sym("Row180PhG4KeyedSitesSite44"), _IMAGE), (sym("Row180PhG4KeyedSitesSite45"), _IMAGE),
    (sym("Row180PhG4KeyedSitesSite46"), _IMAGE), (sym("Row180PhG4KeyedSitesSite47"), _IMAGE), (sym("Row180PhG4KeyedSitesSite48"), _IMAGE), (sym("Row180PhG4KeyedSitesSite49"), _IMAGE),
    (sym("Row180PhG4KeyedSitesSite50"), _IMAGE), (sym("Row180PhG4KeyedSitesSite51"), _IMAGE), (sym("Row180PhG4KeyedSitesSite52"), _IMAGE), (sym("Row180PhG4KeyedSitesSite53"), _IMAGE),
    (sym("Row180PhG4KeyedSitesSite54"), _KEY),
    (sym("G4_keyed_image_R16G16_mip8_site"), _IMAGE), (sym("Row180PhG4KeyedSitesSite56"), _IMAGE), (sym("G4_keyed_image_R16_mip3_site"), _IMAGE),
    (sym("call_ColorPickerTargetKeyedRoot"), _KEY), (sym("DeclareColorPickerDepthTarget"), _KEY650),
    (sym("Row180PhG4KeyedSitesSite60"), _KEY650),
)

# ColorPicker wrapper retirement precedes the stock global clears.
_COLOR_PICKER_RETIRE = (
    (sym("ReleaseColorPickerColorTarget"), "e8dd381600", "48c7057265660800000000"),
    (sym("ReleaseColorPickerDepthTarget"), "e8cb381600", "48c7056865660800000000"),
)

# C16 bank teardown keeps the original call and its exact original return word.
_MIP_RETIRE = (
    (sym("CallRetireC16FirstMipBank"), "e8e160f6ff", "488d3d5e239a05"),
    (sym("Row180PhG4MipRetireAnchor64"), "e8d560f6ff", "488d3d2a249a05"),
)

# Root constructors then aliases, with the owner key (guest RBX) passed for C16.
ROOT_SITES = (
    (sym("Row180PhG4RootSitesSite65"), _GRID, True), (sym("Row180PhG4RootSitesSite66"), _GRID, True), (sym("Row180PhG4RootSitesSite67"), _GRID, True),
    (sym("Row180PhG4RootSitesSite68"), _GRID, True), (sym("Row180PhG4RootSitesSite69"), _GRID, False),
)
ALIAS_SITES = (
    (sym("Row180PhG4AliasSitesSite70"), _RAW, True), (sym("Row180PhG4AliasSitesSite71"), _RAW, True), (sym("Row180PhG4AliasSitesSite72"), _RAW2, True),
    (sym("Row180PhG4AliasSitesSite73"), _RAW, True), (sym("Row180PhG4AliasSitesSite74"), _RAW2, True), (sym("Row180PhG4AliasSitesSite75"), _RAW, True),
    (sym("Row180PhG4AliasSitesSite76"), _RAW2, True), (sym("Row180PhG4AliasSitesSite77"), _RAW, False),
)

# Engine frames that the saved-return chains rely on: PUSH RBP; MOV RBP,RSP.
FRAME_ENTRIES = (sym("Row180P2C11ContAnchorsSite9"), sym("Row180PhG4FrameEntriesSite9"), sym("Row180PhG4FrameEntriesSite10"), sym("Row180PhG4FrameEntriesSite11"), sym("Row180PhG4FrameEntriesSite12"), sym("Row180PhG5AnchorsAnchor344"),
                 sym("Row180PhG4FrameEntriesSite14"), sym("Row180PhG4FrameEntriesSite15"), sym("Row180PhG4FrameEntriesSite16"), sym("Row180PhG4FrameEntriesSite17"), sym("Row180PhG4FrameEntriesSite18"))
# Caller call sites whose return words the Rust chains compare against.
CALLER_ANCHORS = (
    (sym("Row180NestedSubsurfaceThirdAnchorsAnchor11"), "e83b2b39fd"),   # 064D69D5: C11 frame 03869510
    (sym("Row180PhG4CallerAnchorsAnchor79"), "e899e1ffff"),   # 02F2F967 -> 02F2DB00
    (sym("Row180P4CensusAnchorsSite34"), None), (sym("Row180P4CensusAnchorsSite35"), None),   # 02F2F0B8/D8 -> 01BC7390
    (sym("Row180PhG4CallerAnchorsAnchor82"), "e8b2929300"),   # 02F3206E -> 0386B320
    (sym("Row180PhG4CallerAnchorsAnchor83"), "e878000000"),   # 02F32078 -> 02F320F0
    (sym("Row180PhG4CallerAnchorsAnchor84"), "e8b93639fd"),   # 064D7DE7 -> 0386B4A0
    (sym("Row180PhG4CallerAnchorsAnchor85"), "e86ea2a5fc"),   # 064D7DE2 -> 02F32050
    (sym("Row180PhG4CallerAnchorsSite86"), None),           # 02F30341 -> 02996430
    (sym("Row180PhG4CallerAnchorsAnchor87"), "e86a000000"),   # 02F2F936 -> 02F2F9A0
    (sym("Row180PhG4CallerAnchorsSite88"), None),           # 02F30E05 -> 02F2F600 (inside 02F30AF0)
)

# Direct RIP loads of the cells below, outside the producer (IDA xrefs on a
# private copy of the canonical database; computed readers are not excluded).
# (site, original bytes)
_NESTED_FENCES = (
    (sym("Row180PhG4NestedFencesAnchor89"), "4c8b351ee1a305"), (sym("Row180PhG4NestedFencesAnchor90"), "488b3def9da105"),
    (sym("Row180PhG4NestedFencesAnchor91"), "488b3dae75a105"), (sym("Row180PhG4NestedFencesAnchor92"), "488b3d4c75a105"),
    (sym("Row180PhG4NestedFencesAnchor93"), "488b3dd86ba105"), (sym("Row180PhG4NestedFencesAnchor94"), "488b3dc76ba105"),
    (sym("Row180PhG4NestedFencesAnchor95"), "488b35af6ba105"),
)
# C17 uses the same fence owner and one native operation dispatcher. Each
# entry gives the original instruction and the join once that operation is
# handled without a console descriptor. 0136ED71 tests *presence*, not a wait.
_C17_FENCES = (
    (sym("Row180PhG4C17FencesAnchor96"), "488b05486fcb0b", sym("Row180PhG4C17FencesSite97")),
    (sym("Row180PhG4C17FencesAnchor98"), "488b058a91bb0a", sym("Row180PhG4C17FencesSite99")),
    (sym("Row180PhG4C17FencesAnchor100"), "488b051b85b90a", sym("Row180PhG4C17AnchorsAnchor118")),
    (sym("Row180PhG4C17FencesAnchor102"), "48833daf2cb60a00", sym("Row180PhG4C17FencesSite103")),
    (sym("Row180PhG4C17FencesAnchor104"), "48833d49a4a70500", sym("Row180PhG4C17AnchorsAnchor123")),
    (sym("Row180PhG4C17FencesAnchor106"), "4c8b3548a4a705", sym("Row180PhG4C17AnchorsAnchor123")),
    (sym("Row180PhG4C17FencesAnchor108"), "488b3deda3a705", sym("Row180PhG4C17AnchorsAnchor123")),
)
# The two ColorPicker producer cuts dominate these console accesses. Leave
# the original instructions for stock replay; the native pass already does
# the storage-buffer bind, barriers and dispatch before these blocks.
_C17_FOLDED = (
    (sym("Row180PhG4C17FoldedAnchor110"), "488b05e0a2bb0a"), (sym("Row180PhG4C17FoldedAnchor111"), "488b0d5ea2bb0a"),
    (sym("Row180PhG4C17FoldedAnchor112"), "488b05d494bb0a"), (sym("Row180PhG4C17FoldedAnchor113"), "488b0d4994bb0a"),
)
_C17_ANCHORS = (
    (sym("Row180PhG4C17AnchorsAnchor114"), "0f84220f0000"), (sym("Row180PhG4C17AnchorsAnchor115"), "ffd04d8bbeb8f30100"),
    (sym("Row180PhG4C17AnchorsAnchor116"), "41b88300000031f6c6872421010001e8996ff2fe48833dc9130d0900"),
    (sym("Row180PhG4C17AnchorsAnchor117"), "440fb73dbfd5cf0a"), (sym("Row180PhG4C17AnchorsAnchor118"), "4883c4085b415c415d415e415f5dc3"),
    (sym("Row180PhG4C17AnchorsAnchor119"), "0f841a0600004d85f6"), (sym("Row180PhG4C17AnchorsAnchor120"), "4d85f6"),
    (sym("Row180PhG4C17AnchorsAnchor121"), "746f"), (sym("Row180PhG4C17AnchorsAnchor122"), "e838e183fa31c0488905dfa3a705488905e0a3a705"),
    (sym("Row180PhG4C17AnchorsAnchor123"), "6683bb9a34000000"),
)
# 0BE846A8: the 0x130-byte owner whose heap fields hold the C16 roots/aliases.
_C16_FENCES = tuple((site, bytes_) for site, bytes_ in (
    (sym("Row180PhG4C16FencesAnchor124"), "488b0d56ba550b"), (sym("Row180PhG4C16FencesAnchor125"), "4c8b3df848550b"), (sym("Row180PhG4C16FencesAnchor126"), "4c8b3d7042550b"),
    (sym("Row180PhG4C16FencesAnchor127"), "488b05e0a10409"), (sym("Row180PhG4C16FencesAnchor128"), "488b3d11f57d08"), (sym("Row180PhG4C16FencesAnchor129"), "488b3dd6f47d08"),
    (sym("Row180PhG4C16FencesAnchor130"), "488b3d07e77d08"), (sym("Row180PhG4C16FencesAnchor131"), "488b05aed77d08"), (sym("Row180PhG4C16FencesAnchor132"), "488b3d0bcb7d08"),
    (sym("Row180PhG4C16FencesAnchor133"), "488b0528c87d08"), (sym("Row180PhG4C16FencesAnchor134"), "488b05cfc77d08"), (sym("Row180PhG4C16FencesAnchor135"), "488b0d48a37d08"),
    (sym("Row180PhG4C16FencesAnchor136"), "488b05b7a07d08"), (sym("Row180PhG4C16FencesAnchor137"), "488b05739c7d08"), (sym("Row180PhG4C16FencesAnchor138"), "488b05d3927d08"),
    (sym("Row180PhG4C16FencesAnchor139"), "488b3d7a8b7d08"), (sym("Row180PhG4C16FencesAnchor140"), "488b05608b7d08"), (sym("Row180PhG4C16FencesAnchor141"), "488b05b18a7d08"),
    (sym("Row180PhG4C16FencesAnchor142"), "488b0577e87c08"), (sym("Row180PhG4C16FencesAnchor143"), "488b3dd49a7c08"), (sym("Row180PhG4C16FencesAnchor144"), "488b3d8c4a7c08"),
    (sym("Row180PhG4C16FencesAnchor145"), "488b05155ec605"), (sym("Row180PhG4C16FencesAnchor146"), "488b1d3e96a305"), (sym("Row180PhG4C16FencesAnchor147"), "488b1d1296a305"),
    (sym("Row180PhG4C16FencesAnchor148"), "488b1d5493a305"), (sym("Row180PhG4C16FencesAnchor149"), "488b05b08aa305"), (sym("Row180PhG4C16FencesAnchor150"), "488b1d8e82a305"),
    (sym("Row180PhG4C16FencesAnchor151"), "488b1d3b82a305"), (sym("Row180PhG4C16FencesAnchor152"), "488b3da981a305"), (sym("Row180PhG4C16FencesAnchor153"), "488b3d8881a305"),
    (sym("Row180PhG4C16FencesAnchor154"), "488b3d9c60a305"), (sym("Row180PhG4C16FencesAnchor155"), "488b3d4860a305"), (sym("Row180PhG4C16FencesAnchor156"), "488b3d3260a305"),
    (sym("Row180PhG4C16FencesAnchor157"), "488b3d1760a305"), (sym("Row180PhG4C16FencesAnchor158"), "488b3dff5fa305"), (sym("Row180PhG4C16FencesAnchor159"), "488b3d7b5ba305"),
    (sym("Row180PhG4C16FencesAnchor160"), "488b3d655ba305"), (sym("Row180PhG4C16FencesAnchor161"), "488b3d525ba305"), (sym("Row180PhG4C16FencesAnchor162"), "488b3d3d5ba305"),
    (sym("Row180PhG4C16FencesAnchor163"), "488b056b5aa305"),
))
_C16_OWNER_CELL = sym("Row180PhG4C16OwnerCell")


def _site_check(read_bytes, site, expected):
    if read_bytes(site + _BASE, len(expected)) != expected:
        raise ValueError(f"row 180 G4 original bytes differ at ELF {site:#010x}")
    return expected


def _call_target(site, original):
    if original[0] != 0xE8 or len(original) != 5:
        raise ValueError(f"row 180 G4 site {site:#010x} is not a CALL rel32")
    return (site + 5 + struct.unpack("<i", original[1:])[0]) & 0xFFFFFFFF


def _reloc_rip(t, original, site):
    """Re-emit a `REX op modrm disp32 [imm]` RIP-relative instruction at the thunk."""
    if original[2] & 0xC7 != 0x05:
        raise ValueError(f"row 180 G4 fence at {site:#010x} is not RIP-relative")
    trailing = original[7:]
    target = site + len(original) + struct.unpack("<i", original[3:7])[0]
    t.code.extend(original[:3])
    here = t.base + len(t.code) + 4 + len(trailing)
    t.code.extend(struct.pack("<i", target + _BASE - here))
    t.code.extend(trailing)


def install_row180_ph_g4(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append checked thunks; app_retarget validates the PE span before patching."""
    iat = {name: export_iat_rva(name) for name in EXPORTS}
    nested_flag = export_iat_rva(_NESTED_FLAG)
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def begin(site, original):
        t = _Thunk(base + len(fragment))
        return t, (site + _BASE, original.hex(), t.base, b"\xe9")

    def finish(t, patch):
        patches.append(patch)
        fragment.extend(t.code)

    def call_native(t, site, name, *, owner):
        t.code.extend(_SAVE)
        t.rel("488d3d", 0)             # RDI = mapped title image
        t.raw("be")                    # ESI = ELF site
        t.code.extend(struct.pack("<I", site))
        t.raw("4c8b9c2400020000")      # R11 = guest register block
        t.raw("4c89da")                # RDX = frame
        t.raw("4889e9")                # RCX = guest RBP
        if owner:
            t.raw("4989d8")            # R8 = guest RBX (owner object)
        else:
            t.raw("4531c0")            # R8 = 0
        t.rel("ff15", iat[name])
        t.raw("83f801")                # status 1: replay stock
        stock = t.branch("0f84")
        t.raw("85c07402" "0f0b")       # any other nonzero status: focused trap
        t.code.extend(_RESTORE)         # RAX comes from the (updated) frame
        t.rel("e9", site + _BASE + 5)
        t.bind([stock])
        t.code.extend(_RESTORE)

    def hook(site, original, name, *, owner=False):
        t, patch = begin(site, original)
        call_native(t, site, name, owner=owner)
        t.stock_call(site, original)
        finish(t, patch)

    def fence(site, original, flag_iat=None, join=None):
        t, patch = begin(site, original)
        if join is None:
            t.raw("488d6424809c50")                # keep the red zone, save flags and RAX
            t.rel("488b05", flag_iat)
            t.raw("80380074020f0b")                # other owners retain their focused guard
            t.raw("589d488da42480000000")
        else:
            t.code.extend(_SAVE)
            t.rel("488d3d", 0)                     # RDI = mapped title image
            t.raw("be" + struct.pack("<I", site).hex())  # ESI = ELF site
            t.rel("ff15", iat[_C17_FENCE])
            t.raw("83f801")
            stock = t.branch("0f84")                # STOCK: replay the original instruction
            t.raw("85c074020f0b")                  # unexpected native errors never replay stock
            t.code.extend(_RESTORE)
            t.rel("e9", join + _BASE)
            t.bind([stock])
            t.code.extend(_RESTORE)
        _reloc_rip(t, original, site)
        t.rel("e9", site + _BASE + len(original))
        finish(t, patch)

    # Complete every byte and branch check before any output changes.
    for entry in FRAME_ENTRIES:
        _site_check(read_bytes, entry, bytes.fromhex("554889e5"))
    for site, hex_bytes in CALLER_ANCHORS:
        raw = read_bytes(site + _BASE, 5)
        if raw[0] != 0xE8 or (hex_bytes and raw != bytes.fromhex(hex_bytes)):
            raise ValueError(f"row 180 G4 caller anchor differs at ELF {site:#010x}")

    for site, expected, clear in _COLOR_PICKER_RETIRE:
        _site_check(read_bytes, site, bytes.fromhex(expected))
        _site_check(read_bytes, site + 5, bytes.fromhex(clear))

    for site, callee in KEYED_SITES:
        original = read_bytes(site + _BASE, 5)
        if _call_target(site, original) != callee:
            raise ValueError(f"row 180 G4 keyed site {site:#010x} calls another target")
    for table in (ROOT_SITES, ALIAS_SITES):
        for site, callee, _ in table:
            if _call_target(site, read_bytes(site + _BASE, 5)) != callee:
                raise ValueError(f"row 180 G4 buffer site {site:#010x} calls another target")
    for table in (_NESTED_FENCES, _C17_FOLDED, _C17_ANCHORS, _C16_FENCES):
        for site, hex_bytes in table:
            _site_check(read_bytes, site, bytes.fromhex(hex_bytes))
    for site, hex_bytes, _ in _C17_FENCES:
        _site_check(read_bytes, site, bytes.fromhex(hex_bytes))

    for site, expected, setup in _MIP_RETIRE:
        _site_check(read_bytes, site - 7, bytes.fromhex(setup))
        _site_check(read_bytes, site, bytes.fromhex(expected))

    for site, _ in KEYED_SITES:
        hook(site, read_bytes(site + _BASE, 5), _KEYED, owner=False)
    for site, expected, _ in (*_MIP_RETIRE, *_COLOR_PICKER_RETIRE):
        hook(site, bytes.fromhex(expected), _KEYED)
    for site, _, owner in ROOT_SITES:
        hook(site, read_bytes(site + _BASE, 5), _ROOT, owner=owner)
    for site, _, owner in ALIAS_SITES:
        hook(site, read_bytes(site + _BASE, 5), _ALIAS, owner=owner)

    for site, hex_bytes in _NESTED_FENCES:
        fence(site, bytes.fromhex(hex_bytes), nested_flag)
    for site, hex_bytes, join in _C17_FENCES:
        fence(site, bytes.fromhex(hex_bytes), join=join)
    # r203: the 40 loads of CascadeShadowClassifierOwner 0BE846A8 run stock (bytes are
    # still checked above). They were UD2 fences on any read once a native C16 root
    # existed; the first one reached (0621E88C, boot r202a) only updates CPU parameters
    # of the owner (+0xF0, +0x11C). Readers that need the native roots get owners at
    # their bind/dispatch primitives, not a trap on the owner cell.

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
