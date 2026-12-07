"""Terrain compute setup and pending indirection clear; all anchors are ELF VAs."""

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

EXPORTS = (b"skylinevice_row181_terrain_compute", b"skylinevice_dispatch_terrain_feedback")
# Cut before stock stage binding/SetComputeUserData: those read +0x108 of
# the GPU stage, which is intentionally null on the CPU-only effect shell.
FEEDBACK = (
    (0x0354A982, "488b1d0719e208", 0x0354AB6F, 0x0354ABBE),
    (0x0354AC29, "488b1d6016e208", 0x0354AE19, 0x0354AE68),
)
# Nonempty gates, before the stock transition, constants, and stage setup.
# At both cuts [r14 + rax + batch_offset + 4] is the selected batch count.
INDIRECTION = (
    # (site, stock bytes, lea of the selected batch, replay offset, native continuation):
    # 0354E09B is the remap loop exit (final C2D0 transition), 0354E601 the update tail.
    (0x0354D6F4, "4c8b25c5c5e906", "498db40688420100", 3, 0x0354E09B),
    (0x0354E126, "48833d92bbe90600", "498db40678220100", 3, 0x0354E601),
)
INDIRECTION_ANCHORS = (
    (0x0354D6E5, "4183bc068c420100000f84100a0000"),
    (0x0354E115, "418b9c067c2201004885db0f84db040000"),
    (0x0354DB7B, "e800303dfd"), (0x0354DE05, "e8762d3dfd"),
    (0x0354DFAD, "e8ce2b3dfd"), (0x0354E54F, "e82c263dfd"),
)
FEEDBACK_ANCHORS = (
    (0x0354AB6F, "e80c603dfd"), (0x0354AE19, "e8625d3dfd"),
    (0x0354ABBE, "48833dfaf0e90600"), (0x0354AE68, "48833d50eee90600"),
    (0x0354A9C4, "488d44c630"),
    (0x0354AC6B, "488d44c648"),
)
SETUP = (0x0354A3C7, "488b358216e208", 0, 0x0354A85B)
CLEAR = (0x0354D31B, "c5f96e0595efe108", 1, 0x0354D6C6)
WINDOWS = (SETUP, CLEAR)
SETUP_ANCHORS = (
    (0x0354A3CE, "488bb8d8ffffff"),  # original RAX is the guest TLS anchor
    (0x0354A541, "0fb7055e1de2084885c0742e488b0d0c15e208"),
    (0x0354A770, "c1ea03ffc289d64889dfc6832421010001e8fa633dfd"),
    (0x0354A7D0, "48833de8f4e90600"),
    (0x0354A7EF, "488bb8d8ffffff8b4e5085c9"),
    (0x0354A85B, "48833d5df4e90600"),
    (0x0354E72E, "8b0530d2260bc1e00431c8a9f0ffff7f0f84bdc0ffff"),
    (0x0354E6AA, "8b05b4d2260bc1e00431c8a9f0ffff7f0f8420bdffff"),
    (0x0354E6DF, "f00fb1565089d1e9f5bcffff"),
    (0x0354E6EB, "8b0573d2260bc1e00431c8a9f0ffff7f0f84d5bdffff"),
    (0x0354E721, "f0410fb1505089d1"),
)
CLEAR_ANCHORS = (
    (0x0354D30E, "803dabefe108010f85b2030000"),
    (0x0354D323, "c4e279000584215606"),
    (0x09AAF4B0, "80808080808080800001020380808080"),
    (0x0354D610, "c1ea0389d6e866353dfd"),
    (0x0354D6C6, "c605f3ebe108008b051999160b"),
)

ANCHORS = SETUP_ANCHORS + CLEAR_ANCHORS


def thunk(base, window, iat):
    site, raw, mode, native = window
    t = _Thunk(base, _pe(site), raw, {"compute": iat})
    if mode == 0:
        t.emit("488bb0d8ffffff")  # rsi = original TLS[-0x28]
    else:
        t.emit("31f6")            # rsi = 0, bridge resolves TLS on native admission
    t.emit("ba" + mode.to_bytes(4, 'little').hex())
    t.image()
    t.call("compute")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f803")
    t.rel("0f84", "defer")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(native)
    t.at("defer")
    t.restore()
    t.resume(0x0354D6CD if mode == 1 else native)  # clear: leave pending set
    t.at("stock")
    t.restore()
    t.replay(3 if mode == 0 else 4, len(t.original))
    return t.finish()


def feedback_thunk(base, window, iat):
    site, raw, dispatch, continuation = window
    t = _Thunk(base, _pe(site), raw, {"feedback": iat})
    t.emit("31f631d231c94531c0")  # native producer derives groups and resolves guest TLS
    t.emit(b"\x41\xb9" + dispatch.to_bytes(4, 'little'))
    t.image()
    t.call("feedback")
    t.emit("83f801")
    t.rel("0f82", "stock")
    t.rel("0f87", "reject")
    t.restore()
    t.resume(continuation)
    t.at("stock")
    t.restore()
    t.replay(3, len(t.original))
    return t.finish()


def indirection_thunk(base, window, iat):
    site, raw, batch_lea, disp_offset, continuation = window
    t = _Thunk(base, _pe(site), raw, {"feedback": iat})
    t.emit(batch_lea)         # rsi = selected engine batch, not a console descriptor
    t.emit("8b560431c94531c0")  # edx = count, ecx/r8d = 0
    t.emit(b"\x41\xb9" + site.to_bytes(4, 'little'))
    t.image()
    t.call("feedback")
    t.emit("83f801")          # 0 stock (empty batch), 1 native dispatches recorded, else refuse
    t.rel("0f82", "stock")
    t.rel("0f87", "reject")
    t.restore()
    t.resume(continuation)
    t.at("stock")
    t.restore()
    t.replay(disp_offset, len(t.original))
    return t.finish()


def install_row181_terrain_compute(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, clear_only=False):
    # The combined arena keeps the incumbent feedback-setup guard. A clear-only
    # install does not inspect its retargeted window or setup-only anchors.
    windows = (CLEAR,) if clear_only else WINDOWS
    feedback_windows = () if clear_only else FEEDBACK
    indirection = () if clear_only else INDIRECTION
    anchors = CLEAR_ANCHORS if clear_only else ANCHORS + FEEDBACK_ANCHORS + INDIRECTION_ANCHORS
    for va, raw in tuple(w[:2] for w in windows + feedback_windows + indirection) + anchors:
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"unexpected terrain compute bytes at ELF {va:08x}")
    iat = export_iat_rva(EXPORTS[0])
    for window in windows:
        va, raw, *_ = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(thunk(base, window, iat))
        app_retarget(_pe(va), raw, base, b"\xe9")
    if feedback_windows:
        iat = export_iat_rva(EXPORTS[1])
        for window in feedback_windows:
            va, raw, *_ = window
            base = scene_code_rva + len(scene_code)
            scene_code.extend(feedback_thunk(base, window, iat))
            app_retarget(_pe(va), raw, base, b"\xe9")
        for window in indirection:
            va, raw, *_ = window
            base = scene_code_rva + len(scene_code)
            scene_code.extend(indirection_thunk(base, window, iat))
            app_retarget(_pe(va), raw, base, b"\xe9")
    return len(windows) + len(feedback_windows) + len(indirection)
