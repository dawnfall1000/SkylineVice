"""Menu-path gap owner: widened ordered-UI viewport admission (ELF 00512C2A).

The stock window at ELF 00512C2A (PE RVA 0x00522C2A) stores the normalized
viewport into the legacy renderer receiver. With a null legacy receiver
(RCX == 0) the ordered renderer publishes the viewport natively instead
(`skylinevice_publish_ordered_ui_viewport`, startup_ordered_ui_viewport.rs).

Admission is by exact guest call chain. Every compared word is a return
address that the original code stores; nothing is guessed from heap state.

Slideshow chain (the previous installer admitted only the direct form and
only 018E4960):
  00512B40 --018E4B82--> 018E4A50 --018E4960|018E4993--> 018E48C0
  --031B6C44|031B6D0E|031B6D88 (call [record+0x30])--> 031B6BA0
  --0113D11D--> caller; the wrapped form inserts 018E48C0 --051E2401-->
  051E23C0 before the 031B6xxx return.

Ordinary ordered-record chain (new; census shard-menuui):
  00512B40 --018E4B82--> 018E4A50 --018E4960|018E4993--> 018E48C0
  record vtable +0x30 is either 018E48C0 directly (vptr 0A31D7A8) or
  051E23C0 (vptrs 0A31D808/0A31D8E8) which calls 018E48C0 at 051E23FC:
    direct : 018E48C0 --018E469B|018E473A--> 018E4600
    wrapped: 018E48C0 --051E2401--> 051E23C0 --018E469B|018E473A--> 018E4600
  018E4600 --031B6DBB--> 031B6BA0 --0113D11D--> caller
  (018E4600's other caller, 02DA7857, is not admitted.)

The native publication keeps all of its own Rust-side checks (manager slot,
regular-frame scope, descriptor/XMM0 agreement). A zero result is impossible
here because RCX == 0 was tested; any non-1 result takes the focused UD2,
exactly as before. The stock replay (RCX != 0) and the continuation at
00512C39 are unchanged.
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


from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.ui.attach_ps5_ui_context import BEGIN, emit_begin

SITE = 0x00522C2A
ORIGINAL = "c5f81181c0010000c6818002000001"
EXPORT = b"skylinevice_publish_ordered_ui_viewport"
EXPORTS = ()  # the Rust export already exists in startup_ordered_ui_viewport.rs

_PE = 0x10000
# ELF return VAs; the thunk compares PE RVAs.
RET_00512B40 = 0x018E4B82
RET_018E4A50 = (0x018E4960, 0x018E4993)
SLIDESHOW_RANGE_RETURNS = (0x031B6C44, 0x031B6D0E, 0x031B6D88)
ORDERED_RECORD_RETURNS = (0x018E469B, 0x018E473A)
WRAPPER_RETURN = 0x051E2401
RECORD_WALKER_RETURN = 0x031B6DBB
ROOT_RETURN = 0x0113D11D

# Every admitted return word must follow a call in the original ELF/PE.
# (return ELF VA, call opcode bytes ending at the return, callee ELF VA or None for an indirect call)
CALL_EVIDENCE = (
    (RET_00512B40, "e8bedfc2fe", 0x00512B40),
    (0x018E4960, "e8f0000000", 0x018E4A50),
    (0x018E4993, "e8bd000000", 0x018E4A50),
    (0x018E469B, "ff5130", None),
    (0x018E473A, "ff5130", None),
    (WRAPPER_RETURN, "e8bf2470fc", 0x018E48C0),
    (RECORD_WALKER_RETURN, "e845d872fe", 0x018E4600),
    (0x031B6C44, "ff5130", None),
    (0x031B6D0E, "ff5130", None),
    (0x031B6D88, "ff5130", None),
    (ROOT_RETURN, "e8839a0702", 0x031B6BA0),
)


def _pe(elf):
    return elf + _PE


def build_ordered_viewport_thunk(base, viewport_iat, *, ui_context=False):
    """Return the finished `_Thunk` for the 00512C2A window."""
    t = _Thunk(base, SITE, ORIGINAL, {"viewport": viewport_iat})
    t.emit("4885c9")  # legacy receiver present: stock store
    t.rel("0f85", "stock")

    def match(ret, base_reg="r11", hit=None, miss="reject"):
        t.rel("488d05", _pe(ret))
        t.emit("49394308" if base_reg == "r11" else "48394508")
        t.rel("0f84" if hit else "0f85", hit or miss)

    # Frame 0 is the live 00512B40 frame, frame 1 is 018E4A50.
    match(RET_00512B40, "rbp")
    t.emit("4c8b5d00")  # r11 = frame 1
    match(RET_018E4A50[0], hit="frame2")
    match(RET_018E4A50[1])
    t.at("frame2")
    t.emit("4d8b1b")  # r11 = frame 2 (018E48C0)

    for ret in SLIDESHOW_RANGE_RETURNS:
        match(ret, hit="ordered_range")

    match(ORDERED_RECORD_RETURNS[0], hit="record_walker")
    match(ORDERED_RECORD_RETURNS[1], hit="record_walker")
    match(WRAPPER_RETURN)
    t.emit("4d8b1b")  # r11 = frame 3 (051E23C0 wrapper)
    for ret in SLIDESHOW_RANGE_RETURNS:
        match(ret, hit="ordered_range")
    match(ORDERED_RECORD_RETURNS[0], hit="record_walker")
    match(ORDERED_RECORD_RETURNS[1])
    t.at("record_walker")
    t.emit("4d8b1b")  # r11 = 018E4600 frame
    match(RECORD_WALKER_RETURN)  # [018E4600 frame + 8] is its return word

    t.at("ordered_range")
    t.emit("4d8b1b")  # r11 = 031B6BA0 frame
    match(ROOT_RETURN)
    if ui_context:
        emit_begin(t)
    else:
        t.emit("4889f24889de4889e1")  # Descriptor, receiver, low 16 bytes of saved YMM0.
        t.image()
        t.call("viewport")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume()
    t.at("stock")
    t.restore()
    t.replay()
    return t


def install_ordered_viewport_guard(scene_code, scene_code_rva, export_iat_rva, app_retarget, *, ui_context=False):
    """Keep the old viewport-only mode unless the ordered content owner is installed."""
    thunk = build_ordered_viewport_thunk(
        scene_code_rva + len(scene_code), export_iat_rva(BEGIN if ui_context else EXPORT),
        ui_context=ui_context,
    )
    scene_code.extend(thunk.finish())
    app_retarget(SITE, ORIGINAL, thunk.base, b"\xe9")
