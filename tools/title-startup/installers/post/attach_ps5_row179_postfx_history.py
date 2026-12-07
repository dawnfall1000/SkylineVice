"""Original 1x1 postfx history producer, bindings, and lifecycle edges."""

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

_PE = 0x10000
_PREPARE = b"skylinevice_prepare_startup_postfx_history_pair"
_BIND = b"skylinevice_bind_startup_postfx_history_views"
_RETIRE = b"skylinevice_retire_startup_postfx_history"
_ACTIVE = b"skylinevice_startup_postfx_history_native"
EXPORTS = (_PREPARE, _BIND, _RETIRE, _ACTIVE)


def install_row179_postfx_history(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Attach the verified pair and retain each binding until its original release."""
    iat = {name: export_iat_rva(name) for name in EXPORTS}

    def install(site, opcode, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        emit(thunk, bytes.fromhex(opcode))
        app_retarget(site + _PE, opcode, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def invoke(thunk, symbol):
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[symbol])

    def replay(thunk, site, original):
        if original[0] == 0xe8:
            thunk.stock_call(site, original)
        else:
            rejoin = site + _PE + len(original)
            displacement = struct.unpack("<i", original[-4:])[0]
            thunk.rel(original[:-4].hex(), rejoin + displacement)
            thunk.rel("e9", rejoin)

    def create_or_bind(site, opcode, symbol):
        def emit(thunk, original):
            thunk.code.extend(_SAVE)
            if symbol == _PREPARE:
                thunk.raw("4889fe")  # RSI = stock payload.
            invoke(thunk, symbol)
            thunk.raw("85c0")
            stock = thunk.branch("0f84")
            thunk.raw("83f801")
            native = thunk.branch("0f84")
            if symbol == _PREPARE:
                thunk.raw("83f8037502cd41")
            thunk.raw("0f0b")
            thunk.bind([native])
            thunk.code.extend(_RESTORE)
            thunk.rel("e9", site + _PE + 5)
            thunk.bind([stock])
            thunk.code.extend(_RESTORE)
            replay(thunk, site, original)

        install(site, opcode, emit)

    create_or_bind(sym("CreateRetailRow179HistoryImagePair"), "e8e2a489ff", _PREPARE)
    create_or_bind(sym("ResumeRetailRow179DisplayBankAndBindHistoryViews"), "e8ad733bfd", _BIND)
    create_or_bind(sym("Row179PostfxHistoryRow179PostfxHistoryAnchor3"), "e8247f3bfd", _BIND)

    for site, opcode in (
        (sym("RetireRetailRow179HistoryViewReferences"), "e88e545bfd"),  # Retire retained backing references.
        (sym("Row179PostfxHistoryRow179PostfxHistoryAnchor5"), "488b3d67a5c505"),  # Retire roots before stock root cleanup.
    ):
        def retire(thunk, original):
            thunk.code.extend(_SAVE)
            thunk.raw("be")
            thunk.code.extend(struct.pack("<I", site))
            invoke(thunk, _RETIRE)
            thunk.raw("85c074020f0b")
            thunk.code.extend(_RESTORE)
            replay(thunk, site, original)

        install(site, opcode, retire)

    for site, opcode in (
        (sym("Row179PostfxHistoryRow179PostfxHistoryAnchor6"), "488d0d3d256d08"),  # Per-frame index rotation / raw pair selection.
        (sym("Row179PostfxHistoryRow179PostfxHistoryAnchor7"), "488d0dbbe4a505"),  # Resize raw title-pointer publication.
    ):
        def guard(thunk, original):
            thunk.raw("488d6424809c50")
            thunk.rel("488b05", iat[_ACTIVE])
            thunk.raw("803800")
            stock = thunk.branch("0f84")
            thunk.raw("589d488da424800000000f0b")
            thunk.bind([stock])
            thunk.raw("589d488da42480000000")
            replay(thunk, site, original)

        install(site, opcode, guard)
