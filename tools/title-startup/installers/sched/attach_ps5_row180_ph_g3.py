"""Row-180 G3: indirect-lighting banks (C06 04248F00, C07 062FEDB0, C08 063263F0,
C09 041EA650) and the c10() temporal backing.

Cut rework phase 2: no producer, alias, retirement or reader-fence cut is left.
Every typed-grid root (025D58D0), raw alias (0135DB40) and the c10() structured
backing (014C9990) is created by stock code through the shared primitive owners,
and stock stores the real records in the bank cells. What remains are the three
selected-GPU-operation fences of attach_ps5_row180_c07c08.READERS (C07 06304FCF,
C08 0632F886, C09 0633D9DE): they read a bank cell in front of unlowered console
work and stop by name when the record has a native resource (phase 3).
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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_c07c08 import EXPORT as BANK_READER, GATES, READERS, emit_readers

EXPORTS = (BANK_READER,)

WINDOWS = {**{site: row[0] for site, row in READERS.items()}, **GATES}


def install_row180_ph_g3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for va, hex_bytes in WINDOWS.items():
        expected = bytes.fromhex(hex_bytes)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"G3 original-byte mismatch at ELF {va:08X}")

    iats = {"bank_reader": export_iat_rva(BANK_READER)}
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def begin(va, original):
        addr = base + len(fragment)
        patches.append((_pe(va), original, addr, b"\xe9"))
        return _Thunk(addr, _pe(va), original, iats)

    emit_readers(begin, fragment)
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
