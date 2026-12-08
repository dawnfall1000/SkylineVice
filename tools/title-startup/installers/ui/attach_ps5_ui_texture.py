"""Hooks for the Scaleform menu-texture source upload (arena-host/src/startup_ui_texture.rs).

All windows are byte-checked against stock before anything is appended:

* RAW    01A1BE06  ImageData virtual update. 0 replays the original vcall with its exact return
                   PC, 1 rejoins cleanup after actual native submit; other results stop.
* ABORT   the two false exits of 01A1C240, before the stock canary check. Drops any unpublished map
                    leases. r78: the former single cut at 01A1C7DB (5 bytes) covered 01A1C7DD, the target
                    of the *success* exit `01A1C7C8 jmp 01A1C7DD`, so every successful map executed the
                    middle of the patch JMP (r80c: #UD at 01A1C7DF). The exits are now cut where no
                    branch lands inside the window:
          01A1C7D4  `mov rdx,[stack guard slot]` (7 bytes; entered by fall-through from 01A1C7CA and by
                    `01A1C5B9 je 01A1C7D4`); resumes 01A1C7DB.
          01A1C4AC  `cmp ax,0x400; je 01A1C7DB` (10 bytes, the early format exit); the taken arm drops
                    leases and continues at 01A1C7DB, the other arm at 01A1C4B6.
* MAP     01A1C5B2  `call MapHairKeyBankWriteSource (0133D230)` inside the Scaleform plane map
                    `01A1C240`. A 5-byte callsite replacement. Native status (EAX): 0 STOCK (replay the
                    call), 1 OK (AL=1, desc pointer/pitch published), 2 FAIL (AL=0, the stock null-pointer
                    result so the caller's own failure path runs), anything else rejects (UD2).
* UNMAP   0050A590  entry of the map-context unmap (vtable 0A3E5BE0 slot 3). Native commit first; the
                    stock body always replays afterwards (stock only clears the context).
* RETIRE  01A1A0F0  entry of the Scaleform plane release; drops leases of a shell that dies mid-map.
                    Stock always replays afterwards.
* SIZE    01A1C6FB  Publish the actual byte span for a native mapped plane; leave stock span alone.
* RECT    01C34714  Consume a glyph's CPU rows and destination rect for a native map; otherwise replay.
* ATLAS   08EE288B  Flush staged A8 glyph rectangles; stock texture lookup and cleanup stay in place.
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
from installers.prim.attach_ps5_txd_views import _SAVE

EXPORT_MAP = b"skylinevice_ui_texture_map"
EXPORT_UNMAP = b"skylinevice_ui_texture_unmap"
EXPORT_RETIRE = b"skylinevice_ui_texture_retire"
EXPORT_ABORT = b"skylinevice_ui_texture_abort_map"
EXPORT_RAW = b"skylinevice_ui_texture_raw_update"
EXPORT_SIZE = b"skylinevice_ui_texture_plane_size"
EXPORT_RECT = b"skylinevice_ui_texture_glyph_rect"
EXPORT_ATLAS = b"skylinevice_ui_texture_atlas_rects"
EXPORTS = (EXPORT_MAP, EXPORT_UNMAP, EXPORT_RETIRE, EXPORT_ABORT, EXPORT_RAW, EXPORT_SIZE, EXPORT_RECT, EXPORT_ATLAS)
SIZE_SITE = sym("PublishScaleformMappedCpuPlaneSize")  # 01A1C6FB
SIZE_BYTES = "48894c1010"  # mov [rax+rdx+10h],rcx
RECT_SITE = sym("WriteScaleformMappedGlyphRect")  # 01C34714
RECT_BYTES = "4d8b7e204d85ff"  # mov r15,[r14+20h]; test r15,r15
RECT_END = RECT_SITE + 0x5A  # 01C3476E: canary and stock epilogue
RECT_ANCHORS = ((RECT_SITE + 0x47, "e8e0303307"), (RECT_END, "488b0533587b08"))
ATLAS_SITE = sym("FlushScaleformCpuAtlasRects")  # 08EE288B
ATLAS_BYTES = "4989c4488b4028"
ATLAS_END = ATLAS_SITE + 0x47  # 08EE28D2: clear entry's pending count
ATLAS_ANCHORS = ((ATLAS_SITE - 0xCC, "c4c17811441f08"),  # copy source pitch/span to update record
                 (ATLAS_SITE - 0xA2, "4989441f18"),    # write offset source pointer
                 (ATLAS_END, "c7436c00000000"))
RAW_SITE = sym("UpdateScaleformTextureFromCpuImageData")
RAW_BYTES = "ff90b8000000"
RAW_ANCHORS = (
    (sym("UiTextureRawAnchorsAnchor5"), "4d8b7e50498d47184939c5"),       # mapped data vs separate ImageData
    (sym("UiTextureRawAnchorsAnchor6"), "498b064c89f74c89ee"),           # RAX vtable, RDI shell, RSI ImageData
    (sym("UiTextureRawAnchorsAnchor7"), "488b1d95e19c084c8d75b0e9fff9ffff"),  # rejoin original cleanup
    (sym("UiTextureRawAnchorsAnchor8"), "e8721c1e00"),                   # resolve plane + mip
    (sym("UiTextureRawAnchorsAnchor9"), "e8870e57f7"),                   # first raw console copy
)
ABORT_SITE = sym("UiTextureAbortGuardLoad")          # 01A1C7D4
ABORT_BYTES = "488b15cdd79c08"                        # mov rdx,[rip+089CD7CD] (stack guard slot)
ABORT_EXIT = sym("AbortUnpublishedScaleformPlaneMap")  # 01A1C7DB: xor eax,eax (shared false exit)
EARLY_SITE = sym("UiTextureEarlyFormatExit")          # 01A1C4AC
EARLY_BYTES = "663d00040f8425030000"                  # cmp ax,400h; je 01A1C7DB
EARLY_NEXT = EARLY_SITE + 10                          # 01A1C4B6
# Bytes the abort edges depend on, unpatched: the success exit and the exit sequence.
ABORT_ANCHORS = (
    (sym("AbortUnpublishedScaleformPlaneMap") - 0x19, "49895850b001eb13"),  # 01A1C7C2 mov [r8+50],rbx; mov al,1; jmp 01A1C7DD
    (sym("AbortUnpublishedScaleformPlaneMap"), "31c0488b0a483b4dd0"),              # 01A1C7DB xor eax; mov rcx,[rdx]; cmp
)

MAP_SITE = sym("MapScaleformNativeWritePlane")
MAP_BYTES = "e8790c92ff"  # call 0133D230 (rel32 -0x6DF387)
MAP_TARGET = sym("UiTextureMapTarget")
# (site, window, export key, role)
ENTRIES = (
    (sym("FinishScaleformPlaneWrite"), "554889e55350", "unmap", "map-context unmap (push rbp; mov rbp,rsp; push rbx; push rax)"),
    (sym("UiTextureRetire"), "554889e54157", "retire", "Scaleform plane release (push rbp; mov rbp,rsp; push r15)"),
)
WINDOWS = ((MAP_SITE, MAP_BYTES), (ABORT_SITE, ABORT_BYTES), (EARLY_SITE, EARLY_BYTES),
           (RAW_SITE, RAW_BYTES), (SIZE_SITE, SIZE_BYTES), (RECT_SITE, RECT_BYTES),
           (ATLAS_SITE, ATLAS_BYTES)) + tuple((e, w) for e, w, _, _ in ENTRIES)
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
    for elf, window in WINDOWS + _MAP_ANCHORS + RAW_ANCHORS + ABORT_ANCHORS + RECT_ANCHORS + ATLAS_ANCHORS:
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected ui-texture bytes at ELF {elf:#010x}")
    iats = dict(zip(("map", "unmap", "retire", "abort", "raw", "size", "rect", "atlas"), map(export_iat_rva, EXPORTS), strict=True))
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
    t.emit("4c8d8540ffffff")                # R8 = address of stock plane dimensions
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
    t.rel("488b15", _pe(ABORT_EXIT) + 0x089CD7CD)   # the original RIP-relative load, re-encoded
    t.rel("e9", _pe(ABORT_EXIT))
    fragment.extend(t.finish())

    entry = base + len(fragment)
    t = _Thunk(entry, _pe(EARLY_SITE), EARLY_BYTES, iats)
    patches.append((_pe(EARLY_SITE), EARLY_BYTES, entry, b"\xe9"))
    t.restore()
    t.emit("663d0004")                      # cmp ax,400h (flags for the original branch)
    t.rel("0f85", _pe(EARLY_NEXT))          # not taken: 01A1C4B6
    t.code.extend(_SAVE)                    # taken: drop leases, then the shared false exit
    t.emit("4889df")
    t.call("abort")
    t.restore()
    t.rel("e9", _pe(ABORT_EXIT))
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

    # 08EDB780 doesn't report a byte span for the title's FP32 extension.
    # Publish the actual CPU span only for a lease claimed by our map; keep
    # the original RCX value for every stock map.
    entry = base + len(fragment)
    t = _Thunk(entry, _pe(SIZE_SITE), SIZE_BYTES, iats)
    patches.append((_pe(SIZE_SITE), SIZE_BYTES, entry, b"\xe9"))
    t.emit("4889df4889f24889ce")             # RDI=ctx RBX, RSI=stock size RCX, RDX=plane pointer RSI
    t.call("size")
    t.emit("4c8b9c240002000049894338")     # write result to saved RCX (not RAX)
    t.restore()
    t.replay()
    fragment.extend(t.finish())

    entry = base + len(fragment)
    t = _Thunk(entry, _pe(RECT_SITE), RECT_BYTES, iats)
    patches.append((_pe(RECT_SITE), RECT_BYTES, entry, b"\xe9"))
    t.image()
    t.emit("4c89f64889da66490f7ec0")       # RSI=entry R14, RDX=source RBX, ECX=pitch, R8=packed XMM0
    t.call("rect")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(RECT_END)
    t.at("stock")
    t.restore()
    t.replay()
    fragment.extend(t.finish())

    entry = base + len(fragment)
    t = _Thunk(entry, _pe(ATLAS_SITE), ATLAS_BYTES, iats)
    patches.append((_pe(ATLAS_SITE), ATLAS_BYTES, entry, b"\xe9"))
    t.image()
    t.emit("4c8b45a04889c64889da")             # R8=[rbp-60h] source plane, RSI=texture RAX, RDX=entry RBX
    t.emit("488b8d48ffffff488b8920100000")     # RCX=cache->updates
    t.call("atlas")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(ATLAS_END)                        # queue/count cleanup, no stock map lock taken
    t.at("stock")
    t.restore()
    t.replay()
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
