"""Retail row 180 hair key banks only (not the two global buffer/view pairs)."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _move

_SYMBOLS = {key: f"skylinevice_hair_key_{key}".encode()
            for key in ("create", "map", "close", "guard")}
EXPORTS = tuple(_SYMBOLS.values())

CREATE = (sym("Row180HairKeyBanksCreateSite2"), sym("Row180HairKeyBanksCreateSite3"))
MAP = (sym("Row180HairKeyBanksMapSite4"), sym("Row180HairKeyBanksMapSite5"), sym("Row180HairKeyBanksMapSite6"))
COPY = (sym("Row180HairKeyBanksCopySite7"), sym("Row180HairKeyBanksCopySite8"), sym("Row180HairKeyBanksCopySite9"))
RELEASE = (sym("Row180HairKeyBanksReleaseSite10"), sym("Row180HairKeyBanksReleaseSite11"), sym("Row180HairKeyBanksReleaseSite12"), sym("Row180HairKeyBanksReleaseSite13"), sym("Row180HairKeyBanksReleaseSite14"), sym("Row180HairKeyBanksReleaseSite15"))
CLOSE = sym("Row180HairKeyBanksClose")
_CLOSE_BYTES = "4889051de23e08488905aee13e0848890577e23e08"


def _call_bytes(site, target):
    return (b"\xe8" + struct.pack("<i", target - site - 5)).hex()


# Byte witnesses for stock state left outside the patch windows: parent
# return PCs, desc/heap flag marshalling, original root writes and TLS skip,
# mapper mode/cache and boolean branch, stock closes and post-copy root read.
WITNESSES = (
    (sym("Row180HairKeyBanksWitnessesAnchor16"), "e858fdffff"), (sym("Row180HairKeyBanksWitnessesAnchor17"), "e842fdffff"), (sym("Row180HairKeyBanksWitnessesAnchor18"), "e82cfdffff"),
    (sym("Row180HairKeyBanksWitnessesAnchor19"), "31ffba0100000031c941b8080100004531c94c89e6"),
    (sym("Row180HairKeyBanksWitnessesAnchor20"), "ff334155"),
    (sym("Row180HairKeyBanksWitnessesAnchor21"), "4883c410488903c5f857c031ff4c89e6ba0200000031c941b80001000041b901000000488b4308c4c178114500504155"),
    (sym("Row180HairKeyBanksWitnessesAnchor22"), "4883c41048894308"),
    (sym("Row180HairKeyBanksWitnessesAnchor23"), "4883f8ff0f84ac000000"),
    (sym("Row180HairKeyBanksWitnessesAnchor24"), "8b0481c1e003894360"),
    (sym("Row180HairKeyBanksWitnessesAnchor25"), "c605f37c400802"), (sym("Row180HairKeyBanksWitnessesAnchor26"), "84c07407"),
    (sym("Row180HairKeyBanksWitnessesAnchor27"), "c605c07b400802"), (sym("Row180HairKeyBanksWitnessesAnchor28"), "84c07407"),
    (sym("Row180HairKeyBanksWitnessesAnchor29"), "c605c57b400802"), (sym("Row180HairKeyBanksWitnessesAnchor30"), "84c07407"),
    (sym("Row180HairKeyBanksWitnessesAnchor31"), "31c0"), (sym("Row180HairKeyBanksWitnessesAnchor32"), "803d7014510800"),
    (sym("Row180HairKeyBanksWitnessesAnchor33"), "488b0508c47007488b4028"),
)


def _stock_call(t, target):
    # The patch entered with JMP, not CALL. Recreate the original return
    # address without changing the original RAX, flags, or stack arguments.
    t.emit("50")
    t.rel("488d05", t.site + 5)
    t.emit("48870424")
    t.rel("e9", _pe(target))


def _setup(t, key):
    if key == "create":
        t.emit(_move("rdx", "rbx"))         # owner in stock RBX
        t.emit("488b4d08")                 # original 08B89370 return PC
        t.emit(_move("r8", "rsi"))           # descriptor
        # Saved spill pointer = incoming RSP - 0xD0; second stack
        # argument is at incoming RSP+8 (entered by JMP).
        t.emit("4c8b9c24000200004d8b8bd8000000")
    elif key != "close":
        t.emit(_move("rdx", "rdi"))         # mapper output or guarded operand
    t.image()
    t.emit(b"\xbe" + struct.pack("<I", t.site - _pe(0)))
    t.call(key)


def _route(t, key, stock_target):
    _setup(t, key)
    # Only the three full-bank copies have a native completion route. A
    # nonzero result from a release guard still refuses the legacy teardown.
    copy = key == "guard" and t.site - _pe(0) in COPY
    if key == "create":
        t.emit("4883f801")
        t.rel("0f84", "stock")
        t.emit("4883f802")
        t.rel("0f84", "reject")
        t.keep_result()
    elif key == "map":
        t.emit("83f803")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.keep_result(low_byte=True)
    elif key == "close" or copy:
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
    else:
        t.emit("85c0")
        t.rel("0f85", "reject")
    if key != "guard" or copy:
        t.restore()
        t.resume()
    t.at("stock")
    t.restore()
    if key != "close":
        _stock_call(t, stock_target)
    else:
        for i in range(0, len(t.original), 7):
            disp, = struct.unpack_from("<i", t.original, i + 3)
            t.rel("488905", t.site + i + 7 + disp)
        t.resume()


SPECS = tuple(
    (site, _call_bytes(site, target), key, target)
    for sites, key, target in ((CREATE, "create", sym("CreateRetailTextureBacking")),
                              (MAP, "map", sym("UiTextureMapTarget")),
                              (COPY, "guard", sym("Row180HairKeyBanksSpecsSite36")),
                              (RELEASE, "guard", sym("Row180HairKeyBanksSpecsSite37")))
    for site in sites
) + ((CLOSE, _CLOSE_BYTES, "close", None),)


def install_row180_hair_key_banks(scene_code, scene_code_rva, export_iat_rva,
                                   app_retarget, read_bytes):
    """Check every original window before appending or mutating any patch."""
    for site, hexbytes in (*WITNESSES, *((s, b) for s, b, _, _ in SPECS)):
        expected = bytes.fromhex(hexbytes)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected hair key-bank instructions at PE {_pe(site):#x}")
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    base = scene_code_rva + len(scene_code)
    fragment = bytearray()
    patches = []
    for site, stock, key, target in SPECS:
        address = base + len(fragment)
        thunk = _Thunk(address, _pe(site), stock, iats)
        _route(thunk, key, target)
        fragment.extend(thunk.finish())
        patches.append((_pe(site), stock, address, b"\xe9"))
    for args in patches:
        app_retarget(*args)
    scene_code.extend(fragment)
