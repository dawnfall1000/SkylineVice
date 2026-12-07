"""ColorPicker native owner cuts; every anchor is an ELF VA (PE RVA = VA + 0x10000).

* ``02F31FDF`` (pass-table guard) is owned by ``attach_ps5_row180_passtables``; its
  COLOR thunk now asks ``skylinevice_color_picker_admit`` instead of rejecting every
  owned effect. See ``crates/skylinevice-arena-host/src/sched/startup_color_picker.rs``.
* ``013182FD`` (inside ``01317B80``) skips the console half of the ``CS_Reduction``
  block (request map/copy, bind, stage compare against ``[0BED1A08]``, ``920B80``
  dispatch) and rejoins at ``01318766``.
* ``0131761D`` (inside ``013175E0``) skips the console half of ``CS_SetPickedColors``
  (stage ``[0BED1A10]``) and rejoins at the epilogue ``01317B27``.
* ``01317D61`` (inside ``01317B80``) is the first instruction after the stock
  nonempty raster gate ``01317D4B..5B`` (``u8 +34B8 | u8 +34A8``). Mode 2 asks
  the owner; with no native entity raster recorder it is a focused trap naming
  the queues (r51-s5). Status 0 would replay the relocated ``CALL 00219990``.
Status 0 replays the stock CMP; 1 resumes at the join; anything else is a focused
trap. All cuts sit after the stock empty-queue gates, so an empty queue is stock.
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

EXPORTS = (b"skylinevice_color_picker_admit", b"skylinevice_color_picker_pass")
# (site, original bytes, mode, join)
REDUCTION = (sym("ColorPickerReductionAnchor1"), "48833dbb190d0900", 0, sym("ColorPickerAnchorsAnchor9"))
SET_PICKED = (sym("ColorPickerSetPickedAnchor3"), "48833d9b260d0900", 1, sym("ColorPickerAnchorsAnchor12"))
WINDOWS = (REDUCTION, SET_PICKED)
# (site, original bytes = CALL 00219990, mode); receiver is in RCX (01317D4B).
RASTER = (sym("ColorPicker_RasterBranchEntry"), "e82a1cf0fe", 2)
ANCHORS = (
    # 01317B80: stock gates (u8 +39A8, BED1A38), the 0x24 clamp, its rejoin stub, the stock dispatch
    (sym("ColorPickerAnchorsAnchor6"), "8a87a839000084c00f847f04000048833d4997bb0a000f84710400003c240f83aa0c0000"),
    (sym("ColorPickerAnchorsAnchor7"), "c687a839000023e94af3ffff"),
    (sym("ColorPickerAnchorsAnchor8"), "41c6862421010001e82f8460ff"),
    (sym("ColorPickerAnchorsAnchor9"), "48833d52150d0900"),
    # 013175E0: stock gates (u16 +49AC, BED1A40), the stock dispatch, the epilogue join
    (sym("ColorPickerAnchorsAnchor10"), "0fb79fac49000085db0f841805000048833d29a4bb0a000f840a050000"),
    (sym("ColorPickerAnchorsAnchor11"), "41c6862421010001e89c9060ff"),
    (sym("ColorPickerAnchorsAnchor12"), "498b4500483b45d0753a4883c4585b415c415d41"),
    # 01317B80: receiver load and the nonempty raster gate to the 01318766 join
    (sym("ColorPickerAnchorsAnchor13"), "488b4d888a81b83400000a81a83400000f84050a0000"),
)


def thunk(base, window, iat):
    site, raw, mode, join = window
    t = _Thunk(base, _pe(site), raw, {"pass": iat})
    t.emit("4889fe")                              # RSI = receiver (guest RDI at both cuts)
    t.emit("ba" + mode.to_bytes(4, "little").hex())  # EDX = mode
    t.image()
    t.call("pass")
    t.emit("85c0")
    t.rel("0f84", "stock")                         # 0: replay stock
    t.emit("83f801")
    t.rel("0f85", "reject")                        # 1: native resumes at the join, else trap
    t.restore()
    t.resume(join)
    t.at("stock")
    t.restore()
    t.replay(3, len(t.original))                   # RIP-relative CMP QWORD [cell], 0
    return t.finish()


def raster_thunk(base, iat):
    site, raw, mode = RASTER
    t = _Thunk(base, _pe(site), raw, {"pass": iat})
    t.emit("4889ce")                              # RSI = receiver (guest RCX at 01317D61)
    t.emit("ba" + mode.to_bytes(4, "little").hex())  # EDX = 2
    t.image()
    t.call("pass")
    t.emit("85c0")
    t.rel("0f85", "reject")                        # no native raster join: nonzero traps
    t.restore()
    t.replay(1, len(t.original))                   # relocated CALL 00219990
    return t.finish()


def install_color_picker(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw in (*tuple(w[:2] for w in WINDOWS), RASTER[:2], *ANCHORS):
        expected = bytes.fromhex(raw)
        if read_instructions(_pe(va), len(expected)) != expected:
            raise ValueError(f"unexpected ColorPicker bytes at ELF {va:#010x}")
    iat = export_iat_rva(EXPORTS[1])
    emitted, patches = bytearray(), []
    for window in WINDOWS:
        base = scene_code_rva + len(scene_code) + len(emitted)
        emitted.extend(thunk(base, window, iat))
        patches.append((_pe(window[0]), window[1], base, b"\xe9"))
    base = scene_code_rva + len(scene_code) + len(emitted)
    emitted.extend(raster_thunk(base, iat))
    patches.append((_pe(RASTER[0]), RASTER[1], base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(emitted)
    return len(WINDOWS) + 1
