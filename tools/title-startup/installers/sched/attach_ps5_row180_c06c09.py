"""C06-C09 callers of the texfamily creator ``01BC6540``: byte-checked registry, no patch.

ELF VAs; PE RVA = VA + 0x10000. The 58 stock ``call 01BC6540`` sites live in the four row-180
builders (C06 ``04248F00``, C07 ``062FEDB0``, C08 ``063263F0``, C09 ``041EA650``). Admission is
decided in Rust (``startup_row180_c06c09.rs``: ``admits(return word)``), consulted by
``startup_prim_texfamily::caller_admitted``. This installer emits **no** thunk and **no** patch
(``EXPORTS`` is empty): it only proves that every site is still the stock ``e8 rel32`` to
``01BC6540`` and that the texfamily entry is either stock or its own 6-byte detour, so the
return words in the Rust table are the ones the owner will see. Order independent.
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

from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = ()
ENTRY = 0x01BC6540
ENTRY_STOCK = bytes.fromhex("554889e54157")
# (ELF VA of the call, family)
CALLS = (
    (0x041EA7E7, "C09"), (0x041EA8A8, "C09"), (0x041EABA5, "C09"), (0x041EAC45, "C09"),
    (0x041EACE5, "C09"), (0x041EB0BD, "C09"), (0x0424912C, "C06"), (0x042492A0, "C06"),
    (0x042493EF, "C06"), (0x04249554, "C06"), (0x042496BE, "C06"), (0x04249A93, "C06"),
    (0x04249B91, "C06"), (0x04249ECC, "C06"), (0x04249FC8, "C06"), (0x0424A239, "C06"),
    (0x0424A337, "C06"), (0x0424A827, "C06"), (0x0424A92B, "C06"), (0x0424AB2D, "C06"),
    (0x062FF198, "C07"), (0x062FF299, "C07"), (0x062FF367, "C07"), (0x062FF92B, "C07"),
    (0x062FFA38, "C07"), (0x062FFCD5, "C07"), (0x062FFFA7, "C07"), (0x063001F0, "C07"),
    (0x06300328, "C07"), (0x06300460, "C07"), (0x0630055D, "C07"), (0x0630064D, "C07"),
    (0x06300961, "C07"), (0x06300AD1, "C07"), (0x06300C4F, "C07"), (0x06300D28, "C07"),
    (0x06300DFD, "C07"), (0x06300F9C, "C07"), (0x063012A6, "C07"), (0x063018A8, "C07"),
    (0x063019B8, "C07"), (0x06301A81, "C07"), (0x06301B4A, "C07"), (0x06327028, "C08"),
    (0x06327145, "C08"), (0x0632724D, "C08"), (0x0632749A, "C08"), (0x0632761E, "C08"),
    (0x06327FEC, "C08"), (0x063280C1, "C08"), (0x0632820B, "C08"), (0x0632851E, "C08"),
    (0x0632882A, "C08"), (0x0632894D, "C08"), (0x06328ECA, "C08"), (0x06329016, "C08"),
    (0x063290F4, "C08"), (0x063291C8, "C08"),
)


def check_call(read, va):
    raw = read(_pe(va), 5)
    if raw[0] != 0xE8 or struct.unpack_from("<i", raw, 1)[0] + va + 5 != ENTRY:
        raise ValueError(f"C06-C09 caller at ELF {va:#010x} is not a stock call to {ENTRY:#010x}: {raw.hex()}")


def install_row180_c06c09(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Verify the 58 call sites and the shared entry; patch nothing."""
    entry = read_instructions(_pe(ENTRY), 6)
    if entry != ENTRY_STOCK and not (entry[0] == 0xE9 and entry[5] == 0x90):
        raise ValueError(f"Unexpected 01BC6540 entry bytes: {entry.hex()}")
    for va, _ in CALLS:
        check_call(read_instructions, va)
