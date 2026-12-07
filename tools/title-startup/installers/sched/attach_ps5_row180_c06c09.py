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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = ()
ENTRY = sym("CreateRetailColorTargetBacking")
ENTRY_STOCK = bytes.fromhex("554889e54157")
# (ELF VA of the call, family)
CALLS = (
    (sym("Row180C06c09CallsSite2"), "C09"), (sym("Row180C06c09CallsSite3"), "C09"), (sym("Row180C06c09CallsSite4"), "C09"), (sym("Row180C06c09CallsSite5"), "C09"),
    (sym("Row180C06c09CallsSite6"), "C09"), (sym("Row180C06c09CallsSite7"), "C09"), (sym("Row180C06c09CallsSite8"), "C06"), (sym("Row180C06c09CallsSite9"), "C06"),
    (sym("Row180C06c09CallsSite10"), "C06"), (sym("Row180C06c09CallsSite11"), "C06"), (sym("Row180C06c09CallsSite12"), "C06"), (sym("Row180C06c09CallsSite13"), "C06"),
    (sym("Row180C06c09CallsSite14"), "C06"), (sym("Row180C06c09CallsSite15"), "C06"), (sym("Row180C06c09CallsSite16"), "C06"), (sym("Row180C06c09CallsSite17"), "C06"),
    (sym("Row180C06c09CallsSite18"), "C06"), (sym("Row180C06c09CallsSite19"), "C06"), (sym("Row180C06c09CallsSite20"), "C06"), (sym("Row180C06c09CallsSite21"), "C06"),
    (sym("Row180C06c09CallsSite22"), "C07"), (sym("Row180C06c09CallsSite23"), "C07"), (sym("Row180C06c09CallsSite24"), "C07"), (sym("Row180C06c09CallsSite25"), "C07"),
    (sym("Row180C06c09CallsSite26"), "C07"), (sym("Row180C06c09CallsSite27"), "C07"), (sym("Row180C06c09CallsSite28"), "C07"), (sym("Row180C06c09CallsSite29"), "C07"),
    (sym("Row180C06c09CallsSite30"), "C07"), (sym("Row180C06c09CallsSite31"), "C07"), (sym("Row180C06c09CallsSite32"), "C07"), (sym("Row180C06c09CallsSite33"), "C07"),
    (sym("Row180C06c09CallsSite34"), "C07"), (sym("Row180C06c09CallsSite35"), "C07"), (sym("Row180C06c09CallsSite36"), "C07"), (sym("Row180C06c09CallsSite37"), "C07"),
    (sym("Row180C06c09CallsSite38"), "C07"), (sym("Row180C06c09CallsSite39"), "C07"), (sym("Row180C06c09CallsSite40"), "C07"), (sym("Row180C06c09CallsSite41"), "C07"),
    (sym("Row180C06c09CallsSite42"), "C07"), (sym("Row180C06c09CallsSite43"), "C07"), (sym("Row180C06c09CallsSite44"), "C07"), (sym("Row180C06c09CallsSite45"), "C08"),
    (sym("Row180C06c09CallsSite46"), "C08"), (sym("Row180C06c09CallsSite47"), "C08"), (sym("Row180C06c09CallsSite48"), "C08"), (sym("Row180C06c09CallsSite49"), "C08"),
    (sym("Row180C06c09CallsSite50"), "C08"), (sym("Row180C06c09CallsSite51"), "C08"), (sym("Row180C06c09CallsSite52"), "C08"), (sym("Row180C06c09CallsSite53"), "C08"),
    (sym("Row180C06c09CallsSite54"), "C08"), (sym("Row180C08LanesAnchorsAnchor10"), "C08"), (sym("Row180C06c09CallsSite56"), "C08"), (sym("Row180C06c09CallsSite57"), "C08"),
    (sym("Row180C06c09CallsSite58"), "C08"), (sym("Row180C06c09CallsSite59"), "C08"),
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
