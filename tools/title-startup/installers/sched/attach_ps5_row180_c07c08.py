"""Checked G3 reader seams for the C07/C08/C09 indirect-lighting banks.

The G3 installer calls emit_readers; this module owns no producers.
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

EXPORT = b"skylinevice_row180_g3_bank_reader"

# ELF site -> (original span, exact bank cell, mode, native count destination).
# Mode 0: element-count metadata; 1: selected GPU operation (unlowered);
# 2: teardown (family selected by the cell's producer bank).
# The count windows have one RIP load followed only by register setup and
# mov r32,[rax+8]. RAX is dead past that load; the guest pointer never escapes.
READERS = {
    sym("Row180C07c08ReadersSite2"): ("488b0534f4d307ba0140000031c94531c08b7008", sym("Row180C07c08ReadersGlobal23"), 0, "esi"),
    sym("Row180C07c08ReadersSite3"): ("488b058c9d0e05498bb9680c00004d8b81700c00008b7008", sym("Row180C07c08ReadersGlobal24"), 0, "esi"),
    sym("Row180C07c08ReadersSite4"): ("488b052b830e054889dfba01000000b9010000008b7008", sym("Row180C07c08ReadersGlobal25"), 0, "esi"),
    sym("Row180C07c08ReadersSite5"): ("488b054c820e05498bb9680c00004d8b81700c00008b7008", sym("Row180C07c08ReadersGlobal24"), 0, "esi"),
    sym("Row180C07c08ReadersSite6"): ("488b05c2470c05498bb0680c0000498bb8700c0000448b7808", sym("Row180C07c08ReadersGlobal27"), 0, "r15d"),
    sym("Row180C07c08ReadersSite7"): ("488b05252a0c054889dfba01000000b9010000008b7008", sym("Row180C07c08ReadersGlobal28"), 0, "esi"),
    sym("Row180C07c08ReadersSite8"): ("488b0576290c05498bb0680c0000498bb8700c0000448b7808", sym("Row180C07c08ReadersGlobal27"), 0, "r15d"),
    # C07: enabled pass (06304072/7F), always dispatches 1x1x1 at 0630506E.
    sym("Row180C07c08ReadersSite9"): ("488b0532b40e05", sym("Row180C07c08ReadersGlobal30"), 1, None),
    # C08: R12B selected variant at 0632F87D/80; before descriptor lookup.
    sym("Row180C07c08ReadersSite10"): ("488b05b3470c05", sym("Row180C07c08ReadersGlobal31"), 1, None),
    # C09: a selected 16-byte-record pass; follows 0197A7F0 resource setup,
    # 0006B7D0 consumes the root and record offset immediately after the load.
    sym("Row180C07c08ReadersSite11"): ("488b35d3790b05", sym("g_weatheringIndirectArgsObject"), 1, None),
    # Original family teardown after unrelated embedded-resource retirements.
    sym("Row180C07c08ReadersSite12"): ("488b1db7e20e05", sym("Row180C07c08ReadersGlobal33"), 2, None),
    sym("Row180C07c08ReadersSite13"): ("4c8d3dd8a70c05", sym("Row180C07c08ReadersGlobal34"), 2, None),
    sym("Row180C07c08ReadersSite14"): ("488b1daaab0b05", sym("g_weatheringIndirectArgsObject"), 2, None),
}


# Check the stock branches and dispatch/bind anchors as well as replaced bytes.
GATES = {
    sym("Row180C07c08GatesSite15"): "803d93bd0e05010f853e100000803d3abe0e05010f8531100000",
    sym("Row180C07c08GatesSite16"): "4889dfbe01000000ba01000000b901000000c6832421010001e80dbb61fa",
    sym("Row180C07c08GatesSite17"): "4584e40f8406030000",
    sym("Row180C07c08GatesSite18"): "e83e105ffa",
    sym("Row180C07c08GatesSite19"): "e812ce63fb",
    sym("DrawWeatheringVariantIndirect"): "e8dcddd2f9",
}


def emit_readers(begin, fragment):
    for site, (original, cell, mode, dest) in READERS.items():
        t = begin(site, original)
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.emit(b"\xba" + struct.pack("<I", cell))
        t.emit(b"\xb9" + struct.pack("<I", mode))
        t.image()
        t.call("bank_reader")
        t.emit("83f801")
        t.rel("0f84", "reject")
        if dest:
            t.rel("0f82", "stock")
            t.emit("83f802")
            t.rel("0f85", "reject")
            # Packed result = count in high 32 bits. Restore guest flags
            # from _SAVE after extracting it, then do original CPU setup.
            t.emit("48c1e820")
            t.keep_result()
            t.restore()
            suffix = {"esi": "8b7008", "r15d": "448b7808"}[dest]
            assert original.endswith(suffix)
            t.emit(original[14:-len(suffix)])
            t.emit({"esi": "89c6", "r15d": "4189c7"}[dest])
            t.resume()
            t.at("stock")
        else:
            t.rel("0f87", "reject")
        t.restore()
        t.replay(3, 7)
        fragment.extend(t.finish())


# ---------------------------------------------------------------------------
# C09 sampled binding (0633CB02), a separate installer because it needs its own export.
# ---------------------------------------------------------------------------
EXPORT_C09 = b"skylinevice_row180_c09_bind"
EXPORTS_C09 = (EXPORT_C09,)
C09_BIND = (sym("Row180C07c08C09BindAnchor21"), "488b05c7880b05", sym("Row180C07c08C09BindGlobal22"))
C09_BIND_REJOIN = sym("Row180C07c08C09BindRejoin")
# Anchors: the null-tolerant root test just above, the `[cell]+28h` load that follows, the slot-table
# store that the native arm rejoins at 0633CB6E (word slot id at 0B3F53E2, descriptor compare/store,
# dirty bit, 0092E0D0) and the fall-through after it.
C09_ANCHORS = (
    (sym("Row180C07c08C09AnchorsAnchor36"), "0fb70d86f14708" "4885d2" "7433"),
    (sym("Row180C07c08C09AnchorsAnchor37"), "488b4028"),
    (sym("Row180C07c08C09BindRejoin"), "0fb70d6d880b05" "4885c9" "743c" "4189ce" "41c1ee02" "4a3944f340"),
    (sym("Row180C07c08C09AnchorsAnchor39"), "4a8944f340" "80e103" "b801000000" "4889df" "4c89f6" "31d2"),
    (sym("Row180C07c08C09AnchorsAnchor40"), "e825155ffa" "6642c78473006200000000"),
)


def install_row180_c09_bind(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes,
                            *, enable=True):
    """Native-owned `0B3F53D0`: null descriptor plus the selection record, then the stock slot update.

    Status (EAX): 0 stock replay of the exact load, 1 native (RAX = 0, rejoin 0633CB6E, skipping the
    console bookkeeping and the `[cell]+28h` read), anything else a focused UD2.
    """
    from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

    if not enable:
        return 0
    site, original, cell = C09_BIND
    for va, hex_bytes in C09_ANCHORS + ((site, original),):
        expected = bytes.fromhex(hex_bytes)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 C09 bind bytes at ELF {va:08X}")
    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(site), original, {"bind": export_iat_rva(EXPORT_C09)})
    t.emit(b"\xbe" + struct.pack("<I", site))
    t.emit(b"\xba" + struct.pack("<I", cell))
    t.image()
    t.call("bind")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f84", "native")
    t.restore()
    t.replay(3, 7)
    t.at("native")
    t.restore()
    t.emit("31c0")  # rax = null descriptor; the stock compare/store then unbinds the slot
    t.resume(C09_BIND_REJOIN)
    app_retarget(_pe(site), original, base, b"\xe9")
    scene_code.extend(t.finish())
    return 1
