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


from installers.symbols import sym
import hashlib
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SELECT = b"skylinevice_prepare_indirect_lighting_selectors"
_GUARD = b"skylinevice_guard_indirect_lighting_resource"
# Cut rework phase 2: the four startup buffers (02C1F370 x3, 014C9990) and their
# retirements (0330C590 x3, 00C95770) run stock. The shared prim_misc owner creates
# the native halves keyed by the engine objects.
EXPORTS = (_SELECT, _GUARD)

_SELECTORS = (
    (sym("IndirectLightingSelectorsSite1"), sym("IndirectLightingSelectorsSite2"), "4889e04c8d7318", "b40995b04d2b9b224cf154ee4953a880db6845479b37e13d05edfe1337af35be"),
    (sym("IndirectLightingSelectorsSite3"), sym("IndirectLightingSelectorsSite4"), "4889e04c8d4318c5f857c0", "9f18e24dbf658f8443d2011b17ea433689ab3773fa47acf22a1d2e56371496ee"),
    (sym("IndirectLightingSelectorsSite5"), sym("IndirectLightingSelectorsSite6"), "4889e04c8d4360c5f857c0", "64eee7bfc8e2c0a179fd6619dd44851cc0cd2e37e407dbd415fe6f3fb382516f"),
)

# RIP uses in stock binding caches, resource-transition and upload setup.
# Phase 2: these stay as reader fences (recipe class 4: the stock continuation reaches the
# thread render context or an AGC import) and refuse only while the engine object at the
# root has a native buffer in the shared registries. Not fenced (no render-context or AGC
# reach found): 00928FF0, 0092AFB9, 0630C78A, 06314547, 063183D5, 0631A53C, 0631DBF6,
# 0631E787, 0632D2B0.
_ROOT_READS = (
    (sym("IndirectLightingRootReadsGlobal23"), (
        sym("IndirectLightingRootReadsSite27"), sym("IndirectLightingRootReadsSite28"), sym("IndirectLightingRootReadsSite29"), sym("IndirectLightingRootReadsSite30"), sym("IndirectLightingRootReadsSite31"),
        sym("IndirectLightingRootReadsSite32"), sym("IndirectLightingRootReadsSite33"), sym("IndirectLightingRootReadsSite34"), sym("IndirectLightingRootReadsSite35"), sym("IndirectLightingRootReadsSite36"),
        sym("IndirectLightingRootReadsSite37"), sym("IndirectLightingRootReadsSite40"), sym("IndirectLightingRootReadsSite44"),
    )),
    (sym("IndirectLightingRootReadsGlobal24"), (
        sym("IndirectLightingRootReadsSite45"), sym("IndirectLightingRootReadsSite46"), sym("IndirectLightingRootReadsSite47"), sym("IndirectLightingRootReadsSite48"), sym("IndirectLightingRootReadsSite49"),
        sym("IndirectLightingRootReadsSite50"), sym("IndirectLightingRootReadsSite52"),
    )),
    (sym("IndirectLightingRootReadsGlobal25"), (
        sym("IndirectLightingRootReadsSite54"), sym("IndirectLightingRootReadsSite55"), sym("IndirectLightingRootReadsSite56"), sym("IndirectLightingRootReadsSite58"),
    )),
    (sym("IndirectLightingRootReadsGlobal26"), (sym("IndirectLightingRootReadsSite60"), sym("IndirectLightingRootReadsSite61"), sym("IndirectLightingRootReadsSite62"), sym("IndirectLightingRootReadsSite63"))),
)



def _call_bytes(site, target):
    return b"\xe8" + struct.pack("<i", target - site - 5)


def install_indirect_lighting(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_bytes):
    iats = {"select": export_iat_rva(_SELECT), "guard": export_iat_rva(_GUARD)}
    fragment, patches = bytearray(), []

    def checked(site, original):
        if read_bytes(_pe(site), len(original)) != original:
            raise ValueError(f"Unexpected indirect lighting bytes at ELF {site:#x}")

    def begin(site, original):
        checked(site, original)
        addr = scene_code_rva + len(scene_code) + len(fragment)
        patches.append((_pe(site), original.hex(), addr))
        return _Thunk(addr, _pe(site), original.hex(), iats)

    for site, rejoin, live, digest in _SELECTORS:
        original_span = read_bytes(_pe(site), rejoin - site)
        if hashlib.sha256(original_span).hexdigest() != digest:
            raise ValueError(f"Indirect lighting selector span changed at ELF {site:#x}")
        thunk = begin(site, _call_bytes(site, sym("RequireRetailRegisteredShaderEffect")))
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
        thunk.rel("e8", _pe(sym("RequireRetailRegisteredShaderEffect")))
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
            thunk.emit(b"\xbe" + struct.pack("<I", index))
            thunk.image()
            thunk.call("guard")
            thunk.emit("85c0")
            thunk.rel("0f85", "reject")
            thunk.restore()
            thunk.replay(3, 7)
            fragment.extend(thunk.finish())

    for site, original, addr in patches:
        app_retarget(site, original, addr, b"\xe9")
    scene_code.extend(fragment)
