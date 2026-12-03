"""Install the checked retail indirect-lighting selectors and startup buffers."""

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


import hashlib
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SELECT = b"skylinevice_prepare_indirect_lighting_selectors"
_PREPARE = b"skylinevice_prepare_indirect_lighting_resource"
_GUARD = b"skylinevice_guard_indirect_lighting_resource"
_RETIRE = b"skylinevice_retire_indirect_lighting_resource"
EXPORTS = (_SELECT, _PREPARE, _GUARD, _RETIRE)

_SELECTORS = (
    (0x02998362, 0x029983A7, "4889e04c8d7318", "b40995b04d2b9b224cf154ee4953a880db6845479b37e13d05edfe1337af35be"),
    (0x062FE681, 0x062FE6EA, "4889e04c8d4318c5f857c0", "9f18e24dbf658f8443d2011b17ea433689ab3773fa47acf22a1d2e56371496ee"),
    (0x0632554D, 0x063255E2, "4889e04c8d4360c5f857c0", "64eee7bfc8e2c0a179fd6619dd44851cc0cd2e37e407dbd415fe6f3fb382516f"),
)

_FACTORIES = (
    (0x029983F2, 0x02C1F370),
    (0x062FE732, 0x02C1F370),
    (0x0632562A, 0x02C1F370),
    (0x0299844A, 0x014C9990),
)

_RETIREMENTS = (
    (0x0630E985, 0x0330C590),
    (0x06301DF5, 0x0330C590),
    (0x063296D5, 0x0330C590),
    (0x0630E9B3, 0x00C95770),
)

# RIP uses in stock binding caches, resource-transition and upload setup.
# Retain the engine ranges for a native recorder with acquire() and the frame lease.
_ROOT_READS = (
    (0x0B3F2D08, (
        0x0315D3AB, 0x0315D3DB, 0x0315D44F, 0x036A2880, 0x036A8DD4,
        0x036A9801, 0x036AD8AA, 0x036AE7AE, 0x036AF1E3, 0x036AF827,
        0x06313892, 0x06314547, 0x063183D5, 0x063196F4, 0x0631A53C,
        0x0631DBF6, 0x0631E787, 0x06321F3B,
    )),
    (0x0B3F0440, (
        0x036A3399, 0x06304D45, 0x06304DA8, 0x06304E1A, 0x0630534F,
        0x06308CF7, 0x0630C78A, 0x0630D244,
    )),
    (0x0B3F4668, (
        0x0092AFB9, 0x0092D777, 0x0632D1D8, 0x0632D23E, 0x0632D2B0, 0x06338C3C,
    )),
    (0x0B3F2D50, (0x00928FF0, 0x0092DAEE, 0x036A0F4D, 0x036A0F91, 0x036A1389)),
)


def _call_bytes(site, target):
    return b"\xe8" + struct.pack("<i", target - site - 5)


def install_indirect_lighting(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_bytes):
    iats = {
        "select": export_iat_rva(_SELECT),
        "prepare": export_iat_rva(_PREPARE),
        "guard": export_iat_rva(_GUARD),
        "retire": export_iat_rva(_RETIRE),
    }
    fragment, patches = bytearray(), []

    def checked(site, original):
        if read_bytes(_pe(site), len(original)) != original:
            raise ValueError(f"Unexpected indirect lighting bytes at ELF {site:#x}")

    def begin(site, original):
        checked(site, original)
        addr = scene_code_rva + len(scene_code) + len(fragment)
        patches.append((_pe(site), original.hex(), addr))
        return _Thunk(addr, _pe(site), original.hex(), iats)

    def indexed(thunk, index):
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        thunk.image()

    for site, rejoin, live, digest in _SELECTORS:
        original_span = read_bytes(_pe(site), rejoin - site)
        if hashlib.sha256(original_span).hexdigest() != digest:
            raise ValueError(f"Indirect lighting selector span changed at ELF {site:#x}")
        thunk = begin(site, _call_bytes(site, 0x03948FC0))
        thunk.emit("4889fe")  # RSI = title-selected RDI.
        thunk.image()
        thunk.call("select")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        thunk.emit("83f801")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.emit(live)
        thunk.resume(rejoin)
        thunk.at("stock")
        thunk.restore()
        thunk.rel("e8", _pe(0x03948FC0))
        thunk.resume()
        fragment.extend(thunk.finish())

    for index, (site, stock) in enumerate(_FACTORIES):
        thunk = begin(site, _call_bytes(site, stock))
        thunk.emit("488b942400020000")  # RDX = saved call registers.
        indexed(thunk, index)
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        thunk.emit("83f801")
        thunk.rel("0f84", "ready")
        thunk.emit("83f803")
        thunk.rel("0f85", "reject")
        thunk.emit("31c0")
        thunk.rel("e9", "result")
        thunk.at("ready")
        # Embedded constructors return bool. The heap slot is sidecar-owned;
        # keep its original pointer empty and trap any unsupported stock use.
        thunk.emit("31c0" if index == 3 else "b801000000")
        thunk.at("result")
        thunk.keep_result()
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        thunk.rel("e8", _pe(stock))
        thunk.resume()
        fragment.extend(thunk.finish())

    for index, (site, stock) in enumerate(_RETIREMENTS):
        thunk = begin(site, _call_bytes(site, stock))
        indexed(thunk, index)
        thunk.call("retire")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        thunk.emit("83f801")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        thunk.rel("e8", _pe(stock))
        thunk.resume()
        fragment.extend(thunk.finish())

    for index, (root, sites) in enumerate(_ROOT_READS):
        for site in sites:
            original = read_bytes(_pe(site), 7)
            operation = 0x8B if index == 3 else 0x8D
            if (len(original) != 7 or not 0x48 <= original[0] <= 0x4F
                    or original[1] != operation or original[2] & 0xC7 != 5
                    or site + 7 + struct.unpack_from("<i", original, 3)[0] != root):
                raise ValueError(f"Unexpected indirect lighting root use at ELF {site:#x}")
            thunk = begin(site, original)
            indexed(thunk, index)
            thunk.call("guard")
            thunk.emit("85c0")
            thunk.rel("0f85", "reject")
            thunk.restore()
            thunk.replay(3, 7)
            fragment.extend(thunk.finish())

    for site, original, addr in patches:
        app_retarget(site, original, addr, b"\xe9")
    scene_code.extend(fragment)
