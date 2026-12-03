"""Install the checked row-180 UINT16 bank producers and first-use guards."""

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

_PREPARE = b"skylinevice_prepare_row180_stride_two"
_CHECK = b"skylinevice_check_row180_stride_two"
_RETIRE = b"skylinevice_retire_row180_stride_two"
EXPORTS = (_PREPARE, _CHECK, _RETIRE)

_PRODUCERS = (
    (0x025D43D0, "e8fb140000", "4883c420", True),
    (0x025D43FA, "e84197d8fe", "48894370", True),
    (0x025D3EC0, "e83b7f0000", "488b155c16ee0b", False),
    (0x025D3ED9, "e8227f0000", "498b4500", False),
)

_RETIREMENT = (
    (0x064DFC88, "4c8b350958fd07", 0, False),
    (0x064DFCDB, "488b3dae57fd07", 0, True),
    (0x064DFD30, "4c8b35f157fd07", 1, False),
    (0x064DFD83, "488b3d9657fd07", 1, True),
)


def install_row180_stride_two(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_bytes):
    base = scene_code_rva + len(scene_code)
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "check": export_iat_rva(_CHECK),
        "retire": export_iat_rva(_RETIRE),
    }
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected row 180 stride-two bytes at ELF {site:#x}")

    def begin(site, original):
        check(site, original)
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        return _Thunk(addr, _pe(site), original, iats)

    check(0x064D3DA7, "e8440010fc")
    check(0x025D3E2F, "e8cc000000")
    check(0x025D3E40, "e8bb000000")
    check(0x0135E038, "cd41e933fbffff")
    for site, original, rejoin, factory in _PRODUCERS:
        check(site + 5, rejoin)
        thunk = begin(site, original)
        thunk.emit("4989d8" if factory else "4531c0")  # R8 is shell at the factory.
        thunk.emit("488b9424000200004889e9")  # Saved args in RDX, original RBP in RCX.
        thunk.emit(b"\xbe" + struct.pack("<I", site))
        thunk.image()
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        if site == 0x025D43FA:
            thunk.emit("83f804")
            thunk.rel("0f84", "stock")
        thunk.emit("83f801")
        thunk.rel("0f84", "native")
        if site == 0x025D43D0:
            thunk.emit("83f803")
            thunk.rel("0f84", "native")
        thunk.rel("e9", "reject")
        thunk.at("native")
        if factory:
            thunk.emit("31c0")
            thunk.keep_result()
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        thunk.replay(1, 5)
        fragment.extend(thunk.finish())

    for site, original, index, root in _RETIREMENT:
        thunk = begin(site, original)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        thunk.emit(b"\xba" + struct.pack("<I", root))
        thunk.image()
        thunk.call("retire")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    for site, original, owner in (
        (0x025DC340, "837f40000f840d010000", "4889fe"),
        (0x025DBE00, "554889e541574156", "4889f6"),
    ):
        thunk = begin(site, original)
        thunk.emit(owner)  # Original RDI is the reservation shell; RSI is the alias cache.
        thunk.emit(b"\xba" + struct.pack("<I", site))
        thunk.image()
        thunk.call("check")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        if site == 0x025DC340:
            thunk.emit("837f4000")
            thunk.rel("0f84", _pe(0x025DC457))
            thunk.resume()
        else:
            thunk.replay()
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
