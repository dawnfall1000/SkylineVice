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

_KEY, _IMAGE, _KEY650 = 0x0386A690, 0x01BC6540, 0x0386A650
_GRID, _RAW, _RAW2 = 0x025D58D0, 0x0135DB40, 0x014CCAA0

# (site, callee) -- must match KEYED in startup_row180_ph_g4.rs.
KEYED_SITES = (
    (0x03869589, _KEY), (0x0386961A, _KEY), (0x0386967A, _KEY), (0x038696DA, _KEY),
    (0x0386973A, _KEY), (0x038697C1, _KEY), (0x03869873, _KEY), (0x038698D7, _KEY),
    (0x0386995A, _KEY), (0x03869A06, _IMAGE), (0x03869AA4, _KEY), (0x03869B94, _KEY),
    (0x03869BD2, _KEY), (0x03869C10, _KEY), (0x03869C74, _KEY),
    (0x02F2DC13, _KEY), (0x02F2DCD0, _KEY), (0x02F2DD7B, _KEY), (0x02F2DE35, _KEY),
    (0x02F2DE7E, _KEY), (0x02F2DEE7, _KEY), (0x02F2E1EA, _IMAGE), (0x02F2E2C3, _IMAGE),
    (0x02F2E364, _IMAGE), (0x02F2E43E, _IMAGE), (0x02F2E573, _IMAGE), (0x02F2E617, _IMAGE),
    (0x02F2E6BE, _IMAGE), (0x02F2E765, _IMAGE), (0x02F2E80C, _IMAGE), (0x02F2E9F0, _IMAGE),
    (0x02F2EABD, _IMAGE), (0x02F2EBEE, _IMAGE), (0x02F2EDC2, _IMAGE), (0x02F2EE66, _IMAGE),
    (0x02F2F22B, _KEY),
    (0x01BC74B0, _IMAGE), (0x01BC74FA, _IMAGE), (0x01BC787C, _IMAGE),
    (0x0386B3CB, _KEY), (0x0386B3FF, _KEY650),
    (0x0386B4FB, _KEY650),
)

# ColorPicker wrapper retirement precedes the stock global clears.
_COLOR_PICKER_RETIRE = (
    (0x0386B46E, "e8dd381600", "48c7057265660800000000"),
    (0x0386B480, "e8cb381600", "48c7056865660800000000"),
)

# C16 bank teardown keeps the original call and its exact original return word.
_MIP_RETIRE = (
    (0x064E389A, "e8e160f6ff", "488d3d5e239a05"),
    (0x064E38A6, "e8d560f6ff", "488d3d2a249a05"),
)

# Root constructors then aliases, with the owner key (guest RBX) passed for C16.
ROOT_SITES = (
    (0x029964A1, _GRID, True), (0x02996501, _GRID, True), (0x029965A6, _GRID, True),
    (0x02996628, _GRID, True), (0x02F32192, _GRID, False),
)
ALIAS_SITES = (
    (0x029964CF, _RAW, True), (0x02996521, _RAW, True), (0x02996542, _RAW2, True),
    (0x029965C5, _RAW, True), (0x029965E1, _RAW2, True), (0x0299664B, _RAW, True),
    (0x02996669, _RAW2, True), (0x02F321C1, _RAW, False),
)

# Engine frames that the saved-return chains rely on: PUSH RBP; MOV RBP,RSP.
FRAME_ENTRIES = (0x03869510, 0x02F2DB00, 0x01BC7390, 0x0386B320, 0x0386B4A0, 0x02996430,
                 0x02F320F0, 0x02F2F600, 0x02F30AF0, 0x02F2F9A0, 0x02F32050)
# Caller call sites whose return words the Rust chains compare against.
CALLER_ANCHORS = (
    (0x064D69D0, "e83b2b39fd"),   # 064D69D5: C11 frame 03869510
    (0x02F2F962, "e899e1ffff"),   # 02F2F967 -> 02F2DB00
    (0x02F2F0B3, None), (0x02F2F0D3, None),   # 02F2F0B8/D8 -> 01BC7390
    (0x02F32069, "e8b2929300"),   # 02F3206E -> 0386B320
    (0x02F32073, "e878000000"),   # 02F32078 -> 02F320F0
    (0x064D7DE2, "e8b93639fd"),   # 064D7DE7 -> 0386B4A0
    (0x064D7DDD, "e86ea2a5fc"),   # 064D7DE2 -> 02F32050
    (0x02F3033C, None),           # 02F30341 -> 02996430
    (0x02F2F931, "e86a000000"),   # 02F2F936 -> 02F2F9A0
    (0x02F30E00, None),           # 02F30E05 -> 02F2F600 (inside 02F30AF0)
)

# Direct RIP loads of the cells below, outside the producer (IDA xrefs on a
# private copy of the canonical database; computed readers are not excluded).
# (site, original bytes)
_NESTED_FENCES = (
    (0x064E1A7B, "4c8b351ee1a305"), (0x06505DAA, "488b3def9da105"),
    (0x065085EB, "488b3dae75a105"), (0x0650864D, "488b3d4c75a105"),
    (0x06508FC1, "488b3dd86ba105"), (0x06508FD2, "488b3dc76ba105"),
    (0x06508FEA, "488b35af6ba105"),
)
# C17 uses the same fence owner and one native operation dispatcher. Each
# entry gives the original instruction and the join once that operation is
# handled without a console descriptor. 0136ED71 tests *presence*, not a wait.
_C17_FENCES = (
    (0x0021AAD1, "488b05486fcb0b", 0x0021AB0B),
    (0x0131888F, "488b058a91bb0a", 0x013188F7),
    (0x013394FE, "488b051b85b90a", 0x01339666),
    (0x0136ED71, "48833daf2cb60a00", 0x0136ED7F),
    (0x064575CF, "48833d49a4a70500", 0x06457648),
    (0x064575D9, "4c8b3548a4a705", 0x06457648),
    (0x0645762C, "488b3deda3a705", 0x06457648),
)
# The two ColorPicker producer cuts dominate these console accesses. Leave
# the original instructions for stock replay; the native pass already does
# the storage-buffer bind, barriers and dispatch before these blocks.
_C17_FOLDED = (
    (0x01317741, "488b05e0a2bb0a"), (0x013177C3, "488b0d5ea2bb0a"),
    (0x0131854D, "488b05d494bb0a"), (0x013185D8, "488b0d4994bb0a"),
)
_C17_ANCHORS = (
    (0x0021AAF8, "0f84220f0000"), (0x0021AB09, "ffd04d8bbeb8f30100"),
    (0x013188E3, "41b88300000031f6c6872421010001e8996ff2fe48833dc9130d0900"),
    (0x0133950D, "440fb73dbfd5cf0a"), (0x01339666, "4883c4085b415c415d415e415f5dc3"),
    (0x0136ED79, "0f841a0600004d85f6"), (0x0136F399, "4d85f6"),
    (0x064575D7, "746f"), (0x06457633, "e838e183fa31c0488905dfa3a705488905e0a3a705"),
    (0x06457648, "6683bb9a34000000"),
)
# 0BE846A8: the 0x130-byte owner whose heap fields hold the C16 roots/aliases.
_C16_FENCES = tuple((site, bytes_) for site, bytes_ in (
    (0x0928C4B, "488b0d56ba550b"), (0x092FDA9, "4c8b3df848550b"), (0x0930431, "4c8b3d7042550b"),
    (0x2E3A4C1, "488b05e0a10409"), (0x36A5190, "488b3d11f57d08"), (0x36A51CB, "488b3dd6f47d08"),
    (0x36A5F9A, "488b3d07e77d08"), (0x36A6EF3, "488b05aed77d08"), (0x36A7B96, "488b3d0bcb7d08"),
    (0x36A7E79, "488b0528c87d08"), (0x36A7ED2, "488b05cfc77d08"), (0x36AA359, "488b0d48a37d08"),
    (0x36AA5EA, "488b05b7a07d08"), (0x36AAA2E, "488b05739c7d08"), (0x36AB3CE, "488b05d3927d08"),
    (0x36ABB27, "488b3d7a8b7d08"), (0x36ABB41, "488b05608b7d08"), (0x36ABBF0, "488b05b18a7d08"),
    (0x36B5E2A, "488b0577e87c08"), (0x36BABCD, "488b3dd49a7c08"), (0x36BFC15, "488b3d8c4a7c08"),
    (0x621E88C, "488b05155ec605"), (0x644B063, "488b1d3e96a305"), (0x644B08F, "488b1d1296a305"),
    (0x644B34D, "488b1d5493a305"), (0x644BBF1, "488b05b08aa305"), (0x644C413, "488b1d8e82a305"),
    (0x644C466, "488b1d3b82a305"), (0x644C4F8, "488b3da981a305"), (0x644C519, "488b3d8881a305"),
    (0x644E605, "488b3d9c60a305"), (0x644E659, "488b3d4860a305"), (0x644E66F, "488b3d3260a305"),
    (0x644E68A, "488b3d1760a305"), (0x644E6A2, "488b3dff5fa305"), (0x644EB26, "488b3d7b5ba305"),
    (0x644EB3C, "488b3d655ba305"), (0x644EB4F, "488b3d525ba305"), (0x644EB64, "488b3d3d5ba305"),
    (0x644EC36, "488b056b5aa305"),
))
_C16_OWNER_CELL = 0x0BE846A8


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
    for site, hex_bytes in _C16_FENCES:
        fence(site, bytes.fromhex(hex_bytes), iat[_C16_FLAG])

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
