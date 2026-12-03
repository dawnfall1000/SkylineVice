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


import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _move

_SYMBOLS = {key: f"skylinevice_hair_key_{key}".encode()
            for key in ("create", "map", "close", "guard")}
EXPORTS = tuple(_SYMBOLS.values())

CREATE = (0x08B893FD, 0x08B89432)
MAP = (0x0626E7E1, 0x0626E8AC, 0x0626E977)
COPY = (0x06F6A04E, 0x06F6A05D, 0x06F6A06C)
RELEASE = (0x064DEBBC, 0x064DEBD8, 0x064DEC1C, 0x064DEC38, 0x064DEC7C, 0x064DEC98)
CLOSE = 0x06288274
_CLOSE_BYTES = "4889051de23e08488905aee13e0848890577e23e08"


def _call_bytes(site, target):
    return (b"\xe8" + struct.pack("<i", target - site - 5)).hex()


# Byte witnesses for stock state left outside the patch windows: parent
# return PCs, desc/heap flag marshalling, original root writes and TLS skip,
# mapper mode/cache and boolean branch, stock closes and post-copy root read.
WITNESSES = (
    (0x08B89613, "e858fdffff"), (0x08B89629, "e842fdffff"), (0x08B8963F, "e82cfdffff"),
    (0x08B8939D, "31ffba0100000031c941b8080100004531c94c89e6"),
    (0x08B893F9, "ff334155"),
    (0x08B89402, "4883c410488903c5f857c031ff4c89e6ba0200000031c941b80001000041b901000000488b4308c4c178114500504155"),
    (0x08B89437, "4883c41048894308"),
    (0x08B89465, "4883f8ff0f84ac000000"),
    (0x08B89506, "8b0481c1e003894360"),
    (0x0626E7DA, "c605f37c400802"), (0x0626E7E6, "84c07407"),
    (0x0626E8A5, "c605c07b400802"), (0x0626E8B1, "84c07407"),
    (0x0626E970, "c605c57b400802"), (0x0626E97C, "84c07407"),
    (0x06288272, "31c0"), (0x06288289, "803d7014510800"),
    (0x06F6A071, "488b0508c47007488b4028"),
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
    elif key == "close":
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
    else:
        t.emit("85c0")
        t.rel("0f85", "reject")
    if key != "guard":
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
    for sites, key, target in ((CREATE, "create", 0x01BCBCD0),
                              (MAP, "map", 0x0133D230),
                              (COPY, "guard", 0x0026A660),
                              (RELEASE, "guard", 0x00C87990))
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
