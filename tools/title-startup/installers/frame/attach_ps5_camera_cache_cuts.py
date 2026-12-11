"""Camera CPU/renderer split; director's corrected bc-camera recipe.

Keep converter TLS shims and CPU camera stores. The three internal cuts rejoin
BEFORE the conditional native 0196D630 K update, never at the not-active tail.
0366444C preserves the stock active-camera test and its not-active continuation.
"""
from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_camera_cache_touch",)
# (site, complete original instructions, active/common-tail rejoin, camera reg)
CUTS = (
    (sym("CameraSetNativeCacheCut"), "488d355d500e0e", sym("CameraSetConstantTail"), "rdi"),
    (sym("CameraRefreshNativeCacheCut"), "4839b8e0ffffff0f85a7010000", sym("CameraRefreshConstantTail"), "rdi"),
    (sym("ActiveCameraNativeCacheCut"), "488d350138a40c", sym("ActiveCameraConstantTail"), "rbx"),
    (sym("CameraActivationContextOnlyEntry"), "554889e54157", None, None),
)
INACTIVE = sym("CameraRefreshNotActiveTail")


def emit_cut(base, cut, iat):
    site, original, rejoin, camera = cut
    t = _Thunk(base, _pe(site), original, {"touch": iat})
    if site == sym("CameraRefreshNativeCacheCut"):
        # RAX is the guest FS base from the preceding converter shim. No GPR
        # changes; flags dead at both joins. Test before the native call.
        t.emit("4839b8e0ffffff")
        t.rel("0f85", "inactive")
    if camera == "rbx":
        t.emit("4889df")
    elif camera is None:
        t.emit("31ff")
    t.rel("488d35", 0)  # RSI = image base
    t.emit(b"\xba" + site.to_bytes(4, "little"))
    t.call("touch")
    t.restore()
    if rejoin is None:
        t.emit("c3")
    else:
        t.resume(rejoin)
    if site == sym("CameraRefreshNativeCacheCut"):
        t.at("inactive")
        t.restore()
        t.resume(INACTIVE)
    return t.finish()


def install_camera_cache_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    # Preflight the entire family before emitting any patch.
    for site, original, _, _ in CUTS:
        if read_bytes(_pe(site), len(bytes.fromhex(original))) != bytes.fromhex(original):
            raise ValueError(f"Unexpected camera cache cut bytes at ELF {site:#x}")
    iat = export_iat_rva(EXPORTS[0])
    for cut in CUTS:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_cut(base, cut, iat))
        app_retarget(_pe(cut[0]), cut[1], base, b"\xe9")
