"""Row 180 post-hair group G4 after cut rework phase 2 (p2/phg45).

Left here: the C17 ColorPicker colour table root/alias (02F32192, 02F321C1)
with its seven fences, and the reader fences of the third 0386E900 owner
(C12, cell 0BF1FBA0). Both stay because another family still depends on
them: startup_color_picker requires 0BED1A20/0BED1A28 to be null and owned
here, and the shared nested installer stores Rust tokens in the 0BF1FBA0
shell. The 42 keyed-root arms (0386A690 / 01BC6540 / 0386A650), the C16
typed raw buffers (02996430: four 025D58D0 roots, four 0135DB40 and three
014CCAA0 aliases) and the C16 mip-bank / ColorPicker retire hooks are gone:
those calls run stock and the shared primitive owners serve them by their
arguments. Every cut is a whole-instruction JMP detour whose original bytes
are checked against the image being patched.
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

_ROOT = b"skylinevice_ph_g4_buffer_root"
_ALIAS = b"skylinevice_ph_g4_buffer_alias"
_C17_FENCE = b"skylinevice_ph_g4_c17_fence"
# Defined by the shared nested installer's extension; imported by name only.
_NESTED_FLAG = b"skylinevice_ph_g4_nested_bank_active"
EXPORTS = (_ROOT, _ALIAS, _C17_FENCE)

_GRID, _RAW = sym("CreateRetailTypedDisplayGridBuffer"), sym("PrimRawviewRaw")

# C17 root constructor then alias (owner key unused: static owner).
ROOT_SITES = ((sym("Row180PhG4RootSitesSite69"), _GRID, False),)
ALIAS_SITES = ((sym("Row180PhG4AliasSitesSite77"), _RAW, False),)

# Engine frame and caller call sites the C17 saved-return chain relies on.
FRAME_ENTRIES = (sym("Row180PhG4FrameEntriesSite14"),)
CALLER_ANCHORS = (
    (sym("Row180PhG4CallerAnchorsAnchor83"), "e878000000"),   # 02F32078 -> 02F320F0
    (sym("Row180PhG4CallerAnchorsAnchor84"), "e8b93639fd"),   # 064D7DE7 -> 0386B4A0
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

    for table in (ROOT_SITES, ALIAS_SITES):
        for site, callee, _ in table:
            if _call_target(site, read_bytes(site + _BASE, 5)) != callee:
                raise ValueError(f"row 180 G4 buffer site {site:#010x} calls another target")
    for table in (_NESTED_FENCES, _C17_FOLDED, _C17_ANCHORS):
        for site, hex_bytes in table:
            _site_check(read_bytes, site, bytes.fromhex(hex_bytes))
    for site, hex_bytes, _ in _C17_FENCES:
        _site_check(read_bytes, site, bytes.fromhex(hex_bytes))

    for site, _, owner in ROOT_SITES:
        hook(site, read_bytes(site + _BASE, 5), _ROOT, owner=owner)
    for site, _, owner in ALIAS_SITES:
        hook(site, read_bytes(site + _BASE, 5), _ALIAS, owner=owner)

    for site, hex_bytes in _NESTED_FENCES:
        fence(site, bytes.fromhex(hex_bytes), nested_flag)
    for site, hex_bytes, join in _C17_FENCES:
        fence(site, bytes.fromhex(hex_bytes), join=join)
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
