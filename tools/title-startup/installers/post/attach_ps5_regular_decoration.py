"""Preserve the stock regular decoration update and guard its resource producers.

The caller retains its real lock and all engine-owned record checks, writes,
and cleanup. The mode-entry and mode-exit calls are installed separately.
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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk


_PE = 0x10000
_REGULAR_RETURN = sym("UnlockRetailDecorationBlendManager")
_FRONTIERS = (
    # Conditional weak context hooks. Their stock rel32 slots target ELF zero.
    (sym("RegularDecorationFrontiersAnchor4"), "e82cc444fd"),
    # Active renderer marker, after its stock scope predicate.
    (sym("RegularDecorationFrontiersAnchor5"), "e8b9523b06"),
    (sym("RegularDecorationFrontiersAnchor6"), "e847c344fd"),
    # A model dependency admits up to five texture residency inputs.
    (sym("CheckRetailDecorationModelTextureResidency"), "e851ddadfd"),
    # A live atlas update reached the one-per-call render-scope setup (0x38).
    (sym("BeginRetailDecorationAtlasRenderScope"), "e8386d65fe"),
    (sym("RegularDecorationFrontiersAnchor9"), "e8fa8644fd"),
    # The pending terminal copy record passed its dependency/state predicate.
    (sym("ReadRetailDecorationPairedCopySourceView"), "488b7b104489fe"),
)


def install_regular_decoration_frontiers(scene_code, scene_code_rva, app_retarget):
    """Append scoped, byte-checked continuation guards for ELF 02BB3BA0."""
    def install(site, opcode, thunk):
        app_retarget(site + _PE, opcode, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    # The witnessed native frame has a real guest TLS block with an empty
    # renderer-context slot. Replay the original load and keep its condition
    # flags. Only a cold marker can use the native null-context continuation.
    site = sym("SelectRetailDecorationMarkerContextRoute")
    opcode = "4c8bb8d8ffffff7523"
    thunk = _Thunk(scene_code_rva + len(scene_code))
    thunk.raw(opcode[:14])  # mov r15,[rax-28h]
    thunk.raw("488d6424809c50")
    thunk.rel("488d05", _REGULAR_RETURN + _PE)
    thunk.raw("48394508")
    stock = [thunk.branch("0f85")]
    thunk.raw("4d85ff")
    stock.append(thunk.branch("0f85"))
    # RIP-relative compares have a trailing immediate byte.
    thunk.rel("833d", sym("RetailFrameProgressMarkerMagic") + _PE - 1)
    thunk.raw("00")
    unsupported = [thunk.branch("0f85")]
    thunk.rel("803d", sym("RegularDecorationRegularDecorationFrontiersGlobal16") + _PE - 1)
    thunk.raw("00")
    unsupported.append(thunk.branch("0f85"))
    thunk.raw("589d488da42480000000")
    thunk.rel("e9", sym("SaveRetailDecorationGuestThreadScope") + _PE)
    thunk.bind(unsupported)
    thunk.raw("589d488da424800000000f0b")
    thunk.bind(stock)
    thunk.raw("589d488da42480000000")
    thunk.rel("0f85", sym("RegularDecorationRegularDecorationFrontiersSite12") + _PE)
    thunk.rel("e9", sym("RegularDecorationRegularDecorationFrontiersSite13") + _PE)
    install(site, opcode, thunk)

    # Guard the original marker pop if the marker is enabled mid-call and
    # the captured native context still has no legacy object to pop.
    site = sym("RegularDecorationSite2")
    opcode = "41fe8e91210100"
    thunk = _Thunk(scene_code_rva + len(scene_code))
    thunk.raw("488d6424809c50")
    thunk.rel("488d05", _REGULAR_RETURN + _PE)
    thunk.raw("48394508")
    stock = [thunk.branch("0f85")]
    thunk.raw("4d85f6")
    stock.append(thunk.branch("0f85"))
    thunk.raw("589d488da424800000000f0b")
    thunk.bind(stock)
    thunk.raw("589d488da42480000000")
    thunk.raw(opcode)
    thunk.rel("e9", sym("CheckRetailDecorationPairedCopyBank") + _PE)
    install(site, opcode, thunk)

    for site, opcode in _FRONTIERS:
        original = bytes.fromhex(opcode)
        thunk = _Thunk(scene_code_rva + len(scene_code))
        thunk.raw("488d6424809c50")  # Preserve the title's red zone, flags and RAX.
        thunk.rel("488d05", _REGULAR_RETURN + _PE)
        thunk.raw("48394508")  # Only this regular-frame invocation.
        stock = thunk.branch("0f85")
        thunk.raw("589d488da42480000000")
        thunk.raw("0f0b")
        thunk.bind([stock])
        thunk.raw("589d488da42480000000")
        if original[0] == 0xE8:
            thunk.stock_call(site, original)
        else:
            thunk.code.extend(original)
            thunk.rel("e9", site + _PE + len(original))
        install(site, opcode, thunk)
