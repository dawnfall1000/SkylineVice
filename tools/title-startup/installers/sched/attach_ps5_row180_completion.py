"""Checked deferred renderer completion labels and their first uses."""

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
_PREPARE = b"skylinevice_prepare_startup_row180_completion"
_RETIRE = b"skylinevice_retire_startup_row180_completion"
_MASK = b"skylinevice_startup_row180_completion_mask"
EXPORTS = (_PREPARE, _RETIRE, _MASK)

_REGISTRATIONS = (
    (sym("Row180CompletionRegistrationsAnchor1"), "e84af35eff"),
    (sym("Row180CompletionRegistrationsAnchor2"), "e82ff35eff"),
)
_RETIREMENTS = (
    (sym("Row180CompletionRetirementsAnchor3"), "488b3d9727f104", sym("Row180CompletionRetirementsGlobal4")),
    (sym("Row180CompletionRetirementsAnchor5"), "488b3d1427f104", sym("Row180CompletionRetirementsGlobal6")),
)
_READERS = (
    (sym("Row180CompletionReadersAnchor7"), "4c8b25301b2908", 1),
    (sym("Row180CompletionReadersAnchor8"), "488b1d6b0b2908", 1),
    (sym("Row180CompletionReadersAnchor9"), "4c8b3da8022908", 2),
    (sym("Row180CompletionReadersAnchor10"), "488b3ddb71210a", 2),
    (sym("Row180CompletionReadersAnchor11"), "488b3df0c51f0a", 2),
    # Stock cold initialization clears both guest cells. Do not lose an
    # active native generation through a reset before its teardown.
    (sym("Row180CompletionReadersAnchor12"), "c5f81105fb201005", 3),
)


def install_row180_completion(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Keep the original helper for stock backing and preserve nullable release."""
    iats = {name: export_iat_rva(name) for name in EXPORTS}

    def install(elf, stock, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        emit(thunk, elf, bytes.fromhex(stock))
        app_retarget(elf + _PE, stock, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def invoke(thunk, name, arguments):
        thunk.code.extend(_SAVE)
        thunk.raw(arguments)
        thunk.rel("488d3d", 0)
        thunk.raw("c5f877")
        thunk.rel("ff15", iats[name])

    def replay_rip(thunk, elf, original):
        end = elf + _PE + len(original)
        thunk.rel(original[:-4].hex(), end + struct.unpack("<i", original[-4:])[0])
        thunk.rel("e9", end)

    def register(thunk, elf, stock):
        invoke(thunk, _PREPARE, "4189c889d189f24889fe")
        thunk.raw("85c0")
        fallback = thunk.branch("0f84")
        thunk.raw("83f801")
        refused = thunk.branch("0f85")
        thunk.code.extend(_RESTORE)
        thunk.rel("e9", elf + _PE + len(stock))
        thunk.bind([fallback])
        thunk.code.extend(_RESTORE)
        thunk.stock_call(elf, stock)
        thunk.bind([refused])
        thunk.code.extend(_RESTORE)
        thunk.raw("0f0b")

    def retire(thunk, elf, stock, slot):
        invoke(thunk, _RETIRE, "be" + struct.pack("<I", slot).hex())
        thunk.raw("83f801")
        refused = thunk.branch("0f87")
        thunk.code.extend(_RESTORE)
        replay_rip(thunk, elf, stock)
        thunk.bind([refused])
        thunk.code.extend(_RESTORE)
        thunk.raw("0f0b")

    def guard(thunk, elf, stock, mask):
        thunk.raw("488d6424809c4153")  # Borrow stack below the guest red zone.
        thunk.rel("4c8b1d", iats[_MASK])
        thunk.raw("41f703" + struct.pack("<I", mask).hex())
        thunk.raw("415b74020f0b9d488da42480000000")
        replay_rip(thunk, elf, stock)

    for elf, stock in _REGISTRATIONS:
        install(elf, stock, register)
    for elf, stock, slot in _RETIREMENTS:
        install(elf, stock, lambda thunk, at, original: retire(thunk, at, original, slot))
    for elf, stock, mask in _READERS:
        install(elf, stock, lambda thunk, at, original: guard(thunk, at, original, mask))
