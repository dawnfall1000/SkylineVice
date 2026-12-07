"""One stock-replaying cut for the paired post-group AvPlayer image upload.

ELF 08D5694E is the validated nonempty NV12 branch, before the stock code
releases the old parity pair and constructs two console texture records.
Do not arm the Rust owner until the per-frame reader and teardown are native.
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORT = b"skylinevice_postgroup_video_pair"
BUFFER = b"skylinevice_postgroup_video_buffer"
RESET = b"skylinevice_postgroup_video_reset"
EXPORTS = (EXPORT, BUFFER, RESET)
ALLOC_SITE, ALLOC_WINDOW = sym("PostgroupAnchor3"), "488b0fff11"  # mov rcx,[rdi]; call [rcx]
FREE_SITE, FREE_WINDOW = sym("PostgroupAnchor4"), "4885f6740d"  # test rsi,rsi; je 08D54852
RESET_SITE, RESET_WINDOW = sym("PostgroupAnchor5"), "488d3d5363a605"  # lea rdi,[retail lock]
CUTS = ((ALLOC_SITE, ALLOC_WINDOW), (FREE_SITE, FREE_WINDOW), (RESET_SITE, RESET_WINDOW))
SITE = sym("PostgroupSite")
WINDOW = "8b35c84ba605"  # mov esi,[rip+...] (0E7BB51C)
RESUME = sym("PostgroupResume")  # timestamp publication, AvPlayer state, canary and epilogue
ANCHORS = (
    (sym("PostgroupResume"), "488b8560ffff"),
    (sym("PostgroupAnchorsAnchor7"), "e84752e7f8"),
    (sym("PostgroupAnchorsAnchor8"), "e8df51e7f8"),
)


def build_thunk(base, iat, *, site=_pe(SITE), resume=_pe(RESUME), parity=_pe(sym("PostgroupBuildThunkGlobal9"))):
    t = _Thunk(base, site, WINDOW, {"pair": iat})
    # RDI=image, RSI=the live unmodified pixel pointer in RAX.
    t.emit("4889c6")
    t.image()
    t.call("pair")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    # Match the stock parity flip after both publications. Preserve flags and
    # registers for the original continuation.
    t.emit("9c")
    t.rel("8335", parity - 1)  # RIP base includes the trailing imm8
    t.emit("019d")
    t.rel("e9", resume)
    t.at("stock")
    t.restore()
    t.replay(2, 6)
    return t.finish()


def build_alloc(base, iat, *, site=_pe(ALLOC_SITE)):
    # The stock SysV call is already aligned. Reserve 16 bytes, retain the
    # requested size in RSI, and observe only after the real allocator returns.
    prefix = bytes.fromhex("4883ec1048893424488b0fff11488b3424488d642410")
    t = _Thunk(base + len(prefix), site, ALLOC_WINDOW, {"buffer": iat})
    t.emit("89f24889c6")  # EDX = request size, RSI = actual RAX
    t.image()
    t.call("buffer")
    t.restore()
    t.resume()
    return prefix + t.finish()


def build_free(base, iat, *, site=_pe(FREE_SITE)):
    t = _Thunk(base, site, FREE_WINDOW, {"buffer": iat})
    t.emit("31d2")  # RSI remains the original pointer; EDX=0 means release.
    t.image()
    t.call("buffer")
    t.restore()
    t.emit("4885f6")
    t.rel("0f84", site + 5 + 13)
    t.resume()
    return t.finish()


def build_reset(base, iat, *, site=_pe(RESET_SITE)):
    t = _Thunk(base, site, RESET_WINDOW, {"reset": iat})
    t.image()
    t.call("reset")
    t.restore()
    t.replay(3, 7)
    return t.finish()


def install_postgroup(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for elf, window in ((SITE, WINDOW), *CUTS, *ANCHORS):
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected post-group video bytes at ELF {elf:#010x}")
    fragment = bytearray()
    patches = []
    for elf, window, export, build in (
        (SITE, WINDOW, EXPORT, build_thunk),
        (ALLOC_SITE, ALLOC_WINDOW, BUFFER, build_alloc),
        (FREE_SITE, FREE_WINDOW, BUFFER, build_free),
        (RESET_SITE, RESET_WINDOW, RESET, build_reset),
    ):
        base = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build(base, export_iat_rva(export)))
        patches.append((_pe(elf), window, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
