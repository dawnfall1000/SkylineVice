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


from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row181_terrain_compute", b"skylinevice_dispatch_terrain_feedback")
# Cut before stock stage binding/SetComputeUserData: those read +0x108 of
# the GPU stage, which is intentionally null on the CPU-only effect shell.
FEEDBACK = (
    (sym("SelectTerrainProcessFeedbackStage"), "488b1d0719e208", sym("Row181TerrainComputeFeedbackAnchorsAnchor21"), sym("Row181TerrainComputeFeedbackAnchorsAnchor23")),
    (sym("SelectTerrainBuildFeedbackListStage"), "488b1d6016e208", sym("Row181TerrainComputeFeedbackAnchorsAnchor22"), sym("Row181TerrainComputeFeedbackAnchorsAnchor24")),
)
# Nonempty gates, before the stock transition, constants, and stage setup.
# At both cuts [r14 + rax + batch_offset + 4] is the selected batch count.
INDIRECTION = (
    # (site, stock bytes, lea of the selected batch, replay offset, native continuation):
    # 0354E09B is the remap loop exit (final C2D0 transition), 0354E601 the update tail.
    (sym("TerrainIndirectionNonemptyRemapProducer"), "4c8b25c5c5e906", "498db40688420100", 3, sym("TerrainIndirectionRemapLoopExit")),
    (sym("TerrainIndirectionNonemptyUpdateProducer"), "48833d92bbe90600", "498db40678220100", 3, sym("TerrainIndirectionUpdateTail")),
)
INDIRECTION_ANCHORS = (
    (sym("Row181TerrainComputeIndirectionAnchorsAnchor15"), "4183bc068c420100000f84100a0000"),
    (sym("Row181TerrainComputeIndirectionAnchorsAnchor16"), "418b9c067c2201004885db0f84db040000"),
    (sym("DispatchTerrainIndirectionJobRange"), "e800303dfd"), (sym("DispatchTerrainIndirectionMipZeroCandidate"), "e8762d3dfd"),
    (sym("DispatchTerrainIndirectionRetainedStage"), "e8ce2b3dfd"), (sym("DispatchTerrainIndirectionUpdateRecords"), "e82c263dfd"),
)
FEEDBACK_ANCHORS = (
    (sym("Row181TerrainComputeFeedbackAnchorsAnchor21"), "e80c603dfd"), (sym("Row181TerrainComputeFeedbackAnchorsAnchor22"), "e8625d3dfd"),
    (sym("Row181TerrainComputeFeedbackAnchorsAnchor23"), "48833dfaf0e90600"), (sym("Row181TerrainComputeFeedbackAnchorsAnchor24"), "48833d50eee90600"),
    (sym("Row181TerrainComputeFeedbackAnchorsAnchor25"), "488d44c630"),
    (sym("Row181TerrainComputeFeedbackAnchorsAnchor26"), "488d44c648"),
)
SETUP = (sym("TerrainFeedbackSetupEngineCut"), "488b358216e208", 0, sym("Row181TerrainComputeSetupAnchorsAnchor32"))
CLEAR = (sym("TerrainPendingIndirectionClearEngineCut"), "c5f96e0595efe108", 1, sym("Row181TerrainComputeClearAnchorsAnchor42"))
WINDOWS = (SETUP, CLEAR)
SETUP_ANCHORS = (
    (sym("Row181TerrainComputeSetupAnchorsAnchor27"), "488bb8d8ffffff"),  # original RAX is the guest TLS anchor
    (sym("Row181TerrainComputeSetupAnchorsAnchor28"), "0fb7055e1de2084885c0742e488b0d0c15e208"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor29"), "c1ea03ffc289d64889dfc6832421010001e8fa633dfd"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor30"), "48833de8f4e90600"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor31"), "488bb8d8ffffff8b4e5085c9"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor32"), "48833d5df4e90600"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor33"), "8b0530d2260bc1e00431c8a9f0ffff7f0f84bdc0ffff"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor34"), "8b05b4d2260bc1e00431c8a9f0ffff7f0f8420bdffff"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor35"), "f00fb1565089d1e9f5bcffff"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor36"), "8b0573d2260bc1e00431c8a9f0ffff7f0f84d5bdffff"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor37"), "f0410fb1505089d1"),
)
CLEAR_ANCHORS = (
    (sym("Row181TerrainComputeClearAnchorsAnchor38"), "803dabefe108010f85b2030000"),
    (sym("Row181TerrainComputeClearAnchorsAnchor39"), "c4e279000584215606"),
    (sym("Row181TerrainComputeClearAnchorsAnchor40"), "80808080808080800001020380808080"),
    (sym("Row181TerrainComputeClearAnchorsAnchor41"), "c1ea0389d6e866353dfd"),
    (sym("Row181TerrainComputeClearAnchorsAnchor42"), "c605f3ebe108008b051999160b"),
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
    t.resume(sym("Row181TerrainComputeThunkSite43") if mode == 1 else native)  # clear: leave pending set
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
