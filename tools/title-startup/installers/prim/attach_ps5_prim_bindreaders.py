"""Owner-qualified view retirement before the guest descriptor/free path."""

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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_prim_bindreaders_retire",)
HAIR = sym("PrimBindreadersHair")
NEAR = sym("PrimBindreadersNear")
NEAR_CELL = sym("PrimBindreadersNearCell")
WINDOWS = (
    (HAIR, "4c8b77084889fb"),  # first alias load, before any guest free
    (NEAR, "488b1d157ec805"),  # near-surface alias, before its guest free
)


def retire_thunk(base, elf, iat, original):
    th = _Thunk(base, _pe(elf), original, {"retire": iat})
    th.emit("4889fa")  # live RDI shell (ignored for the static near alias)
    th.image()
    th.emit(b"\xbe" + elf.to_bytes(4, "little"))
    th.call("retire")
    th.emit("85c0")
    th.rel("0f85", "reject")
    th.restore()
    # Reload the real publication after native retirement. Stock owns the
    # subsequent null tests, stores, other alias releases and root teardown.
    th.replay(3, 7) if elf == NEAR else th.replay()
    return th.finish()


def install_prim_bindreaders(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, original in WINDOWS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected primitive view-retirement window at ELF {elf:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    code, patches = bytearray(), []
    for elf, original in WINDOWS:
        base = scene_code_rva + len(scene_code) + len(code)
        code.extend(retire_thunk(base, elf, iat, original))
        patches.append((_pe(elf), original, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
