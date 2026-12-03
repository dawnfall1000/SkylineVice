"""Hooks for the Scaleform menu-texture source upload (arena-host/src/startup_ui_texture.rs).

Three windows, all byte-checked against the stock bytes before anything is appended:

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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORT_MAP = b"skylinevice_ui_texture_map"
EXPORT_UNMAP = b"skylinevice_ui_texture_unmap"
EXPORT_RETIRE = b"skylinevice_ui_texture_retire"
EXPORTS = (EXPORT_MAP, EXPORT_UNMAP, EXPORT_RETIRE)

MAP_SITE = 0x01A1C5B2
MAP_BYTES = "e8790c92ff"  # call 0133D230 (rel32 -0x6DF387)
MAP_TARGET = 0x0133D230
# (site, window, export key, role)
ENTRIES = (
    (0x0050A590, "554889e55350", "unmap", "map-context unmap (push rbp; mov rbp,rsp; push rbx; push rax)"),
    (0x01A1A0F0, "554889e54157", "retire", "Scaleform plane release (push rbp; mov rbp,rsp; push r15)"),
)
WINDOWS = ((MAP_SITE, MAP_BYTES),) + tuple((e, w) for e, w, _, _ in ENTRIES)


def install_ui_texture(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append thunks after verifying every window against the stock bytes."""
    for elf, window in WINDOWS:
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected ui-texture bytes at ELF {elf:#010x}")
    iats = {"map": export_iat_rva(EXPORT_MAP), "unmap": export_iat_rva(EXPORT_UNMAP), "retire": export_iat_rva(EXPORT_RETIRE)}
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    # --- MAP callsite
    entry = base + len(fragment)
    t = _Thunk(entry, _pe(MAP_SITE), MAP_BYTES, iats)
    patches.append((_pe(MAP_SITE), MAP_BYTES, entry, b"\xe9"))
    t.image()                               # RDI = image base
    t.emit("488bb42400020000")              # RSI = saved-register frame (desc pointer is its saved RDI)
    t.emit("4889da")                        # RDX = RBX = the map context (`a1` of 01A1C240)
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
