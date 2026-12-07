"""Attach the checked mode-two arena operands and stock CPU publication."""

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
_OPERAND = b"skylinevice_mode2_geometry_operand"
EXPORTS = (_OPERAND,)

# Exact retail bytes. Only the two bounds instructions use a live operand in
# RCX. Other sites either substitute a base or replay the original publication.
_SITES = (
    (sym("ReadRetailModeTwoGeometryFirstBankBase"), "488b1db8731608", "rbx"),
    (sym("ReadRetailModeTwoGeometrySharedOrigin"), "488b0592b9ee07", "rax"),
    (sym("legacy_consumer_read_second_post_device_range_base"), "4c8b35da721608", "r14"),
    (sym("CheckRetailModeTwoGeometryFirstBankCapacity"), "483b355b721608", "first"),
    (sym("CheckRetailModeTwoGeometrySecondBankCapacity"), "483b0d58721608", "second"),
    (sym("ResumeRetailAfterModeTwoGeometryArenaPublication"), "bf38bd097b31f6", "commit"),
    (sym("ClearRetailModeTwoGeometrySlotsAfterStockTeardown"), "c5fe7f050d4d1508", "retire"),
)


def install_mode2_geometry(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Keep the original bounds traps, CPU shell constructors and retire order."""
    iat = export_iat_rva(_OPERAND)
    for elf, stock_hex, kind in _SITES:
        original = bytes.fromhex(stock_hex)
        end = elf + _PE + len(original)
        thunk = _Thunk(scene_code_rva + len(scene_code))
        thunk.code.extend(_SAVE)
        thunk.raw("4889ea")  # RDX = original RBP
        if kind == "first":
            thunk.raw("4889f1")  # RCX = original first demand (RSI)
        elif kind != "second":
            thunk.raw("31c9")
        thunk.raw("be")
        thunk.code.extend(struct.pack("<I", elf))
        thunk.rel("488d3d", 0)
        thunk.raw("c5f877")  # Saved all live AVX lanes above.
        thunk.rel("ff15", iat)
        thunk.raw("4883f8ff")
        refused = thunk.branch("0f84")
        thunk.raw("4885c0")
        stock = thunk.branch("0f84")

        if kind == "rbx":
            thunk.raw("4889c3")
        elif kind == "r14":
            thunk.raw("4989c6")
        elif kind == "rax":
            thunk.raw("4c8b9c240002000049894340")  # Substitute saved RAX.
        elif kind in ("first", "second"):
            # Use eight bytes below the saved caller frame, outside the title
            # red zone. Restore before comparing so the original CMP flags
            # and the subsequent unsigned bound branch retain their meaning.
            thunk.raw("4c8b9c2400020000498943f8")
        else:
            thunk.raw("4883f801")
            invalid = thunk.branch("0f85")
            thunk.bind([stock])
            stock = None

        thunk.code.extend(_RESTORE)
        if kind in ("first", "second"):
            thunk.raw("488da42428ffffff")  # LEA RSP, [RSP-0xd8]
            thunk.raw("483b3424" if kind == "first" else "483b0c24")
            thunk.raw("488da424d8000000")
        if kind == "commit":
            thunk.code.extend(original)
        elif kind == "retire":
            target = end + struct.unpack("<i", original[-4:])[0]
            thunk.rel(original[:-4].hex(), target)
        thunk.rel("e9", end)

        if stock is not None:
            thunk.bind([stock])
            thunk.code.extend(_RESTORE)
            target = end + struct.unpack("<i", original[-4:])[0]
            thunk.rel(original[:-4].hex(), target)
            thunk.rel("e9", end)
        thunk.bind([refused] if stock is not None else [refused, invalid])
        thunk.code.extend(_RESTORE)
        thunk.raw("0f0b")
        app_retarget(elf + _PE, stock_hex, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
