"""Hooks for the Scaleform menu-texture source upload (arena-host/src/startup_ui_texture.rs).

Five windows, all byte-checked against the stock bytes before anything is appended:

* RAW    01A1BE06  ImageData virtual update. 0 replays the original vcall with its exact return
                   PC, 1 rejoins cleanup after actual native submit; other results stop.
* ABORT   01A1C7DB  common false exit, before the stock canary check. Drops any unpublished map leases.
* MAP     01A1C5B2  `call MapHairKeyBankWriteSource (0133D230)` inside the Scaleform plane map
                    `01A1C240`. A 5-byte callsite replacement. Native status (EAX): 0 STOCK (replay the
                    call), 1 OK (AL=1, desc pointer/pitch published), 2 FAIL (AL=0, the stock null-pointer
                    result so the caller's own failure path runs), anything else rejects (UD2).
* UNMAP   0050A590  entry of the map-context unmap (vtable 0A3E5BE0 slot 3). Native commit first; the
                    stock body always replays afterwards (stock only clears the context).
* RETIRE  01A1A0F0  entry of the Scaleform plane release; drops leases of a shell that dies mid-map.
                    Stock always replays afterwards.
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

EXPORT_MAP = b"skylinevice_ui_texture_map"
EXPORT_UNMAP = b"skylinevice_ui_texture_unmap"
EXPORT_RETIRE = b"skylinevice_ui_texture_retire"
EXPORT_ABORT = b"skylinevice_ui_texture_abort_map"
EXPORT_RAW = b"skylinevice_ui_texture_raw_update"
EXPORTS = (EXPORT_MAP, EXPORT_UNMAP, EXPORT_RETIRE, EXPORT_ABORT, EXPORT_RAW)
RAW_SITE = sym("UpdateScaleformTextureFromCpuImageData")
RAW_BYTES = "ff90b8000000"
RAW_ANCHORS = (
    (sym("UiTextureRawAnchorsAnchor5"), "4d8b7e50498d47184939c5"),       # mapped data vs separate ImageData
    (sym("UiTextureRawAnchorsAnchor6"), "498b064c89f74c89ee"),           # RAX vtable, RDI shell, RSI ImageData
    (sym("UiTextureRawAnchorsAnchor7"), "488b1d95e19c084c8d75b0e9fff9ffff"),  # rejoin original cleanup
    (sym("UiTextureRawAnchorsAnchor8"), "e8721c1e00"),                   # resolve plane + mip
    (sym("UiTextureRawAnchorsAnchor9"), "e8870e57f7"),                   # first raw console copy
)
ABORT_SITE = sym("AbortUnpublishedScaleformPlaneMap")
ABORT_BYTES = "31c0488b0a"

MAP_SITE = sym("MapScaleformNativeWritePlane")
MAP_BYTES = "e8790c92ff"  # call 0133D230 (rel32 -0x6DF387)
MAP_TARGET = sym("UiTextureMapTarget")
# (site, window, export key, role)
ENTRIES = (
    (sym("FinishScaleformPlaneWrite"), "554889e55350", "unmap", "map-context unmap (push rbp; mov rbp,rsp; push rbx; push rax)"),
    (sym("UiTextureRetire"), "554889e54157", "retire", "Scaleform plane release (push rbp; mov rbp,rsp; push r15)"),
)
WINDOWS = ((MAP_SITE, MAP_BYTES), (ABORT_SITE, ABORT_BYTES), (RAW_SITE, RAW_BYTES)) + tuple((e, w) for e, w, _, _ in ENTRIES)
# The native mapper uses stock loop live-ins that the overwritten call does
# not carry. Pin their definitions independently of the actual patch window.
_MAP_ANCHORS = (
    (sym("UiTextureMapAnchorsAnchor12"), "894d884c89458048898568ffffff"),  # ECX total (u32), qword copy at -0x98
    (sym("UiTextureMapAnchorsAnchor13"), "4c8bad68ffffff488d45b0c5f97f8540ffffff"),
    (sym("UiTextureMapAnchorsAnchor14"), "49ffcd"),                        # R13 iteration countdown
    (sym("UiTextureMapAnchorsAnchor15"), "44894d8c"),                      # requested base mip
)


def install_ui_texture(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append thunks after verifying every window against the stock bytes."""
    for elf, window in WINDOWS + _MAP_ANCHORS + RAW_ANCHORS:
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected ui-texture bytes at ELF {elf:#010x}")
    iats = dict(zip(("map", "unmap", "retire", "abort", "raw"), map(export_iat_rva, EXPORTS), strict=True))
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    # --- MAP callsite
    entry = base + len(fragment)
    t = _Thunk(entry, _pe(MAP_SITE), MAP_BYTES, iats)
    patches.append((_pe(MAP_SITE), MAP_BYTES, entry, b"\xe9"))
    t.image()                               # RDI = image base
    t.emit("488bb42400020000")              # RSI = saved-register frame (desc pointer is its saved RDI)
    t.emit("4889da")                        # RDX = map context (RBX)
    t.emit("8b8d68ffffff4429e9")            # ECX = total levels - R13D (level ordinal)
    t.emit("4c8b8540ffffff")                # R8 = stock plane width (low) and height (high)
    t.emit("448b4d8c")                      # R9D = requested base level
    t.call("map")
    t.emit("85c0")
    t.rel("0f84", "stock")                  # 0 = STOCK
    t.emit("83f801")
    t.rel("0f84", "ok")                     # 1 = OK
    t.emit("83f802")
    t.rel("0f85", "reject")                 # 2 = FAIL, anything else rejects
    t.restore()
    t.emit("31c0")                          # AL = 0: the stock null-map result
    t.resume()
    t.at("ok")
    t.restore()
    t.emit("b801000000")                    # AL = 1
    t.resume()
    t.at("stock")
    t.restore()
    t.rel("e8", _pe(MAP_TARGET))            # replay `call 0133D230`
    t.resume()
    fragment.extend(t.finish())

    # The mapper has not published ctx+8/shell+0x50 on this path and its
    # caller may go directly to RawImage. Do not invoke the stock unmap.
    entry = base + len(fragment)
    t = _Thunk(entry, _pe(ABORT_SITE), ABORT_BYTES, iats)
    patches.append((_pe(ABORT_SITE), ABORT_BYTES, entry, b"\xe9"))
    t.emit("4889df")                        # RDI = the unpublished context
    t.call("abort")
    t.restore()
    t.replay()
    fragment.extend(t.finish())

    # The ImageData is fully CPU-produced. Native success resumes the
    # original cleanup; stock replay presents the true return PC to the vcall.
    entry = base + len(fragment)
    t = _Thunk(entry, _pe(RAW_SITE), RAW_BYTES, iats)
    patches.append((_pe(RAW_SITE), RAW_BYTES, entry, b"\xe9"))
    t.emit("4889c14889f24889fe")             # RCX=vtable RAX, RDX=ImageData RSI, RSI=shell RDI
    t.image()
    t.call("raw")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume()
    t.at("stock")
    t.restore()
    t.emit("50")
    t.rel("488d05", t.site + len(bytes.fromhex(RAW_BYTES)))
    t.emit("48870424ffa0b8000000")          # restore RAX, jmp [rax+B8] with original return word
    fragment.extend(t.finish())

    # --- entry hooks: native side effect, then the stock window always replays
    for elf, window, key, _ in ENTRIES:
        entry = base + len(fragment)
        t = _Thunk(entry, _pe(elf), window, iats)
        patches.append((_pe(elf), window, entry, b"\xe9"))
        t.image()
        t.emit("488bb42400020000")
        t.call(key)
        t.emit("85c0")
        t.rel("0f85", "reject")             # 0 = STOCK; anything else rejects
        t.restore()
        t.replay()
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
