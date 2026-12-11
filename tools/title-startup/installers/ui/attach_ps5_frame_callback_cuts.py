"""bc-callbacks: regular fade scope state and the deferred W3 frontier.

The original fade function owns the gates and calls the shared W1 primitives;
its two wrapper calls still reach the existing 08C10070 native fade recorder.
None of these thunks dereferences a guest renderer context.
"""

from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.symbols import sym
from installers.ui.attach_ps5_ui_composite import EXPORT, SHIFT

PEEK_DIRTY = 12
MARK_DIRTY = 13
STOP_STARTUP = 14

_STORE = "b00188832c220100808bb223010040888324210100"
FADE_COMPARES = (
    ("ReadRegularFadeWeakScopeFlag", "80b82c22010001", 1),
    ("ReadRegularFadeDirectScopeFlag", "80bf2c22010000", 0),
)
FADE_STORES = (
    ("MarkRegularFadePushedScopeDirty", _STORE),
    ("MarkRegularFadeUnpushedScopeDirty", _STORE),
)
STARTUP_STOP = ("StopRetailStartupCallbackAbsentContext", "38831c220100")


def _call(t, selector):
    t.image()
    t.emit(bytes((0xBE, selector, 0, 0, 0)))  # mov esi, selector
    t.call("state")


def _compare(t, immediate):
    _call(t, PEEK_DIRTY)
    t.emit("83f802")  # an unavailable native lane is already reported by the export
    t.rel("0f84", "reject")
    t.emit("84c0")
    t.rel("0f85", "dirty")
    # Restore the guest flags first, then reproduce all arithmetic flags of the
    # original byte CMP. The temporary RAX save is below the guest red zone;
    # POP and LEA leave the final CMP flags live at the original Jcc.
    for dirty in (0, 1):
        if dirty:
            t.at("dirty")
        t.restore()
        t.emit(bytes.fromhex("488d64248050") + bytes((0xB0, dirty, 0x3C, immediate)))
        t.emit("58488da42480000000")
        t.resume()


def _mark(t):
    _call(t, MARK_DIRTY)
    t.emit("83f802")
    t.rel("0f84", "reject")
    t.restore()
    t.emit("b001")  # displaced AL=1; the displaced OR flags die at the call
    t.resume()


def _startup_stop(t):
    # The stock prefix, including pacing and mode production, has already run.
    # Never patch/copy the converter TLS shim at 05309B5E. A real diagnostic
    # context retains the exact displaced CMP and its flags at the original Jcc.
    t.emit("4885db")  # test rbx, rbx
    t.rel("0f85", "stock")
    t.emit("0fb6c8")  # ecx = requested mode byte AL (p1)
    t.emit("ba749b3005")  # edx = ELF 05309B74 (p0)
    t.emit("4531c04531c9")  # unused p2/p3
    _call(t, STOP_STARTUP)
    t.rel("e9", "reject")  # log result cannot authorize absent-context replay
    t.at("stock")
    t.restore()
    t.replay()


def install_frame_callback_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    weak_cell = sym("ThirdFinishWeakCell") + SHIFT
    if read_bytes(weak_cell, 8) != bytes(8):
        raise ValueError(f"Regular fade weak-call cell is not zero at PE {weak_cell:#x}")

    def install(symbol, original, build, *args):
        site = sym(symbol) + SHIFT
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, site, original, {"state": export_iat_rva(EXPORT)})
        build(t, *args)
        app_retarget(site, original, base, b"\xe9")
        scene_code.extend(t.finish())

    for symbol, original, immediate in FADE_COMPARES:
        install(symbol, original, _compare, immediate)
    for symbol, original in FADE_STORES:
        install(symbol, original, _mark)
    install(*STARTUP_STOP, _startup_stop)
